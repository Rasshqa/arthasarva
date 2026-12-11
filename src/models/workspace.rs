use laravel::model::{HasMany, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::{
    Account, AccountingPeriod, AgentRun, AuditLog, BankTransaction, JournalEntry, JournalProposal, SourceDocument,
    WorkspaceMembership,
};

#[model]
pub struct Workspace {
    pub id: Uuid,
    pub name: String,
    #[default]
    pub is_demo: bool,
    pub demo_token: Option<String>,
    pub expires_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[has_many]
    pub memberships: HasMany<WorkspaceMembership>,
    #[has_many]
    pub accounting_periods: HasMany<AccountingPeriod>,
    #[has_many]
    pub accounts: HasMany<Account>,
    #[has_many]
    pub source_documents: HasMany<SourceDocument>,
    #[has_many]
    pub bank_transactions: HasMany<BankTransaction>,
    #[has_many]
    pub agent_runs: HasMany<AgentRun>,
    #[has_many]
    pub journal_proposals: HasMany<JournalProposal>,
    #[has_many]
    pub journal_entries: HasMany<JournalEntry>,
    #[has_many]
    pub audit_logs: HasMany<AuditLog>,
}
