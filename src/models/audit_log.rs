use laravel::model::{BelongsTo, model};
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{User, Workspace};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AuditAction {
    ApproveProposal,
    EditProposal,
    RejectProposal,
    ClosePeriod,
    ExecuteSettlement,
    RejectSettlement,
}

#[model]
pub struct AuditLog {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub actor_id: Option<u64>,
    pub action: AuditAction,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub before_state: Option<serde_json::Value>,
    pub after_state: Option<serde_json::Value>,
    pub idempotency_key: String,
    #[default]
    pub created_at: Timestamp,

    #[belongs_to]
    pub workspace: BelongsTo<Workspace>,
    #[belongs_to(foreign_key = "actor_id")]
    pub actor: BelongsTo<Option<User>>,
}
