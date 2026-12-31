//! gitlab group definition and traits implementations

use serde::Deserialize;

use crate::{
    config::CONFIG,
    gitlab::{
        root_resource::GitlabRootResource,
        service_account::ServiceAccount,
        token::{TokenOrigin, TokenSource, access::AccessLevel},
    },
};

/// Defines a [gitlab group](https://docs.gitlab.com/api/groups/)
#[derive(Clone, Debug, Deserialize)]
pub struct Group {
    /// Group full path
    pub full_path: String,
    /// Group id
    pub id: u64,
    /// Group URL
    pub web_url: String,
}

impl GitlabRootResource for Group {
    #[expect(clippy::as_conversions, reason = "AccessLevel values are < 255")]
    fn first_url() -> String {
        format!(
            "https://{}/api/v4/groups?per_page=100&archived=false{}",
            CONFIG.connection.hostname,
            if CONFIG.owned_entities_only {
                // `min_access_level` requires an integer, so we use `as u8` to get the numeric value
                format!("&min_access_level={}", AccessLevel::Owner as u8)
            } else {
                String::new()
            }
        )
    }

    fn resource_type_name() -> &'static str {
        "group"
    }
}

impl TokenSource for Group {
    fn access_tokens_url(&self) -> String {
        format!(
            "https://{}/api/v4/groups/{}/access_tokens?per_page=100",
            CONFIG.connection.hostname, self.id
        )
    }

    fn deploy_tokens_url(&self) -> String {
        format!(
            "https://{}/api/v4/groups/{}/deploy_tokens?per_page=100",
            CONFIG.connection.hostname, self.id
        )
    }

    fn pipeline_trigger_tokens_url(&self) -> Option<String> {
        // Pipeline trigger tokens are only supported on `Project`
        None
    }

    fn service_account_origin(&self, service_account: &ServiceAccount) -> TokenOrigin {
        TokenOrigin::GroupServiceAccount {
            group_name: self.full_path.clone(),
            service_account_name: service_account.name.clone(),
            service_account_username: service_account.username.clone(),
            web_url: self.web_url.clone(),
        }
    }

    fn service_account_pat_url(&self, service_account_id: u64) -> String {
        format!(
            "https://{}/api/v4/groups/{}/service_accounts/{service_account_id}/personal_access_tokens?per_page=100",
            CONFIG.connection.hostname, self.id
        )
    }

    fn service_accounts_url(&self) -> String {
        format!(
            "https://{}/api/v4/groups/{}/service_accounts?per_page=100",
            CONFIG.connection.hostname, self.id
        )
    }

    fn token_origin(&self) -> TokenOrigin {
        TokenOrigin::Group {
            group_name: self.full_path.clone(),
            web_url: self.web_url.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        config::CONFIG, gitlab::group::Group, gitlab::root_resource::GitlabRootResource as _,
    };

    #[test]
    fn group_min_access_level_parameter() {
        if CONFIG.owned_entities_only {
            let url = Group::first_url();
            assert!(url.contains("/api/v4/groups"));
            assert!(url.ends_with("&min_access_level=50"));
        } else {
            panic!("this test needs the env var OWNED_ENTITIES_ONLY=yes")
        }
    }
}
