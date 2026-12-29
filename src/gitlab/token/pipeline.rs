//! Defines an [`PipelineTriggerToken`]

use crate::gitlab::token::{SpecificToken, deserialize_optional_date};
use serde::Deserialize;

/// Defines a [gitlab pipeline trigger token](https://docs.gitlab.com/api/pipeline_triggers/#list-project-trigger-tokens)
#[derive(Debug, Deserialize)]
pub struct PipelineTriggerToken {
    /// Description
    pub description: String,
    /// Expiration date
    #[serde(default, deserialize_with = "deserialize_optional_date")]
    pub expires_at: Option<time::Date>,
    /// Id
    pub id: u64,
    /// Owner
    pub owner: Owner,
}

/// Describes the owner of a pipeline trigger token
#[derive(Debug, Deserialize)]
pub struct Owner {
    /// Id
    pub id: u64,
    /// Username
    pub username: String,
}

impl SpecificToken for PipelineTriggerToken {
    fn into_token(self, origin: super::TokenOrigin) -> super::Token {
        super::Token::PipelineTriggerToken {
            token: self,
            origin,
        }
    }

    fn is_non_expiring(&self) -> bool {
        self.expires_at.is_none()
    }

    fn type_name() -> &'static str {
        "pipeline trigger"
    }
}

#[cfg(test)]
mod tests {
    use crate::gitlab::token::pipeline::PipelineTriggerToken;

    #[test]
    fn deserialize_pipeline_trigger_token_without_expires_at() {
        let raw_json = r#"{"id":6,"token":"glptt-test","description":"a random description","created_at":"2026-10-15T13:40:02.528Z","updated_at":"2026-11-26T13:45:33.460Z","last_used":"2026-12-18T20:00:46.117Z","owner":{"id":9,"username":"user01","name":"USER01","state":"active","locked":false,"avatar_url":"https://example.com/uploads/-/system/user/avatar/9/avatar.png","web_url":"https://example.com/test"}}"#;
        serde_json::from_str::<PipelineTriggerToken>(&raw_json).unwrap();
    }

    #[test]
    fn deserialize_pipeline_trigger_token_with_expires_at() {
        let raw_json = r#"{"id":6,"token":"glptt-test","description":"a random description","expires_at":"2088-10-15","created_at":"2026-10-15T13:40:02.528Z","updated_at":"2026-11-26T13:45:33.460Z","last_used":"2026-12-18T20:00:46.117Z","owner":{"id":9,"username":"user01","name":"USER01","state":"active","locked":false,"avatar_url":"https://example.com/uploads/-/system/user/avatar/9/avatar.png","web_url":"https://example.com/test"}}"#;
        serde_json::from_str::<PipelineTriggerToken>(&raw_json).unwrap();
    }

    #[test]
    fn deserialize_pipeline_trigger_token_with_expires_at_long() {
        let raw_json = r#"{"id":6,"token":"glptt-test","description":"a random description","expires_at":"2088-10-15T13:40:02.528Z","created_at":"2026-10-15T13:40:02.528Z","updated_at":"2026-11-26T13:45:33.460Z","last_used":"2026-12-18T20:00:46.117Z","owner":{"id":9,"username":"user01","name":"USER01","state":"active","locked":false,"avatar_url":"https://example.com/uploads/-/system/user/avatar/9/avatar.png","web_url":"https://example.com/test"}}"#;
        serde_json::from_str::<PipelineTriggerToken>(&raw_json).unwrap();
    }
}
