use laravel::model::{BelongsTo, HasMany, model};
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};

use crate::models::{JournalProposal, SourceDocument, Workspace};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TransactionDirection {
    Inflow,
    Outflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MatchStatus {
    Unmatched,
    Matched,
    Anomaly,
}

#[model]
pub struct BankTransaction {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub source_document_id: Uuid,
    pub tx_date: Date,
    pub description: String,
    pub amount_idr: i64,
    pub direction: TransactionDirection,
    pub fingerprint_hash: String,
    #[default]
    pub match_status: MatchStatus,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub workspace: BelongsTo<Workspace>,
    #[belongs_to]
    pub source_document: BelongsTo<SourceDocument>,
    #[has_many]
    pub journal_proposals: HasMany<JournalProposal>,
}
