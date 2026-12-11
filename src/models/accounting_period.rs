use laravel::model::{BelongsTo, HasMany, model};
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{JournalEntry, User, Workspace};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PeriodStatus {
    Open,
    PendingClose,
    Closed,
}

#[model]
pub struct AccountingPeriod {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub period_code: String,
    #[default]
    pub status: PeriodStatus,
    pub closed_by: Option<u64>,
    pub closed_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub workspace: BelongsTo<Workspace>,
    #[belongs_to(foreign_key = "closed_by")]
    pub closer: BelongsTo<Option<User>>,
    #[has_many(foreign_key = "period_id")]
    pub journal_entries: HasMany<JournalEntry>,
}
