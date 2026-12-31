//! Creates the exporter's [`Config`] in the static variable [`CONFIG`]

use core::time::Duration;
use std::{collections::HashSet, env, sync::LazyLock};

use anyhow::{Context as _, anyhow};
use dotenvy::dotenv_override;
use regex::Regex;
use time::format_description::FormatItem;
use time::macros::format_description;
use tokio::sync::Semaphore;
use tracing::{instrument, warn};

use crate::gitlab::connection::Connection;

/// Format used to parse date strings
pub static DATE_FORMAT: &[FormatItem<'_>] = format_description!("[year]-[month]-[day]");

/// Default value for `max_concurrent_requests`
const MAX_CONCURRENT_REQUESTS_DEFAULT: usize = 10;

/// Default value for `data_refresh_hours`
const DATA_REFRESH_HOURS_DEFAULT: u8 = 6;

/// Default number of times a transient gitlab API error is retried
const MAX_RETRIES_DEFAULT: u32 = 4;

/// Default base delay (in milliseconds) for the retry exponential backoff
const RETRY_BACKOFF_MS_DEFAULT: u64 = 500;

/// This config will be available to all tasks
#[expect(clippy::unwrap_used, reason = "we *want* to crash if this fails")]
pub static CONFIG: LazyLock<Config> = LazyLock::new(|| Config::new().unwrap());

/// Defines the exporter's configuration
pub struct Config {
    /// Regex to filter group or project bot tokens
    pub bot_users_re: Regex,
    /// Total (for **all** tasks) number of concurrent requests
    pub concurrent_requests_semaphore: Semaphore,
    /// Connection to gitlab
    pub connection: Connection,
    /// Time interval between updates
    pub data_refresh_hours: u8,
    /// Only handle owned tokens if set to `true`
    pub owned_entities_only: bool,
    /// Skip non expiring tokens if set to `true`
    pub skip_non_expiring_tokens: bool,
    /// Skip users tokens if set to `true`
    pub skip_users_tokens: bool,
    /// Filter users tokens by username
    pub usernames_filter: Option<HashSet<String>>,
}

impl Config {
    #[instrument(skip_all, err)]
    /// Creates a new [`Config`]
    pub fn new() -> Result<Self, anyhow::Error> {
        let _res = dotenv_override();

        let Ok(token) = env::var("GITLAB_TOKEN") else {
            return Err(anyhow!("env variable GITLAB_TOKEN is not defined"));
        };
        let Ok(hostname) = env::var("GITLAB_HOSTNAME") else {
            return Err(anyhow!("env variable GITLAB_HOSTNAME is not defined"));
        };

        // Checking ACCEPT_INVALID_CERTS env variable
        let accept_invalid_certs = get_bool_or_false("ACCEPT_INVALID_CERTS")?;

        // Checking OWNED_ENTITIES_ONLY env variable
        let owned_entities_only = get_bool_or_false("OWNED_ENTITIES_ONLY")?;

        // Checking MAX_CONCURRENT_REQUESTS env variable
        let max_concurrent_requests = env::var("MAX_CONCURRENT_REQUESTS")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(MAX_CONCURRENT_REQUESTS_DEFAULT);

        // Checking SKIP_USERS_TOKENS env variable
        let skip_users_tokens = get_bool_or_false("SKIP_USERS_TOKENS")?;

        // Checking USERNAMES_FILTER env variable
        let usernames_filter = get_usernames_filter()?;

        if skip_users_tokens && usernames_filter.is_some() {
            warn!("USERNAMES_FILTER is ignored because SKIP_USERS_TOKENS is set to yes");
        }

        // Checking SKIP_NON_EXPIRING_TOKENS env variable
        let skip_non_expiring_tokens = get_bool_or_false("SKIP_NON_EXPIRING_TOKENS")?;

        let data_refresh_hours = match env::var("DATA_REFRESH_HOURS")
            .ok()
            .and_then(|env_value| env_value.parse::<u8>().ok())
        {
            Some(val) if val > 0 && val <= 24 => val,
            Some(val) => {
                warn!(
                    "DATA_REFRESH_HOURS={val} is out of valid range (1-24), using default {DATA_REFRESH_HOURS_DEFAULT}",
                );
                DATA_REFRESH_HOURS_DEFAULT
            }
            None => DATA_REFRESH_HOURS_DEFAULT,
        };

        // Checking MAX_RETRIES env variable
        let max_retries = env::var("MAX_RETRIES")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(MAX_RETRIES_DEFAULT);

        // Checking RETRY_BACKOFF_MS env variable
        let retry_backoff_ms = env::var("RETRY_BACKOFF_MS")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(RETRY_BACKOFF_MS_DEFAULT);

        let connection = Connection::new(
            hostname,
            token,
            accept_invalid_certs,
            max_retries,
            Duration::from_millis(retry_backoff_ms),
        )
        .context("failed to create gitlab_connection")?;

        let bot_users_re = Regex::new("(project|group)_[0-9]+_bot_[0-9a-f]{32,}")
            .context("failed to compile bot_users_re regex")?;

        Ok(Self {
            bot_users_re,
            connection,
            data_refresh_hours,
            concurrent_requests_semaphore: Semaphore::new(max_concurrent_requests),
            owned_entities_only,
            skip_non_expiring_tokens,
            skip_users_tokens,
            usernames_filter,
        })
    }
}

/// Returns the boolean value of `env_var_name`, or `false` if the
/// environment variable is not defined
fn get_bool_or_false(env_var_name: &str) -> Result<bool, anyhow::Error> {
    match env::var(env_var_name) {
        Ok(value) if value == "yes" => Ok(true),
        Ok(value) if value == "no" => Ok(false),
        Ok(value) => Err(anyhow!(
            "invalid value for '{env_var_name}': '{value}'. expected 'yes' or 'no'."
        )),
        Err(env::VarError::NotPresent) => Ok(false),
        Err(env::VarError::NotUnicode(value)) => Err(anyhow!(
            "invalid value for '{env_var_name}': '{}'. expected 'yes' or 'no'.",
            value.display()
        )),
    }
}

/// Returns the usernames configured in `USERNAMES_FILTER`,
/// or `None` if the environment variable is not defined.
fn get_usernames_filter() -> Result<Option<HashSet<String>>, anyhow::Error> {
    match env::var("USERNAMES_FILTER") {
        Ok(value) => {
            let users = value
                .split(',')
                .map(|item| item.trim().to_owned())
                .filter(|user| !user.is_empty())
                .collect();

            Ok(Some(users))
        }
        Err(env::VarError::NotPresent) => Ok(None),
        Err(env::VarError::NotUnicode(value)) => Err(anyhow!(
            "invalid value for 'USERNAMES_FILTER': '{}'.",
            value.display()
        )),
    }
}
