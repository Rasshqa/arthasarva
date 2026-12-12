use laravel::model::{BelongsTo, HasMany, model};
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{AccountingPeriod, AgentRun, ApprovalNotification, JournalEntry, Workspace};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LiquidityStatus {
    Sufficient,
    TightBuffer,
    Shortfall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PaymentBatchStatus {
    Prepared,
    PendingApproval,
    Executing,
    Executed,
    Rejected,
}

#[model]
pub struct PaymentBatch {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub period_id: Uuid,
    pub agent_run_id: Option<Uuid>,
    pub batch_code: String,
    pub wait_token: String,
    pub pre_balance_idr: i64,
    pub total_amount_idr: i64,
    pub post_balance_idr: i64,
    pub liquidity_status: LiquidityStatus,
    pub obligation_count: i32,
    pub csv_payload: String,
    pub iso20022_xml: String,
    #[default]
    pub tax_ebilling_json: serde_json::Value,
    pub bundle_sha256: String,
    #[default]
    pub status: PaymentBatchStatus,
    pub external_bank_ref: Option<String>,
    pub posted_journal_entry_id: Option<Uuid>,
    pub executed_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub workspace: BelongsTo<Workspace>,
    #[belongs_to(foreign_key = "period_id")]
    pub period: BelongsTo<AccountingPeriod>,
    #[belongs_to(foreign_key = "agent_run_id")]
    pub agent_run: BelongsTo<Option<AgentRun>>,
    #[belongs_to(foreign_key = "posted_journal_entry_id")]
    pub posted_journal_entry: BelongsTo<Option<JournalEntry>>,
    #[has_many(foreign_key = "payment_batch_id")]
    pub notifications: HasMany<ApprovalNotification>,
}
