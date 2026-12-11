use laravel::model::{BelongsTo, model};
use laravel::str::Uuid;

use crate::models::{Account, JournalEntry};

#[model]
pub struct JournalLine {
    pub id: Uuid,
    pub journal_entry_id: Uuid,
    pub account_id: Uuid,
    #[default]
    pub debit_idr: i64,
    #[default]
    pub credit_idr: i64,

    #[belongs_to]
    pub journal_entry: BelongsTo<JournalEntry>,
    #[belongs_to]
    pub account: BelongsTo<Account>,
}
