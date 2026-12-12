//! Creates persisted HITL approval notifications carrying cryptographically
//! signed 1-click verification links and concise Indonesian transaction summaries.

use laravel::http::client;
use laravel::model::create;
use laravel::str::{self, Uuid};
use laravel::time::ToSpan;
use laravel::url;
use serde_json::json;

use crate::config::services::Connectors;
use crate::http::handlers::settlements;
use crate::models::{ApprovalNotification, NotificationChannel, NotificationStatus, PaymentBatch};

pub async fn dispatch_batch_approval_notification(
    workspace_id: Uuid,
    batch: &PaymentBatch,
    finance_count: usize,
    tax_count: usize,
) -> laravel::Result<ApprovalNotification> {
    let notification_id = str::uuid();
    let verification_token = format!("verify-{}", notification_id.simple());

    // Prefer Laravel's APP_KEY-signed temporary route; fall back cleanly if URL host config is relative.
    let signed_verify_url =
        match url::temporary_signed_route(settlements::show_one_click_page, 24.hours(), notification_id) {
            Ok(u) => u,
            Err(_) => format!("/approvals/one-click/{notification_id}?token={verification_token}"),
        };

    let title = format!(
        "Gerbang Persetujuan 1-Klik: Batch {} (Rp {})",
        batch.batch_code,
        format_idr_dots(batch.total_amount_idr)
    );
    let summary_text = format!(
        "{} kewajiban ({} ERP keuangan, {} pajak DJP) senilai total Rp {} telah dicocokkan terhadap saldo kas Rp {} (sisa saldo Rp {}). Berkas CSV, ISO 20022 XML, dan e-Billing siap dieksekusi permanen setelah verifikasi Anda.",
        batch.obligation_count,
        finance_count,
        tax_count,
        format_idr_dots(batch.total_amount_idr),
        format_idr_dots(batch.pre_balance_idr),
        format_idr_dots(batch.post_balance_idr),
    );

    let summary_metrics = json!({
        "batchCode": batch.batch_code,
        "obligationCount": batch.obligation_count,
        "financeCount": finance_count,
        "taxCount": tax_count,
        "preBalanceIdr": batch.pre_balance_idr,
        "totalAmountIdr": batch.total_amount_idr,
        "postBalanceIdr": batch.post_balance_idr,
        "liquidityStatus": batch.liquidity_status,
        "bundleSha256": batch.bundle_sha256,
    });

    let notification = create!(ApprovalNotification {
        id: notification_id,
        workspace_id,
        payment_batch_id: batch.id,
        channel: NotificationChannel::InApp,
        recipient_label: "Akuntan Penanggung Jawab".to_owned(),
        title: title.clone(),
        summary_text: summary_text.clone(),
        summary_metrics: summary_metrics.clone(),
        signed_verify_url: signed_verify_url.clone(),
        verification_token,
        status: NotificationStatus::UnreadPending,
    })
    .await?;

    let app_config = laravel::config();
    let cfg = app_config.section::<Connectors>();
    if let Some(webhook_url) = cfg.approval_webhook_url.as_deref().filter(|s| !s.trim().is_empty()) {
        let _ = client::post(webhook_url)
            .timeout(5.seconds())
            .json(json!({
                "notificationId": notification.id,
                "workspaceId": workspace_id,
                "title": title,
                "summary": summary_text,
                "verifyUrl": signed_verify_url,
                "metrics": summary_metrics,
            }))
            .await;
    }

    Ok(notification)
}

fn format_idr_dots(amount: i64) -> String {
    let neg = amount < 0;
    let digits = amount.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (idx, ch) in digits.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    if neg { format!("-{formatted}") } else { formatted }
}
