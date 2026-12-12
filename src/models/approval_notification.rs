use laravel::model::{BelongsTo, model};
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{PaymentBatch, User, Workspace};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum NotificationChannel {
    InApp,
    Email,
    Webhook,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum NotificationStatus {
    UnreadPending,
    VerifiedExecuted,
    Rejected,
    Expired,
}

#[model]
pub struct ApprovalNotification {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub payment_batch_id: Uuid,
    #[default]
    pub channel: NotificationChannel,
    pub recipient_label: String,
    pub title: String,
    pub summary_text: String,
    #[default]
    pub summary_metrics: serde_json::Value,
    pub signed_verify_url: String,
    pub verification_token: String,
    #[default]
    pub status: NotificationStatus,
    pub decided_by: Option<u64>,
    pub decided_at: Option<Timestamp>,
    pub decision_channel: Option<String>,
    pub approver_label: Option<String>,
    pub decision_note: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub workspace: BelongsTo<Workspace>,
    #[belongs_to(foreign_key = "payment_batch_id")]
    pub payment_batch: BelongsTo<PaymentBatch>,
    #[belongs_to(foreign_key = "decided_by")]
    pub decider: BelongsTo<Option<User>>,
}
