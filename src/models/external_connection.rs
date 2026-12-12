use laravel::model::{BelongsTo, model};
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::Workspace;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ConnectorSystemType {
    FinanceErp,
    TaxPortal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ConnectorMode {
    Sandbox,
    HttpWebhook,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ConnectorStatus {
    Connected,
    Error,
}

#[model]
pub struct ExternalConnection {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub system_type: ConnectorSystemType,
    pub provider_name: String,
    #[default]
    pub mode: ConnectorMode,
    pub endpoint_url: Option<String>,
    pub api_token_hint: Option<String>,
    #[default]
    pub status: ConnectorStatus,
    pub last_synced_at: Option<Timestamp>,
    #[default]
    pub metadata_json: serde_json::Value,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub workspace: BelongsTo<Workspace>,
}
