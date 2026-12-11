use laravel::model::{BelongsTo, HasMany, model};
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{AgentRunStep, JournalProposal, Workspace};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AgentRunStatus {
    Queued,
    Running,
    AwaitingHuman,
    Completed,
    Failed,
}

#[model]
pub struct AgentRun {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub workflow_run_id: String,
    pub goal: String,
    #[default]
    pub status: AgentRunStatus,
    #[default]
    pub plan_steps: serde_json::Value,
    pub started_at: Option<Timestamp>,
    pub finished_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub workspace: BelongsTo<Workspace>,
    #[has_many]
    pub steps: HasMany<AgentRunStep>,
    #[has_many]
    pub journal_proposals: HasMany<JournalProposal>,
}
