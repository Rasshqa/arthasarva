use laravel::model::{BelongsTo, HasMany, model};
use laravel::str::Uuid;
use laravel::time::{Timestamp, civil::Date};

use crate::models::{AccountingPeriod, JournalLine, JournalProposal, User, Workspace};

#[model]
pub struct JournalEntry {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub period_id: Uuid,
    pub proposal_id: Option<Uuid>,
    pub reverses_entry_id: Option<Uuid>,
    pub entry_date: Date,
    pub memo: String,
    pub total_debit_idr: i64,
    pub total_credit_idr: i64,
    pub approved_by: Option<u64>,
    #[default]
    pub posted_at: Timestamp,
    #[default]
    pub created_at: Timestamp,

    #[belongs_to]
    pub workspace: BelongsTo<Workspace>,
    #[belongs_to(foreign_key = "period_id")]
    pub period: BelongsTo<AccountingPeriod>,
    #[belongs_to(foreign_key = "proposal_id")]
    pub proposal: BelongsTo<Option<JournalProposal>>,
    #[belongs_to(foreign_key = "reverses_entry_id")]
    pub reversed_entry: BelongsTo<Option<JournalEntry>>,
    #[belongs_to(foreign_key = "approved_by")]
    pub approver: BelongsTo<Option<User>>,
    #[has_many]
    pub lines: HasMany<JournalLine>,
}
