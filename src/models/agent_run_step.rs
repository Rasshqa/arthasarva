use laravel::model::{BelongsTo, model};
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::AgentRun;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AgentStepStatus {
    Running,
    Ok,
    Error,
}

#[model]
pub struct AgentRunStep {
    pub id: Uuid,
    pub agent_run_id: Uuid,
    pub step_index: i32,
    pub tool_name: String,
    #[default]
    pub input_summary: serde_json::Value,
    #[default]
    pub output_summary: serde_json::Value,
    #[default]
    pub latency_ms: i32,
    #[default]
    pub status: AgentStepStatus,
    #[default]
    pub created_at: Timestamp,

    #[belongs_to]
    pub agent_run: BelongsTo<AgentRun>,
}
