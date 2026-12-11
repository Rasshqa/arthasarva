use laravel::model::{BelongsTo, HasOne, model};
use laravel::numeric::Decimal;
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{AgentRun, BankTransaction, JournalEntry, SourceDocument, User, Workspace};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProposalType {
    NewEntry,
    Correction,
    DuplicateFlag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskLevel {
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProposalStatus {
    PendingReview,
    Approved,
    EditedApproved,
    Rejected,
}

#[model]
pub struct JournalProposal {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub agent_run_id: Option<Uuid>,
    pub source_document_id: Option<Uuid>,
    pub bank_transaction_id: Option<Uuid>,
    pub wait_token: String,
    pub proposal_type: ProposalType,
    pub risk_level: RiskLevel,
    pub confidence_score: Decimal,
    pub proposed_lines: serde_json::Value,
    #[default]
    pub anomaly_flags: serde_json::Value,
    pub explanation_text: String,
    #[default]
    pub status: ProposalStatus,
    pub reviewed_by: Option<u64>,
    pub reviewed_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub workspace: BelongsTo<Workspace>,
    #[belongs_to]
    pub agent_run: BelongsTo<Option<AgentRun>>,
    #[belongs_to]
    pub source_document: BelongsTo<Option<SourceDocument>>,
    #[belongs_to]
    pub bank_transaction: BelongsTo<Option<BankTransaction>>,
    #[belongs_to(foreign_key = "reviewed_by")]
    pub reviewer: BelongsTo<Option<User>>,
    #[has_one(foreign_key = "proposal_id")]
    pub journal_entry: HasOne<Option<JournalEntry>>,
}
