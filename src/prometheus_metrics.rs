//! Generates the prometheus metrics

use anyhow::Context as _;
use core::{fmt::Write as _, ops::Sub as _};
use std::borrow::Cow;
use time::UtcDateTime;
use tracing::{debug, instrument};

use crate::gitlab::token::Token;

/// Default value when a token has no expiration date
const DEFAULT_TOKEN_VALIDITY_DAYS: u16 = 9999;

impl TryFrom<&Token> for String {
    type Error = anyhow::Error;

    /// Generates a prometheus metric in the expected format.
    /// The metric name is always `gitlab_token_days_remaining` with labels indicating its name, id, type, ...
    #[instrument(err, skip_all)]
    #[inline]
    fn try_from(token: &Token) -> Result<Self, Self::Error> {
        let mut res = Self::new();

        write!(
            res,
            "gitlab_token_days_remaining\
            {{name=\"{}\",\
            id=\"{}\",\
            type=\"{}\",\
            {}=\"{}\",\
            {}\
            {}",
            escape_label_value(token.name()),
            token.id(),
            token.type_(),
            token.origin_type(),
            escape_label_value(token.origin_value()),
            token.origin_details(),
            token.labels().context("failed to generate token labels")?,
        )
        .context("failed to write token details to `res`")?;

        if let Some(expiration_date) = token.expiration_date() {
            let date_now = UtcDateTime::now().date();
            writeln!(
                res,
                ",expires_at=\"{expiration_date}\"}} {}",
                expiration_date.sub(date_now).whole_days()
            )
            .context("failed to write expiration date to `res`")?;
        } else {
            writeln!(res, "}} {DEFAULT_TOKEN_VALIDITY_DAYS}")
                .context("failed to write default token validity days to `res`")?;
        }

        debug!("{}", res.replace('\n', ""));
        Ok(res)
    }
}

/// Escapes a label value for the [prometheus text exposition format](https://prometheus.io/docs/instrumenting/exposition_formats/#text-format-details)
///
/// The backslash, double-quote and line feed characters have to be written as
/// `\\`, `\"` and `\n`.
///
/// Borrows when there is nothing to escape, which is the common case.
pub fn escape_label_value(value: &str) -> Cow<'_, str> {
    if value.contains(['\\', '"', '\n']) {
        let mut escaped = String::with_capacity(value.len());
        for character in value.chars() {
            match character {
                '\\' => escaped.push_str("\\\\"),
                '"' => escaped.push_str("\\\""),
                '\n' => escaped.push_str("\\n"),
                _ => escaped.push(character),
            }
        }
        Cow::Owned(escaped)
    } else {
        Cow::Borrowed(value)
    }
}

//-------------------------------------------
//
// Unit tests
//
// ------------------------------------------

#[cfg(test)]
mod tests {
    use prometheus_parse::{Scrape, Value};
    use serde::Deserialize;
    use time::{
        Date,
        Month::{December, February, June},
        Timestamp,
        ext::NumericalStdDuration,
    };

    use crate::{
        config::DATE_FORMAT,
        gitlab::token::{
            HasScopes, Token, TokenOrigin,
            access::{AccessLevel, AccessToken, AccessTokenScope},
            deploy::{DeployToken, DeployTokenScope},
            deserialize_optional_date,
            personal::{PersonalAccessToken, PersonalAccessTokenScope},
            pipeline::{Owner, PipelineTriggerToken},
        },
        prometheus_metrics::{DEFAULT_TOKEN_VALIDITY_DAYS, escape_label_value},
    };

    /*
     * Utility functions
     */
    fn default_access_token() -> AccessToken {
        AccessToken {
            access_level: AccessLevel::Guest,
            active: true,
            expires_at: Some(Date::parse("2119-05-14", DATE_FORMAT).unwrap()),
            id: 1234,
            name: "access_token".to_string(),
            revoked: false,
            scopes: vec![AccessTokenScope::Api],
        }
    }

    fn default_personal_access_token() -> PersonalAccessToken {
        PersonalAccessToken {
            active: true,
            expires_at: Some(Date::parse("2139-01-01", DATE_FORMAT).unwrap()),
            id: 1234,
            name: "user_token".to_owned(),
            revoked: false,
            scopes: vec![PersonalAccessTokenScope::ReadRepository],
            user_id: 123,
        }
    }

    fn default_deploy_token() -> DeployToken {
        DeployToken {
            expired: false,
            expires_at: Some(Date::parse("2115-06-11", DATE_FORMAT).unwrap()),
            id: 1234,
            name: "deploy_token".to_string(),
            revoked: false,
            scopes: vec![DeployTokenScope::ReadVirtualRegistry],
            username: "default_username".to_string(),
        }
    }

    fn default_pipeline_trigger_token() -> PipelineTriggerToken {
        PipelineTriggerToken {
            description: "default_pipeline_trigger_token".to_string(),
            expires_at: Some(Date::parse("2189-02-07", DATE_FORMAT).unwrap()),
            id: 5678,
            owner: Owner {
                id: 222,
                username: "default_username".to_string(),
            },
        }
    }

    fn default_project_origin() -> TokenOrigin {
        TokenOrigin::Project {
            project_name: "default_project".to_owned(),
            web_url: "default_project_web_url".to_owned(),
        }
    }

    fn default_project_service_account_origin() -> TokenOrigin {
        TokenOrigin::ProjectServiceAccount {
            project_name: "default_project".to_owned(),
            service_account_name: "default_service_account_name".to_owned(),
            service_account_username: "default_service_account_username".to_owned(),
            web_url: "default_project_web_url".to_owned(),
        }
    }

    fn default_group_origin() -> TokenOrigin {
        TokenOrigin::Group {
            group_name: "default_group".to_owned(),
            web_url: "default_group_web_url".to_owned(),
        }
    }

    fn default_group_service_account_origin() -> TokenOrigin {
        TokenOrigin::GroupServiceAccount {
            group_name: "default_group".to_owned(),
            service_account_name: "default_service_account_name".to_owned(),
            service_account_username: "default_service_account_username".to_owned(),
            web_url: "default_group_web_url".to_owned(),
        }
    }

    fn default_user_origin() -> TokenOrigin {
        TokenOrigin::User {
            user_name: "user_name".to_owned(),
        }
    }

    fn web_url(origin: &TokenOrigin) -> Option<&str> {
        match origin {
            TokenOrigin::Group { web_url, .. }
            | TokenOrigin::GroupServiceAccount { web_url, .. }
            | TokenOrigin::Project { web_url, .. }
            | TokenOrigin::ProjectServiceAccount { web_url, .. } => Some(web_url),
            TokenOrigin::User { .. } => None,
        }
    }

    // Destructures a `Token` into its fields : `token` and `origin`
    macro_rules! destructure_token {
        ($token:expr, $kind:ident) => {{
            match $token {
                Token::$kind {
                    ref token,
                    ref origin,
                } => (token, origin),
                _ => panic!(),
            }
        }};
    }

    /*
     * Tests
     */
    #[test]
    fn escape_label_value_escapes_backslash_quote_and_line_feed() {
        assert_eq!(escape_label_value("nothing special"), "nothing special");
        assert_eq!(escape_label_value(r#"a"b"#), r#"a\"b"#);
        assert_eq!(escape_label_value(r"a\b"), r"a\\b");
        assert_eq!(escape_label_value("a\nb"), r"a\nb");
        assert_eq!(escape_label_value("a\nb\"c\\d"), r#"a\nb\"c\\d"#);
    }

    #[test]
    fn default_project_access_token_metric_is_valid() {
        let token = Token::AccessToken {
            token: default_access_token(),
            origin: default_project_origin(),
        };
        let metric = String::try_from(&token).unwrap();
        assert!(metric.ends_with('\n'));

        let (access_token, origin) = destructure_token!(token, AccessToken);

        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        assert_eq!(scrape.samples.len(), 1);
        let sample = &scrape.samples[0];

        assert_eq!(sample.metric, "gitlab_token_days_remaining");
        assert_eq!(sample.labels["name"], access_token.name);
        assert_eq!(sample.labels["id"], access_token.id.to_string());
        assert_eq!(sample.labels["type"], token.type_());
        assert!(sample.labels.get(token.origin_type()).is_some());
        assert_eq!(sample.labels[token.origin_type()], token.origin_value());
        assert!(sample.labels.get("project_name").is_none());
        assert!(sample.labels.get("group_name").is_none());
        assert!(sample.labels.get("service_account_username").is_none());
        assert_eq!(sample.labels["active"], access_token.active.to_string());
        assert_eq!(sample.labels["revoked"], access_token.revoked.to_string());
        assert_eq!(sample.labels["scopes"], access_token.scopes().unwrap());
        assert_eq!(
            sample.labels["access_level"],
            format!("{}", access_token.access_level)
        );
        assert!(sample.labels.get("expired").is_none());
        assert!(sample.labels.get("username").is_none());
        assert_eq!(sample.labels["web_url"], web_url(origin).unwrap());
        assert_eq!(
            sample.labels["expires_at"],
            access_token.expires_at.unwrap().to_string()
        );
    }

    #[test]
    fn default_group_access_token_metric_is_valid() {
        let token = Token::AccessToken {
            token: default_access_token(),
            origin: default_group_origin(),
        };
        let metric = String::try_from(&token).unwrap();
        assert!(metric.ends_with('\n'));

        let (access_token, origin) = destructure_token!(token, AccessToken);

        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        assert_eq!(scrape.samples.len(), 1);
        let sample = &scrape.samples[0];

        assert_eq!(sample.metric, "gitlab_token_days_remaining");
        assert_eq!(sample.labels["name"], access_token.name);
        assert_eq!(sample.labels["id"], access_token.id.to_string());
        assert_eq!(sample.labels["type"], token.type_());
        assert!(sample.labels.get(token.origin_type()).is_some());
        assert_eq!(sample.labels[token.origin_type()], token.origin_value());
        assert!(sample.labels.get("project_name").is_none());
        assert!(sample.labels.get("group_name").is_none());
        assert!(sample.labels.get("service_account_username").is_none());
        assert_eq!(sample.labels["active"], access_token.active.to_string());
        assert_eq!(sample.labels["revoked"], access_token.revoked.to_string());
        assert_eq!(sample.labels["scopes"], access_token.scopes().unwrap());
        assert_eq!(
            sample.labels["access_level"],
            format!("{}", access_token.access_level)
        );
        assert!(sample.labels.get("expired").is_none());
        assert!(sample.labels.get("username").is_none());
        assert_eq!(sample.labels["web_url"], web_url(origin).unwrap());
        assert_eq!(
            sample.labels["expires_at"],
            access_token.expires_at.unwrap().to_string()
        );
    }

    #[test]
    fn default_user_personal_access_token_metric_is_valid() {
        let token = Token::PersonalAccessToken {
            token: default_personal_access_token(),
            origin: default_user_origin(),
        };
        let metric = String::try_from(&token).unwrap();
        assert!(metric.ends_with('\n'));

        let (pat, _) = destructure_token!(token, PersonalAccessToken);

        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        assert_eq!(scrape.samples.len(), 1);
        let sample = &scrape.samples[0];

        assert_eq!(sample.metric, "gitlab_token_days_remaining");
        assert_eq!(sample.labels["name"], pat.name);
        assert_eq!(sample.labels["id"], pat.id.to_string());
        assert_eq!(sample.labels["type"], token.type_());
        assert!(sample.labels.get(token.origin_type()).is_some());
        assert_eq!(sample.labels[token.origin_type()], token.origin_value());
        assert!(sample.labels.get("project_name").is_none());
        assert!(sample.labels.get("group_name").is_none());
        assert!(sample.labels.get("service_account_username").is_none());
        assert_eq!(sample.labels["active"], pat.active.to_string());
        assert_eq!(sample.labels["revoked"], pat.revoked.to_string());
        assert_eq!(sample.labels["scopes"], pat.scopes().unwrap());
        assert!(sample.labels.get("access_level").is_none());
        assert!(sample.labels.get("expired").is_none());
        assert!(sample.labels.get("username").is_none());
        assert!(sample.labels.get("web_url").is_none());
        assert_eq!(
            sample.labels["expires_at"],
            pat.expires_at.unwrap().to_string()
        );
    }

    #[test]
    fn default_project_deploy_token_metric_is_valid() {
        let token = Token::DeployToken {
            token: default_deploy_token(),
            origin: default_project_origin(),
        };
        let metric = String::try_from(&token).unwrap();
        assert!(metric.ends_with('\n'));

        let (deploy_token, origin) = destructure_token!(token, DeployToken);

        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        assert_eq!(scrape.samples.len(), 1);
        let sample = &scrape.samples[0];

        assert_eq!(sample.metric, "gitlab_token_days_remaining");
        assert_eq!(sample.labels["name"], deploy_token.name);
        assert_eq!(sample.labels["id"], deploy_token.id.to_string());
        assert_eq!(sample.labels["type"], token.type_());
        assert!(sample.labels.get(token.origin_type()).is_some());
        assert_eq!(sample.labels[token.origin_type()], token.origin_value());
        assert!(sample.labels.get("project_name").is_none());
        assert!(sample.labels.get("group_name").is_none());
        assert!(sample.labels.get("service_account_username").is_none());
        assert!(sample.labels.get("active").is_none());
        assert_eq!(sample.labels["revoked"], deploy_token.revoked.to_string());
        assert_eq!(sample.labels["scopes"], deploy_token.scopes().unwrap());
        assert!(sample.labels.get("access_level").is_none());
        assert_eq!(sample.labels["expired"], deploy_token.expired.to_string());
        assert_eq!(sample.labels["username"], deploy_token.username);
        assert_eq!(sample.labels["web_url"], web_url(origin).unwrap());
        assert_eq!(
            sample.labels["expires_at"],
            deploy_token.expires_at.unwrap().to_string()
        );
    }

    #[test]
    fn default_group_deploy_token_metric_is_valid() {
        let token = Token::DeployToken {
            token: default_deploy_token(),
            origin: default_group_origin(),
        };
        let metric = String::try_from(&token).unwrap();
        assert!(metric.ends_with('\n'));

        let (deploy_token, origin) = destructure_token!(token, DeployToken);

        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        assert_eq!(scrape.samples.len(), 1);
        let sample = &scrape.samples[0];

        assert_eq!(sample.metric, "gitlab_token_days_remaining");
        assert_eq!(sample.labels["name"], deploy_token.name);
        assert_eq!(sample.labels["id"], deploy_token.id.to_string());
        assert_eq!(sample.labels["type"], token.type_());
        assert!(sample.labels.get(token.origin_type()).is_some());
        assert_eq!(sample.labels[token.origin_type()], token.origin_value());
        assert!(sample.labels.get("project_name").is_none());
        assert!(sample.labels.get("group_name").is_none());
        assert!(sample.labels.get("service_account_username").is_none());
        assert!(sample.labels.get("active").is_none());
        assert_eq!(sample.labels["revoked"], deploy_token.revoked.to_string());
        assert_eq!(sample.labels["scopes"], deploy_token.scopes().unwrap());
        assert!(sample.labels.get("access_level").is_none());
        assert_eq!(sample.labels["expired"], deploy_token.expired.to_string());
        assert_eq!(sample.labels["username"], deploy_token.username);
        assert_eq!(sample.labels["web_url"], web_url(origin).unwrap());
        assert_eq!(
            sample.labels["expires_at"],
            deploy_token.expires_at.unwrap().to_string()
        );
    }

    #[test]
    fn default_project_pipeline_trigger_token_metric_is_valid() {
        let token = Token::PipelineTriggerToken {
            token: default_pipeline_trigger_token(),
            origin: default_project_origin(),
        };
        let metric = String::try_from(&token).unwrap();
        assert!(metric.ends_with('\n'));

        let (trigger_token, origin) = destructure_token!(token, PipelineTriggerToken);

        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        assert_eq!(scrape.samples.len(), 1);
        let sample = &scrape.samples[0];

        assert_eq!(sample.metric, "gitlab_token_days_remaining");
        assert_eq!(sample.labels["name"], trigger_token.description);
        assert_eq!(sample.labels["id"], trigger_token.id.to_string());
        assert_eq!(sample.labels["type"], token.type_());
        assert!(sample.labels.get(token.origin_type()).is_some());
        assert_eq!(sample.labels[token.origin_type()], token.origin_value());
        assert!(sample.labels.get("project_name").is_none());
        assert!(sample.labels.get("group_name").is_none());
        assert!(sample.labels.get("service_account_username").is_none());
        assert!(sample.labels.get("active").is_none());
        assert!(sample.labels.get("revoked").is_none());
        assert!(sample.labels.get("scopes").is_none());
        assert!(sample.labels.get("access_level").is_none());
        assert!(sample.labels.get("expired").is_none());
        assert_eq!(sample.labels["username"], trigger_token.owner.username);
        assert_eq!(sample.labels["web_url"], web_url(origin).unwrap());
        assert_eq!(
            sample.labels["expires_at"],
            trigger_token.expires_at.unwrap().to_string()
        );
    }

    #[test]
    fn default_project_service_account_personal_access_token_metric_is_valid() {
        let token = Token::PersonalAccessToken {
            token: default_personal_access_token(),
            origin: default_project_service_account_origin(),
        };
        let metric = String::try_from(&token).unwrap();
        assert!(metric.ends_with('\n'));

        let (pat, origin) = destructure_token!(token, PersonalAccessToken);
        let (project_name, sa_username) = match origin {
            TokenOrigin::ProjectServiceAccount {
                project_name,
                service_account_username,
                ..
            } => (project_name, service_account_username),
            _ => unreachable!(),
        };

        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        assert_eq!(scrape.samples.len(), 1);
        let sample = &scrape.samples[0];

        assert_eq!(sample.metric, "gitlab_token_days_remaining");
        assert_eq!(sample.labels["name"], pat.name);
        assert_eq!(sample.labels["id"], pat.id.to_string());
        assert_eq!(sample.labels["type"], token.type_());
        assert_eq!(sample.labels[token.origin_type()], token.origin_value());
        assert_eq!(sample.labels["project_name"], *project_name);
        assert_eq!(sample.labels["service_account_username"], *sa_username);
        assert_eq!(sample.labels["active"], pat.active.to_string());
        assert_eq!(sample.labels["revoked"], pat.revoked.to_string());
        assert_eq!(sample.labels["scopes"], pat.scopes().unwrap());
        assert!(sample.labels.get("access_level").is_none());
        assert!(sample.labels.get("expired").is_none());
        assert!(sample.labels.get("username").is_none());
        assert_eq!(sample.labels["web_url"], web_url(origin).unwrap());
        assert_eq!(
            sample.labels["expires_at"],
            pat.expires_at.unwrap().to_string()
        );
    }

    #[test]
    fn default_group_service_account_personal_access_token_metric_is_valid() {
        let token = Token::PersonalAccessToken {
            token: default_personal_access_token(),
            origin: default_group_service_account_origin(),
        };
        let metric = String::try_from(&token).unwrap();
        assert!(metric.ends_with('\n'));

        let (pat, origin) = destructure_token!(token, PersonalAccessToken);
        let (group_name, sa_username) = match origin {
            TokenOrigin::GroupServiceAccount {
                group_name,
                service_account_username,
                ..
            } => (group_name, service_account_username),
            _ => unreachable!(),
        };

        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        assert_eq!(scrape.samples.len(), 1);
        let sample = &scrape.samples[0];

        assert_eq!(sample.metric, "gitlab_token_days_remaining");
        assert_eq!(sample.labels["name"], pat.name);
        assert_eq!(sample.labels["id"], pat.id.to_string());
        assert_eq!(sample.labels["type"], token.type_());
        assert_eq!(sample.labels[token.origin_type()], token.origin_value());
        assert_eq!(sample.labels["group_name"], *group_name);
        assert_eq!(sample.labels["service_account_username"], *sa_username);
        assert_eq!(sample.labels["active"], pat.active.to_string());
        assert_eq!(sample.labels["revoked"], pat.revoked.to_string());
        assert_eq!(sample.labels["scopes"], pat.scopes().unwrap());
        assert!(sample.labels.get("access_level").is_none());
        assert!(sample.labels.get("expired").is_none());
        assert!(sample.labels.get("username").is_none());
        assert_eq!(sample.labels["web_url"], web_url(origin).unwrap());
        assert_eq!(
            sample.labels["expires_at"],
            pat.expires_at.unwrap().to_string()
        );
    }

    #[test]
    // We don't need to check every token type, token.name is always escaped
    // cf `impl TryFrom<&Token> for String`
    fn token_name_with_special_characters_is_escaped() {
        let mut user_token = default_personal_access_token();
        user_token.name = r#"MacBook Pro 14" registry R\W"#.to_string();
        user_token.name.push_str("\nTest");

        let token = Token::PersonalAccessToken {
            token: user_token,
            origin: default_user_origin(),
        };

        let metric = String::try_from(&token).unwrap();

        // prometheus-scrape "unescapes" label values. So we use `contains()`
        // to confirm that label values have been properly escaped
        assert!(metric.contains(r#"name="MacBook Pro 14\" registry R\\W\nTest""#));
    }

    #[test]
    fn project_origin_project_name_is_escaped() {
        let mut project_name = String::from("project \" name \\ ");
        project_name.push_str("\nTest");
        let origin = TokenOrigin::Project {
            project_name,
            web_url: "NA".to_string(),
        };

        let token = Token::AccessToken {
            token: default_access_token(),
            origin,
        };

        let metric = String::try_from(&token).unwrap();

        // prometheus-scrape "unescapes" label values. So we use `contains()`
        // to confirm that label values have been properly escaped
        assert!(metric.contains(r#"project="project \" name \\ \nTest""#));
    }

    #[test]
    fn project_origin_web_url_is_escaped() {
        let mut web_url = String::from("http \" :www \\ ");
        web_url.push_str("\nTest");
        let origin = TokenOrigin::Project {
            project_name: "project_name".to_string(),
            web_url,
        };

        let token = Token::AccessToken {
            token: default_access_token(),
            origin,
        };

        let metric = String::try_from(&token).unwrap();

        // prometheus-scrape "unescapes" label values. So we use `contains()`
        // to confirm that label values have been properly escaped
        assert!(metric.contains(r#"web_url="http \" :www \\ \nTest""#));
    }

    #[test]
    fn group_origin_group_name_is_escaped() {
        let mut group_name = String::from("group \" name \\ ");
        group_name.push_str("\nTest");
        let origin = TokenOrigin::Group {
            group_name,
            web_url: "NA".to_string(),
        };

        let token = Token::AccessToken {
            token: default_access_token(),
            origin,
        };

        let metric = String::try_from(&token).unwrap();

        // prometheus-scrape "unescapes" label values. So we use `contains()`
        // to confirm that label values have been properly escaped
        assert!(metric.contains(r#"group="group \" name \\ \nTest""#));
    }

    #[test]
    fn group_origin_web_url_is_escaped() {
        let mut web_url = String::from("http \" :www \\ ");
        web_url.push_str("\nTest");
        let origin = TokenOrigin::Group {
            group_name: "group_name".to_string(),
            web_url,
        };

        let token = Token::AccessToken {
            token: default_access_token(),
            origin,
        };

        let metric = String::try_from(&token).unwrap();

        // prometheus-scrape "unescapes" label values. So we use `contains()`
        // to confirm that label values have been properly escaped
        assert!(metric.contains(r#"web_url="http \" :www \\ \nTest""#));
    }

    #[test]
    fn user_origin_user_name_is_escaped() {
        let mut user_name = String::from("user \" name \\ ");
        user_name.push_str("\nTest");
        let origin = TokenOrigin::User { user_name };

        let token = Token::PersonalAccessToken {
            token: default_personal_access_token(),
            origin,
        };

        let metric = String::try_from(&token).unwrap();

        // prometheus-scrape "unescapes" label values. So we use `contains()`
        // to confirm that label values have been properly escaped
        assert!(metric.contains(r#"user="user \" name \\ \nTest""#));
    }

    #[test]
    fn project_service_account_origin_service_account_name_is_escaped() {
        let mut service_account_name = String::from("project service\"account name\\ ");
        service_account_name.push_str("\nTest");
        let origin = TokenOrigin::ProjectServiceAccount {
            project_name: "project_name".to_string(),
            service_account_username: "none".to_string(),
            service_account_name,
            web_url: "NA".to_string(),
        };

        let token = Token::PersonalAccessToken {
            token: default_personal_access_token(),
            origin,
        };

        let metric = String::try_from(&token).unwrap();

        // prometheus-scrape "unescapes" label values. So we use `contains()`
        // to confirm that label values have been properly escaped
        assert!(
            metric.contains(r#"project_service_account="project service\"account name\\ \nTest""#)
        );
        dbg!(metric);
    }

    #[test]
    fn project_service_account_origin_web_url_is_escaped() {
        let mut web_url = String::from("http \" :project \\ ");
        web_url.push_str("\nTest");
        let origin = TokenOrigin::ProjectServiceAccount {
            project_name: "none".to_string(),
            service_account_name: "none".to_string(),
            service_account_username: "none".to_string(),
            web_url,
        };

        let token = Token::PersonalAccessToken {
            token: default_personal_access_token(),
            origin,
        };

        let metric = String::try_from(&token).unwrap();

        // prometheus-scrape "unescapes" label values. So we use `contains()`
        // to confirm that label values have been properly escaped
        assert!(metric.contains(r#"web_url="http \" :project \\ \nTest""#));
    }

    #[test]
    fn group_service_account_origin_service_account_name_is_escaped() {
        let mut service_account_name = String::from("group\\service\"account\\ ");
        service_account_name.push_str("\nTest");
        let origin = TokenOrigin::GroupServiceAccount {
            group_name: "group_name".to_string(),
            service_account_username: "none".to_string(),
            service_account_name,
            web_url: "NA".to_string(),
        };

        let token = Token::PersonalAccessToken {
            token: default_personal_access_token(),
            origin,
        };

        let metric = String::try_from(&token).unwrap();

        // prometheus-scrape "unescapes" label values. So we use `contains()`
        // to confirm that label values have been properly escaped
        assert!(metric.contains(r#"group_service_account="group\\service\"account\\ \nTest""#));
    }

    #[test]
    fn group_service_account_origin_web_url_is_escaped() {
        let mut web_url = String::from("http \" :group \\ ");
        web_url.push_str("\nTest");
        let origin = TokenOrigin::GroupServiceAccount {
            group_name: "none".to_string(),
            service_account_name: "none".to_string(),
            service_account_username: "none".to_string(),
            web_url,
        };

        let token = Token::PersonalAccessToken {
            token: default_personal_access_token(),
            origin,
        };

        let metric = String::try_from(&token).unwrap();

        // prometheus-scrape "unescapes" label values. So we use `contains()`
        // to confirm that label values have been properly escaped
        assert!(metric.contains(r#"web_url="http \" :group \\ \nTest""#));
    }

    #[test]
    fn deploy_token_username_is_escaped() {
        let mut token = default_deploy_token();
        let mut username = String::from("user \" \\name \\");
        username.push_str("\nTest");
        token.username = username;

        let token = Token::DeployToken {
            token,
            origin: default_project_origin(),
        };

        let metric = String::try_from(&token).unwrap();

        // prometheus-scrape "unescapes" label values. So we use `contains()`
        // to confirm that label values have been properly escaped
        assert!(metric.contains(r#"username="user \" \\name \\\nTest""#));
    }

    #[test]
    fn pipeline_trigger_token_owner_username_is_escaped() {
        let mut token = default_pipeline_trigger_token();
        token.owner.username = "owner \" user\\name \\".to_string();
        token.owner.username.push_str("\nTest");

        let token = Token::PipelineTriggerToken {
            token,
            origin: default_project_origin(),
        };

        let metric = String::try_from(&token).unwrap();

        // prometheus-scrape "unescapes" label values. So we use `contains()`
        // to confirm that label values have been properly escaped
        assert!(metric.contains(r#"username="owner \" user\\name \\\nTest""#));
    }

    #[test]
    // Check if the metric's value (the number of days before the token expires) is correct
    //
    // We don't need to check every token type, since the metric calculation is the same for
    // all of them. cf `impl TryFrom<&Token> for String`
    fn project_access_token_valid_days_remaining() {
        const DAYS: u64 = 44;

        let mut access_token = default_access_token();
        access_token.expires_at = Some(
            Timestamp::now()
                .date()
                .checked_add_std(DAYS.std_days())
                .unwrap(),
        );

        let token = Token::AccessToken {
            token: access_token,
            origin: default_project_origin(),
        };

        let metric = String::try_from(&token).unwrap();
        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        assert_eq!(scrape.samples[0].value, Value::Untyped(44.0));
    }

    #[test]
    // Check if non expiring project token metrics are rendered correctly
    //
    // We don't need to check every token type, since the metric calculation is the same for
    // all of them. cf `impl TryFrom<&Token> for String`
    fn project_access_token_no_expiration() {
        let mut deploy_token = default_deploy_token();
        deploy_token.expires_at = None;

        let token = Token::DeployToken {
            token: deploy_token,
            origin: default_group_origin(),
        };

        let metric = String::try_from(&token).unwrap();
        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        let sample = &scrape.samples[0];
        assert_eq!(
            sample.value,
            Value::Untyped(DEFAULT_TOKEN_VALIDITY_DAYS as f64)
        );

        assert!(sample.labels.get("expires_at").is_none());
    }

    #[test]
    // Check if a project pipeline trigger token with an expiry date with a 5 digits year is
    // rendered correctly
    //
    // We don't need to check every token type, since the metric calculation is the same for
    // all of them. cf `impl TryFrom<&Token> for String`
    fn project_pipeline_trigger_token_expiry_year_10000() {
        let mut pipeline_token = default_pipeline_trigger_token();
        pipeline_token.expires_at = Some(Date::from_calendar_date(10_000, December, 31).unwrap());

        let token = Token::PipelineTriggerToken {
            token: pipeline_token,
            origin: default_project_origin(),
        };

        let metric = String::try_from(&token).unwrap();
        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        assert_eq!(scrape.samples[0].labels["expires_at"], "+10000-12-31");
    }

    #[test]
    // Check if a project access token with an expiry date with a 6 digits year is rendered correctly
    //
    // We don't need to check every token type, since the metric calculation is the same for
    // all of them. cf `impl TryFrom<&Token> for String`
    fn project_access_token_expiry_year_250000() {
        let mut project_token = default_access_token();
        project_token.expires_at = Some(Date::from_calendar_date(250_000, June, 29).unwrap());

        let token = Token::AccessToken {
            token: project_token,
            origin: default_project_origin(),
        };

        let metric = String::try_from(&token).unwrap();
        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        assert_eq!(scrape.samples[0].labels["expires_at"], "+250000-06-29");
    }

    #[test]
    fn access_token_one_scope_is_valid() {
        let mut access_token = default_access_token();
        access_token.scopes = vec![AccessTokenScope::ReadApi];

        let token = Token::AccessToken {
            token: access_token,
            origin: default_project_origin(),
        };

        let metric = String::try_from(&token).unwrap();
        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        assert_eq!(scrape.samples[0].labels["scopes"], "[read_api]");
    }

    #[test]
    fn access_token_multiple_scopes_are_valid() {
        let mut access_token = default_access_token();
        access_token.scopes = vec![
            AccessTokenScope::WriteRegistry,
            AccessTokenScope::Api,
            AccessTokenScope::CreateRunner,
        ];

        let token = Token::AccessToken {
            token: access_token,
            origin: default_project_origin(),
        };

        let metric = String::try_from(&token).unwrap();
        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        assert_eq!(
            scrape.samples[0].labels["scopes"],
            "[write_registry,api,create_runner]"
        );
    }

    #[test]
    fn personal_access_token_one_scope_is_valid() {
        let mut personal_access_token = default_personal_access_token();
        personal_access_token.scopes = vec![PersonalAccessTokenScope::ReadApi];

        let token = Token::PersonalAccessToken {
            token: personal_access_token,
            origin: default_user_origin(),
        };

        let metric = String::try_from(&token).unwrap();
        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        assert_eq!(scrape.samples[0].labels["scopes"], "[read_api]");
    }

    #[test]
    fn personal_access_token_mutiple_scopes_are_valid() {
        let mut personal_access_token = default_personal_access_token();
        personal_access_token.scopes = vec![
            PersonalAccessTokenScope::ReadApi,
            PersonalAccessTokenScope::Sudo,
            PersonalAccessTokenScope::AiFeatures,
        ];

        let token = Token::PersonalAccessToken {
            token: personal_access_token,
            origin: default_user_origin(),
        };

        let metric = String::try_from(&token).unwrap();
        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        assert_eq!(
            scrape.samples[0].labels["scopes"],
            "[read_api,sudo,ai_features]"
        );
    }

    #[test]
    fn deploy_token_one_scope_is_valid() {
        let mut deploy_token = default_deploy_token();
        deploy_token.scopes = vec![DeployTokenScope::ReadRegistry];

        let token = Token::DeployToken {
            token: deploy_token,
            origin: default_group_origin(),
        };

        let metric = String::try_from(&token).unwrap();
        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        assert_eq!(scrape.samples[0].labels["scopes"], "[read_registry]");
    }

    #[test]
    fn deploy_token_mutiple_scopes_are_valid() {
        let mut deploy_token = default_deploy_token();
        deploy_token.scopes = vec![
            DeployTokenScope::ReadRepository,
            DeployTokenScope::WriteVirtualRegistry,
        ];

        let token = Token::DeployToken {
            token: deploy_token,
            origin: default_group_origin(),
        };

        let metric = String::try_from(&token).unwrap();
        let scrape = Scrape::parse(std::iter::once(Ok(metric))).unwrap();
        assert_eq!(
            scrape.samples[0].labels["scopes"],
            "[read_repository,write_virtual_registry]"
        );
    }

    #[derive(Debug, Deserialize)]
    struct TestDate {
        #[serde(default, deserialize_with = "deserialize_optional_date")]
        date: Option<Date>,
    }

    #[test]
    fn test_deserialize_missing_date() {
        let result: TestDate = serde_json::from_str("{}").unwrap();

        assert_eq!(result.date, None);
    }

    #[test]
    fn test_deserialize_valid_date() {
        let result: TestDate = serde_json::from_str(r#"{"date": "2025-06-28"}"#).unwrap();

        assert_eq!(
            result.date,
            Some(Date::from_calendar_date(2025, June, 28).unwrap())
        );
    }

    #[test]
    fn test_deserialize_invalid_date_month01() {
        let result: Result<TestDate, serde_json::Error> =
            serde_json::from_str(r#"{"date": "2025-16-28"}"#);

        assert!(result.is_err());
    }

    #[test]
    fn test_deserialize_invalid_date_month02() {
        let result: Result<TestDate, serde_json::Error> =
            serde_json::from_str(r#"{"date": "2025-6-28"}"#);

        assert!(result.is_err());
    }

    #[test]
    fn test_deserialize_invalid_date_day() {
        let result: Result<TestDate, serde_json::Error> =
            serde_json::from_str(r#"{"date": "2025-06-38"}"#);

        assert!(result.is_err());
    }

    #[test]
    fn test_deserialize_null_date() {
        let result: TestDate = serde_json::from_str(r#"{"date": null}"#).unwrap();

        assert_eq!(result.date, None);
    }

    #[test]
    fn test_deserialize_deploy_token_valid_date() {
        let result: TestDate =
            serde_json::from_str(r#"{"date": "2020-02-14T00:00:00.000Z"}"#).unwrap();

        assert_eq!(
            result.date,
            Some(Date::from_calendar_date(2020, February, 14).unwrap())
        );
    }

    #[test]
    fn test_deserialize_invalid_date_str() {
        let result: Result<TestDate, serde_json::Error> =
            serde_json::from_str(r#"{"date": "NO A DATE!!"}"#);
        assert!(result.is_err());
    }

    #[test]
    fn test_deserialize_invalid_date_month_with_tz() {
        let result: Result<TestDate, serde_json::Error> =
            serde_json::from_str(r#"{"date": "2020-23-14T00:00:00.000Z"}"#);
        assert!(result.is_err());
    }

    #[test]
    fn test_deserialize_invalid_date_day_with_tz() {
        let result: Result<TestDate, serde_json::Error> =
            serde_json::from_str(r#"{"date": "2020-02-64T00:00:00.000Z"}"#);
        assert!(result.is_err());
    }
}
