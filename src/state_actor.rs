//! This is the main actor, it handles all [`Message`]

use anyhow::Context as _;
use serde::de::DeserializeOwned;
use std::collections::{BTreeSet, HashMap};
use tokio::sync::{mpsc, oneshot};
use tokio::task::{self, JoinSet};
use tokio::time::Instant;
use tracing::{debug, error, info, instrument, warn};

use crate::config::CONFIG;
use crate::gitlab::group::Group;
use crate::gitlab::pagination::{Fetch, get_paginated_items};
use crate::gitlab::project::Project;
use crate::gitlab::root_resource::GitlabRootResource;
use crate::gitlab::service_account::ServiceAccount;
use crate::gitlab::token::access::AccessToken;
use crate::gitlab::token::deploy::DeployToken;
use crate::gitlab::token::personal::PersonalAccessToken;
use crate::gitlab::token::pipeline::PipelineTriggerToken;
use crate::gitlab::token::{SpecificToken, Token, TokenOrigin, TokenSource};
use crate::gitlab::user::{self, User};

/// Defines possible states
#[derive(Clone, Debug)]
pub enum ActorState {
    /// Stores an error string if [`get_gitlab_data`] fails
    Error(String),
    /// Stores the string that is returned when requesting `/metrics`
    Loaded(String),
    /// First state when the program starts
    Loading,
}

/// Defines the messages handled by the state actor
#[derive(Debug)]
pub enum Message {
    /// Get the state and send it to `respond_to`
    Get {
        /// Channel we have to send the state to
        respond_to: oneshot::Sender<ActorState>,
    },
    /// This message is sent by the update task when it finishes
    Set(Result<String, String>),
    /// This message is only send by the [timer](crate::timer) actor
    Update,
}

/// Handles [`send()`](mpsc::Sender::send) result by dismissing it ;)
async fn send_msg(sender: mpsc::Sender<Message>, msg: Message) {
    match sender.send(msg).await {
        Ok(()) => (),
        Err(err) => {
            // We can't do anything at this point. If this fails, we're in bad shape :(
            error!("failed to send a message: {err}");
        }
    }
}

#[instrument(skip_all, err)]
/// Get tokens from a [`Project`] or a [`Group`]
async fn get_tokens<T>() -> Result<Vec<Token>, anyhow::Error>
where
    T: Clone + GitlabRootResource + TokenSource + DeserializeOwned + Send + Sync + 'static,
{
    info!("getting {}s", T::resource_type_name());

    let mut time = Instant::now();
    let mut res = Vec::new();

    let items = get_paginated_items::<T>(&T::first_url(), Fetch::All)
        .await
        .with_context(|| format!("failed to get {}s", T::resource_type_name()))?;

    info!(
        "got {} {}{} in {:?}",
        items.len(),
        T::resource_type_name(),
        match items.len() {
            0 | 1 => "",
            _ => "s",
        },
        time.elapsed()
    );

    info!("getting all {} tokens", T::resource_type_name());

    time = Instant::now();

    let mut set: JoinSet<Result<Vec<Token>, anyhow::Error>> = JoinSet::new();

    for item in items {
        set.spawn(get_tokens_for_item(item));
    }

    // Now that `set` is initialized, we wait for all the tasks to finish
    // If we get *any* error, the whole function fails
    debug!("waiting for {} tasks to complete", set.len());
    while let Some(join_result) = set.join_next().await {
        res.append(&mut join_result.context("failed to join task")??);
    }
    debug!("tasks completed");

    info!(
        "got all {} tokens in {:?}",
        T::resource_type_name(),
        time.elapsed()
    );

    Ok(res)
}

#[instrument(skip_all, err)]
/// Get all tokens belonging to a single [`Project`] or [`Group`]:
/// access, deploy and pipeline-trigger tokens, plus the personal access
/// tokens of each of its service accounts.
async fn get_tokens_for_item<T>(item: T) -> Result<Vec<Token>, anyhow::Error>
where
    T: TokenSource + Send + Sync + 'static,
{
    let mut set: JoinSet<Result<Vec<Token>, anyhow::Error>> = JoinSet::new();
    let mut res = Vec::new();

    let origin = item.token_origin();

    set.spawn(get_tokens_for_origin::<AccessToken>(
        item.access_tokens_url(),
        origin.clone(),
    ));

    set.spawn(get_tokens_for_origin::<DeployToken>(
        item.deploy_tokens_url(),
        origin.clone(),
    ));

    if let Some(url) = item.pipeline_trigger_tokens_url() {
        set.spawn(get_tokens_for_origin::<PipelineTriggerToken>(url, origin));
    }

    // We are now going get service accounts
    let service_accounts_url = item.service_accounts_url();
    let service_accounts: Vec<ServiceAccount> = get_paginated_items(
        &service_accounts_url,
        Fetch::AllowDisabled(format!(
            "skipping service accounts ({service_accounts_url})"
        )),
    )
    .await
    .with_context(|| format!("failed to get service accounts from {service_accounts_url}"))?;

    for service_account in service_accounts {
        let service_account_pat_url = item.service_account_pat_url(service_account.id);
        let pat_origin = item.service_account_origin(&service_account);
        set.spawn(get_tokens_for_origin::<PersonalAccessToken>(
            service_account_pat_url,
            pat_origin,
        ));
    }

    while let Some(join_result) = set.join_next().await {
        res.append(&mut join_result.context("failed to join task")??);
    }

    Ok(res)
}

/// Get tokens (of type `T`) for a specific [`TokenOrigin`], starting from `url`
async fn get_tokens_for_origin<T>(
    url: String,
    origin: TokenOrigin,
) -> Result<Vec<Token>, anyhow::Error>
where
    T: DeserializeOwned + SpecificToken + Send + 'static,
{
    let tokens = get_paginated_items::<T>(
        &url,
        Fetch::AllowDisabled(format!(
            "skipping {} {} tokens ({url})",
            origin.type_name(),
            T::type_name()
        )),
    )
    .await
    .with_context(|| {
        format!(
            "failed to get {} {} tokens",
            origin.type_name(),
            T::type_name()
        )
    })?;

    Ok(tokens
        .into_iter()
        .filter(|token| !(CONFIG.skip_non_expiring_tokens && token.is_non_expiring()))
        .map(|token| token.into_token(origin.clone()))
        .collect())
}

#[instrument(skip_all, err)]
/// Get users tokens
async fn get_users_tokens() -> Result<Vec<Token>, anyhow::Error> {
    info!("starting");

    let mut res = Vec::new();

    // First, we must check that the token we are using have the necessary rights
    // If not, we return an empty string

    let current_user = user::get_current()
        .await
        .context("failed to get current user")?;

    if current_user.is_admin {
        let time = Instant::now();
        info!("getting {}s", User::resource_type_name());

        let users: Vec<User> = get_paginated_items(&User::first_url(), Fetch::All)
            .await
            .context("failed to get users")?;

        info!(
            "got {} user{} in {:?}",
            users.len(),
            match users.len() {
                0 | 1 => "",
                _ => "s",
            },
            time.elapsed()
        );

        let user_ids: HashMap<_, _> = users
            .iter()
            .filter(|user| !CONFIG.bot_users_re.is_match(&user.username))
            .filter(|user| match &CONFIG.usernames_filter {
                Some(filter) => filter.contains(&user.username),
                None => true,
            })
            .map(|user| (user.id, user.username.as_str()))
            .collect();

        let mut personal_access_tokens: Vec<PersonalAccessToken> =
            get_paginated_items(&PersonalAccessToken::first_url(), Fetch::All)
                .await
                .context("failed to get personal access tokens")?;

        // Retain personal access tokens of users listed in `user_ids`
        personal_access_tokens.retain(|pat| user_ids.contains_key(&pat.user_id));

        if CONFIG.usernames_filter.is_some() && personal_access_tokens.is_empty() {
            warn!("no token matched USERNAMES_FILTER");
        }

        for personal_access_token in personal_access_tokens
            .into_iter()
            .filter(|token| !(CONFIG.skip_non_expiring_tokens && token.is_non_expiring()))
        {
            let username = user_ids
                .get(&personal_access_token.user_id)
                .map_or("", |val| val);

            let origin = TokenOrigin::User {
                user_name: username.to_owned(),
            };

            res.push(personal_access_token.into_token(origin));
        }

        Ok(res)
    } else {
        warn!(
            "can't get users tokens with the current GITLAB_TOKEN (current_user.is_admin == false)"
        );
        Ok(Vec::new())
    }
}

#[instrument(skip_all)]
/// Handles [`Message::Update`] messages
///
/// When finished, it sends its result by sending [`Message::Set`] to the main actor
async fn get_gitlab_data(sender: mpsc::Sender<Message>) {
    info!("starting");
    let time = Instant::now();

    // This variable will be [`Message::Set`] parameter
    let mut return_value = String::from(
        "# HELP gitlab_token_days_remaining Days before Gitlab token expires\n# TYPE gitlab_token_days_remaining gauge\n",
    );

    // Using a tokio JoinSet to run get_tokens_metrics() twice concurrently
    let mut set: JoinSet<Result<Vec<Token>, anyhow::Error>> = JoinSet::new();

    let mut tokens = Vec::new();
    let mut user_tokens = Vec::new();

    set.spawn(get_tokens::<Project>());
    set.spawn(get_tokens::<Group>());

    // Now that `set` is initialized, we wait for all the tasks to finish
    // If we get *any* error, we send an error message
    debug!("waiting for {} tasks to complete", set.len());

    while let Some(join_result) = set.join_next().await {
        let result = join_result
            .map_err(|err| format!("failed to join a task: {err}"))
            .and_then(|task_result| {
                task_result.map_err(|err| format!("failed to get tokens: {err:?}"))
            });

        match result {
            Ok(mut task_tokens) => tokens.append(&mut task_tokens),
            Err(msg) => {
                error!("{msg}");
                send_msg(sender, Message::Set(Err(msg))).await;
                return;
            }
        }
    }

    // Getting user tokens
    if CONFIG.skip_users_tokens {
        debug!("skipping users tokens as requested by SKIP_USERS_TOKENS env variable");
    } else {
        if CONFIG.usernames_filter.is_some() {
            debug!("getting users tokens matching USERNAMES_FILTER");
        } else {
            debug!("getting all users tokens");
        }
        // If we get *any* error, we send an error message
        let result = task::spawn(get_users_tokens())
            .await
            .map_err(|err| format!("failed to join a task: {err}"))
            .and_then(|task_result| {
                task_result.map_err(|err| format!("failed to get user tokens: {err:?}"))
            });

        user_tokens = match result {
            Ok(ok_tokens) => ok_tokens,
            Err(msg) => {
                error!("{msg}");
                send_msg(sender, Message::Set(Err(msg))).await;
                return;
            }
        };

        // Now, we want to filter `user_tokens` so that we only keep those which aren't already in `tokens` (via a project/group ServiceAccount)
        let sa_token_ids = tokens
            .iter()
            .filter(|token| {
                matches!(
                    token.origin(),
                    TokenOrigin::GroupServiceAccount { .. }
                        | TokenOrigin::ProjectServiceAccount { .. }
                )
            })
            .map(Token::id)
            .collect::<BTreeSet<_>>();

        user_tokens = user_tokens
            .into_iter()
            .filter(|token| !sa_token_ids.contains(&token.id()))
            .collect::<Vec<_>>();
    }

    debug!("converting `tokens` and `user_tokens` into metrics");
    let metrics_res = tokens
        .iter()
        .chain(user_tokens.iter())
        .map(String::try_from)
        .collect::<Result<Vec<String>, anyhow::Error>>();

    let metrics = match metrics_res {
        Ok(metrics) => metrics,
        Err(err) => {
            let msg = format!("failed to convert tokens to metrics: {err}");
            error!("{msg}");
            send_msg(sender, Message::Set(Err(msg))).await;
            return;
        }
    };

    return_value = format!("{return_value}{}", metrics.join(""));

    send_msg(sender, Message::Set(Ok(return_value))).await;

    info!("done! got all tokens in {:?}", time.elapsed());
}

#[instrument(skip_all)]
/// Main actor, receives all [`Message`]
pub async fn gitlab_tokens_actor(
    mut receiver: mpsc::Receiver<Message>,
    sender: mpsc::Sender<Message>,
) {
    let mut state = ActorState::Loading;

    // wait for some messages
    loop {
        let Some(msg) = receiver.recv().await else {
            error!("recv failed");
            break;
        };

        match msg {
            Message::Get { respond_to } => {
                debug!("received Message::Get");
                respond_to.send(state.clone()).unwrap_or_else(|_| {
                    warn!("failed to send reponse : oneshot channel was closed");
                });
            }
            Message::Update => {
                // We are going to spawn a async task to get the data from gitlab.
                // This task will send us Message::Set with the result to
                // update our 'state' variable
                debug!("received Message::Update");
                tokio::spawn(get_gitlab_data(sender.clone()));
            }
            Message::Set(gitlab_data) => {
                debug!("received Message::Set");
                match gitlab_data {
                    Ok(data) => {
                        state = ActorState::Loaded(data);
                    }
                    Err(err) => state = ActorState::Error(err),
                }
            }
        }
    }
}
