use laravel::model::{BelongsTo, model};
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::models::{AccountingPeriod, ConnectorSystemType, ExternalConnection, Workspace};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ObligationCategory {
    VendorAp,
    Payroll,
    TaxPph21,
    TaxPph23,
    TaxPphFinal,
    TaxPpn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BalanceMatchStatus {
    Unchecked,
    MatchedSufficient,
    TightBuffer,
    Shortfall,
    DuplicateFlag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ObligationExecutionStatus {
    Pulled,
    Batched,
    PendingApproval,
    Settled,
    Rejected,
}

#[model]
pub struct FinancialObligation {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub period_id: Uuid,
    pub connection_id: Option<Uuid>,
    pub source_system: ConnectorSystemType,
    pub external_ref: String,
    pub category: ObligationCategory,
    pub counterparty_name: String,
    pub tax_code: Option<String>,
    pub billing_code: Option<String>,
    pub due_date: Date,
    pub amount_idr: i64,
    pub debit_account_code: String,
    pub credit_account_code: String,
    #[default]
    pub balance_match_status: BalanceMatchStatus,
    #[default]
    pub execution_status: ObligationExecutionStatus,
    pub settlement_ref: Option<String>,
    #[default]
    pub metadata_json: serde_json::Value,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub workspace: BelongsTo<Workspace>,
    #[belongs_to(foreign_key = "period_id")]
    pub period: BelongsTo<AccountingPeriod>,
    #[belongs_to(foreign_key = "connection_id")]
    pub connection: BelongsTo<Option<ExternalConnection>>,
}
