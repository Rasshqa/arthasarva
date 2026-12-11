use laravel::model::{BelongsTo, HasMany, model};
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{BankTransaction, JournalProposal, Workspace};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DocumentType {
    ReceiptImage,
    WaTransfer,
    BankCsv,
    BankXlsx,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DocumentStatus {
    Uploaded,
    Parsed,
    Failed,
}

#[model]
pub struct SourceDocument {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub doc_type: DocumentType,
    pub storage_key: String,
    pub sha256_hash: String,
    pub extracted_payload: Option<serde_json::Value>,
    #[default]
    pub status: DocumentStatus,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub workspace: BelongsTo<Workspace>,
    #[has_many]
    pub bank_transactions: HasMany<BankTransaction>,
    #[has_many]
    pub journal_proposals: HasMany<JournalProposal>,
}
