use std::collections::{BTreeMap, HashSet};

use laravel::db::{self, col, values};
use laravel::http::header;
use laravel::inertia::{self, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::str::{self, Uuid};
use laravel::time::{Timestamp, ToSpan};
use laravel::url;
use laravel::workflow;
use serde::Deserialize;
use serde_json::json;

use crate::actions::demo::DEFAULT_DEMO_PERIOD_CODE;
use crate::config::services::Connectors;
use crate::domain::accounting::settlement::verify_bundle_sha256;
use crate::http::api::{ApiError, api_data, api_ok};
use crate::http::middleware::resolve_scoped_workspace;
use crate::models::{
    Account, AccountingPeriod, AgentRun, AgentRunStatus, ApprovalNotification, AuditAction, AuditLog, ConnectorMode,
    ConnectorStatus, ConnectorSystemType, ExternalConnection, FinancialObligation, JournalEntry, JournalLine,
    LiquidityStatus, NotificationStatus, ObligationExecutionStatus, PaymentBatch, PaymentBatchStatus, PeriodStatus,
};
use crate::services::connectors;
use crate::workflows::{SettleObligationsV1, SettlementDecision};

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StartSettlementBody {
    pub period_code: Option<String>,
    pub goal: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateConnectorBody {
    pub mode: ConnectorMode,
    pub endpoint_url: Option<String>,
    pub provider_name: Option<String>,
    pub api_token: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VerificationAction {
    VerifyAndExecute,
    Reject,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyNotificationBody {
    pub action: VerificationAction,
    pub reason: Option<String>,
    pub approver_label: Option<String>,
    pub decision_note: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OneClickVerifyBody {
    pub action: Option<VerificationAction>,
    pub reason: Option<String>,
    pub approver_label: Option<String>,
    pub decision_note: Option<String>,
}

#[laravel::query]
pub struct BatchDownloadQuery {
    #[default = "csv".to_owned()]
    pub format: String,
}

pub async fn overview(Params(workspace_id): Params<Uuid>, request: Request) -> Response {
    let workspace = match resolve_scoped_workspace(&request, workspace_id).await {
        Ok(ws) => ws,
        Err(resp) => return resp,
    };

    let connections = match connectors::ensure_workspace_connections(workspace.id).await {
        Ok(rows) => rows,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "CONNECTORS_LOAD_FAILED",
                "Gagal memuat status konektor sistem keuangan dan pajak.",
            )
            .into_response();
        }
    };

    let cash_balances = match connectors::query_workspace_cash_balances(workspace.id).await {
        Ok(rows) => rows,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "CASH_BALANCES_FAILED",
                "Gagal menghitung saldo kas & bank terkini.",
            )
            .into_response();
        }
    };

    let obligations = match FinancialObligation::query()
        .filter(FinancialObligation::workspace_id.eq(workspace.id))
        .order_by(FinancialObligation::due_date.asc())
        .get()
        .await
    {
        Ok(rows) => rows,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "OBLIGATIONS_LOAD_FAILED",
                "Gagal memuat daftar kewajiban keuangan & pajak.",
            )
            .into_response();
        }
    };

    let batches = match PaymentBatch::query()
        .filter(PaymentBatch::workspace_id.eq(workspace.id))
        .order_by(PaymentBatch::created_at.desc())
        .limit(20)
        .get()
        .await
    {
        Ok(rows) => rows,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "BATCHES_LOAD_FAILED",
                "Gagal memuat berkas batch pembayaran.",
            )
            .into_response();
        }
    };

    let notifications = match ApprovalNotification::query()
        .filter(ApprovalNotification::workspace_id.eq(workspace.id))
        .order_by(ApprovalNotification::created_at.desc())
        .limit(20)
        .get()
        .await
    {
        Ok(rows) => rows,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "NOTIFICATIONS_LOAD_FAILED",
                "Gagal memuat notifikasi persetujuan.",
            )
            .into_response();
        }
    };

    let minimum_reserve_idr = laravel::config().section::<Connectors>().minimum_cash_reserve_idr;

    let conn_items: Vec<_> = connections
        .into_iter()
        .map(|c| {
            json!({
                "id": c.id,
                "systemType": c.system_type,
                "providerName": c.provider_name,
                "mode": c.mode,
                "endpointUrl": c.endpoint_url,
                "apiTokenHint": c.api_token_hint,
                "status": c.status,
                "lastSyncedAt": c.last_synced_at.map(|ts| ts.to_string()),
                "metadataJson": c.metadata_json,
            })
        })
        .collect();

    let ob_items: Vec<_> = obligations
        .into_iter()
        .map(|o| {
            json!({
                "id": o.id,
                "sourceSystem": o.source_system,
                "externalRef": o.external_ref,
                "category": o.category,
                "counterpartyName": o.counterparty_name,
                "taxCode": o.tax_code,
                "billingCode": o.billing_code,
                "dueDate": o.due_date.to_string(),
                "amountIdr": o.amount_idr,
                "debitAccountCode": o.debit_account_code,
                "creditAccountCode": o.credit_account_code,
                "balanceMatchStatus": o.balance_match_status,
                "executionStatus": o.execution_status,
                "settlementRef": o.settlement_ref,
            })
        })
        .collect();

    let batch_items: Vec<_> = batches
        .into_iter()
        .map(|b| {
            json!({
                "id": b.id,
                "agentRunId": b.agent_run_id,
                "batchCode": b.batch_code,
                "preBalanceIdr": b.pre_balance_idr,
                "totalAmountIdr": b.total_amount_idr,
                "postBalanceIdr": b.post_balance_idr,
                "liquidityStatus": b.liquidity_status,
                "obligationCount": b.obligation_count,
                "bundleSha256": b.bundle_sha256,
                "status": b.status,
                "externalBankRef": b.external_bank_ref,
                "postedJournalEntryId": b.posted_journal_entry_id,
                "executedAt": b.executed_at.map(|ts| ts.to_string()),
                "createdAt": b.created_at.map(|ts| ts.to_string()),
                "downloadUrls": {
                    "csv": format!("/api/v1/workspaces/{}/payment-batches/{}/download?format=csv", workspace.id, b.id),
                    "xml": format!("/api/v1/workspaces/{}/payment-batches/{}/download?format=xml", workspace.id, b.id),
                    "taxJson": format!("/api/v1/workspaces/{}/payment-batches/{}/download?format=tax_json", workspace.id, b.id),
                },
            })
        })
        .collect();

    let notif_items: Vec<_> = notifications
        .into_iter()
        .map(|n| {
            json!({
                "id": n.id,
                "paymentBatchId": n.payment_batch_id,
                "channel": n.channel,
                "recipientLabel": n.recipient_label,
                "title": n.title,
                "summaryText": n.summary_text,
                "summaryMetrics": n.summary_metrics,
                "signedVerifyUrl": n.signed_verify_url,
                "status": n.status,
                "decidedAt": n.decided_at.map(|ts| ts.to_string()),
                "decisionChannel": n.decision_channel,
                "approverLabel": n.approver_label,
                "decisionNote": n.decision_note,
                "createdAt": n.created_at.map(|ts| ts.to_string()),
            })
        })
        .collect();

    api_ok(json!({
        "connections": conn_items,
        "cashBalances": cash_balances,
        "minimumReserveIdr": minimum_reserve_idr,
        "obligations": ob_items,
        "paymentBatches": batch_items,
        "notifications": notif_items,
    }))
}

pub async fn update_connector(
    Params((workspace_id, system_type)): Params<(Uuid, ConnectorSystemType)>,
    request: Request,
) -> Response {
    let workspace = match resolve_scoped_workspace(&request, workspace_id).await {
        Ok(ws) => ws,
        Err(resp) => return resp,
    };

    let body: UpdateConnectorBody = match request.content().and_then(|raw| serde_json::from_slice(raw).ok()) {
        Some(b) => b,
        None => {
            return ApiError::bad_request("INVALID_CONNECTOR_PAYLOAD", "Payload konfigurasi konektor tidak valid.")
                .into_response();
        }
    };

    if body.mode == ConnectorMode::HttpWebhook
        && body
            .endpoint_url
            .as_deref()
            .is_none_or(|url| !url.starts_with("http://") && !url.starts_with("https://"))
    {
        return ApiError::unprocessable(
            "INVALID_ENDPOINT_URL",
            "Endpoint URL HTTP wajib diawali http:// atau https:// saat mode HTTP_WEBHOOK dipilih.",
        )
        .into_response();
    }

    let _ = connectors::ensure_workspace_connections(workspace.id).await;
    let mut conn = match ExternalConnection::query()
        .filter(ExternalConnection::workspace_id.eq(workspace.id) & ExternalConnection::system_type.eq(system_type))
        .first()
        .await
    {
        Ok(Some(c)) => c,
        Ok(None) => {
            return ApiError::not_found("CONNECTOR_NOT_FOUND", "Konektor sistem tidak ditemukan.").into_response();
        }
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "CONNECTOR_LOAD_FAILED",
                "Gagal memuat konektor.",
            )
            .into_response();
        }
    };

    let next_provider =
        body.provider_name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| match (system_type, body.mode) {
                (ConnectorSystemType::FinanceErp, ConnectorMode::Sandbox) => {
                    "ArthaERP Keuangan Perusahaan (Sandbox)".to_owned()
                }
                (ConnectorSystemType::FinanceErp, ConnectorMode::HttpWebhook) => {
                    "ERP Keuangan Perusahaan (HTTP API)".to_owned()
                }
                (ConnectorSystemType::TaxPortal, ConnectorMode::Sandbox) => {
                    "DJP Coretax / e-Billing Resmi (Sandbox)".to_owned()
                }
                (ConnectorSystemType::TaxPortal, ConnectorMode::HttpWebhook) => {
                    "Portal Pajak Resmi DJP (HTTP API)".to_owned()
                }
            });

    let token_hint = body
        .api_token
        .as_deref()
        .and_then(|t| connectors::mask_token(Some(t)))
        .or_else(|| conn.api_token_hint.clone());

    match update!(conn {
        mode: body.mode,
        provider_name: next_provider,
        endpoint_url: body.endpoint_url,
        api_token_hint: token_hint,
        status: ConnectorStatus::Connected,
    })
    .await
    {
        Ok(()) => api_ok(json!({
            "id": conn.id,
            "systemType": conn.system_type,
            "providerName": conn.provider_name,
            "mode": conn.mode,
            "endpointUrl": conn.endpoint_url,
            "apiTokenHint": conn.api_token_hint,
            "status": conn.status,
        })),
        Err(err) => {
            laravel::report(err);
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "CONNECTOR_UPDATE_FAILED",
                "Gagal menyimpan konfigurasi konektor.",
            )
            .into_response()
        }
    }
}

pub async fn start_run(Params(workspace_id): Params<Uuid>, request: Request) -> Response {
    let workspace = match resolve_scoped_workspace(&request, workspace_id).await {
        Ok(ws) => ws,
        Err(resp) => return resp,
    };

    let body: StartSettlementBody = request
        .content()
        .and_then(|raw| serde_json::from_slice(raw).ok())
        .unwrap_or_default();

    let period_code = body
        .period_code
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_DEMO_PERIOD_CODE.to_owned());

    // Prevent starting duplicate pending approval batch if one is still waiting human 1-click verification.
    if let Ok(Some(pending_batch)) = PaymentBatch::query()
        .filter(
            PaymentBatch::workspace_id.eq(workspace.id) & PaymentBatch::status.eq(PaymentBatchStatus::PendingApproval),
        )
        .first()
        .await
    {
        return api_data(
            StatusCode::ACCEPTED,
            json!({
                "agentRunId": pending_batch.agent_run_id,
                "status": "AWAITING_HUMAN",
                "existingBatchId": pending_batch.id,
                "batchCode": pending_batch.batch_code,
                "planSteps": [
                    "pull_obligations_and_balances",
                    "match_obligations_to_cash",
                    "prepare_payment_files_and_notify",
                    "finalize_settlement_gate"
                ],
            }),
        );
    }

    let goal = body.goal.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| {
        format!("Tarik Kewajiban Keuangan & Pajak, Cocokkan Saldo & Siapkan Pembayaran ({period_code})")
    });

    let agent_run_id = str::uuid();
    let workflow_key = format!("wf-settle-{}", agent_run_id.simple());
    let plan_steps = json!([
        "pull_obligations_and_balances",
        "match_obligations_to_cash",
        "prepare_payment_files_and_notify",
        "finalize_settlement_gate"
    ]);

    let mut run_record = match create!(AgentRun {
        id: agent_run_id,
        workspace_id: workspace.id,
        workflow_run_id: workflow_key,
        goal,
        status: AgentRunStatus::Queued,
        plan_steps: plan_steps.clone(),
    })
    .await
    {
        Ok(r) => r,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "SETTLEMENT_RUN_CREATE_FAILED",
                "Gagal mencatat eksekusi agen penyelesaian.",
            )
            .into_response();
        }
    };

    let wf = SettleObligationsV1 {
        workspace_id: workspace.id,
        agent_run_id: run_record.id,
        period_code,
    };

    let started = match wf.start().await {
        Ok(id) => id,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "SETTLEMENT_WORKFLOW_START_FAILED",
                "Gagal memulai durable workflow keuangan & pajak.",
            )
            .into_response();
        }
    };

    let refreshed = AgentRun::find(run_record.id).await.ok().flatten();
    let _ = update!(run_record {
        workflow_run_id: started.to_string(),
    })
    .await;

    api_data(
        StatusCode::ACCEPTED,
        json!({
            "agentRunId": agent_run_id,
            "workflowRunId": started.to_string(),
            "status": refreshed.map(|r| r.status).unwrap_or(AgentRunStatus::Queued),
            "planSteps": plan_steps,
        }),
    )
}

pub async fn download_batch(
    Params((workspace_id, batch_id)): Params<(Uuid, Uuid)>,
    Query(query): Query<BatchDownloadQuery>,
    request: Request,
) -> Response {
    let workspace = match resolve_scoped_workspace(&request, workspace_id).await {
        Ok(ws) => ws,
        Err(resp) => return resp,
    };

    let batch = match PaymentBatch::query()
        .filter(PaymentBatch::workspace_id.eq(workspace.id) & PaymentBatch::id.eq(batch_id))
        .first()
        .await
    {
        Ok(Some(b)) => b,
        Ok(None) => {
            return ApiError::not_found("BATCH_NOT_FOUND", "Berkas batch pembayaran tidak ditemukan.").into_response();
        }
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "BATCH_LOAD_FAILED",
                "Gagal memuat berkas batch pembayaran.",
            )
            .into_response();
        }
    };

    batch_download_response(batch, &query.format)
}

pub async fn show_one_click_page(Params(notification_id): Params<Uuid>, request: Request) -> Response {
    let notification = match ApprovalNotification::find(notification_id).await {
        Ok(Some(n)) => n,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                inertia::render("ApprovalVerify", props! { linkState => "NOT_FOUND" }),
            )
                .into_response();
        }
        Err(err) => {
            laravel::report(err);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                inertia::render("ApprovalVerify", props! { linkState => "NOT_FOUND" }),
            )
                .into_response();
        }
    };

    let batch = match PaymentBatch::find(notification.payment_batch_id).await {
        Ok(Some(b)) => b,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                inertia::render("ApprovalVerify", props! { linkState => "NOT_FOUND" }),
            )
                .into_response();
        }
        Err(err) => {
            laravel::report(err);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                inertia::render("ApprovalVerify", props! { linkState => "NOT_FOUND" }),
            )
                .into_response();
        }
    };

    let obligations = match load_batch_obligations(notification.workspace_id, &batch).await {
        Ok(rows) => rows,
        Err(resp) => return resp,
    };

    let checksum_valid = verify_bundle_sha256(
        &batch.bundle_sha256,
        &batch.batch_code,
        &batch.csv_payload,
        &batch.iso20022_xml,
        &batch.tax_ebilling_json,
    );

    let tax_ntpn_refs: Vec<(String, String)> = obligations
        .iter()
        .filter(|ob| ob.source_system == ConnectorSystemType::TaxPortal)
        .filter_map(|ob| {
            ob.settlement_ref
                .as_ref()
                .map(|ntpn| (ob.external_ref.clone(), ntpn.clone()))
        })
        .collect();

    let ob_items: Vec<_> = obligations
        .into_iter()
        .map(|o| {
            json!({
                "id": o.id,
                "sourceSystem": o.source_system,
                "externalRef": o.external_ref,
                "category": o.category,
                "counterpartyName": o.counterparty_name,
                "taxCode": o.tax_code,
                "billingCode": o.billing_code,
                "dueDate": o.due_date.to_string(),
                "amountIdr": o.amount_idr,
                "debitAccountCode": o.debit_account_code,
                "creditAccountCode": o.credit_account_code,
                "balanceMatchStatus": o.balance_match_status,
                "executionStatus": o.execution_status,
                "settlementRef": o.settlement_ref,
            })
        })
        .collect();

    let csv_url = signed_download_path(notification_id, "csv");
    let xml_url = signed_download_path(notification_id, "xml");
    let tax_json_url = signed_download_path(notification_id, "tax_json");
    let verify_post_url = relative_approval_path(&request.full_url());

    inertia::render(
        "ApprovalVerify",
        props! {
            linkState => "VALID",
            checksumValid => checksum_valid,
            verifyPostUrl => verify_post_url,
            notification => json!({
                "id": notification.id,
                "paymentBatchId": notification.payment_batch_id,
                "channel": notification.channel,
                "recipientLabel": notification.recipient_label,
                "title": notification.title,
                "summaryText": notification.summary_text,
                "summaryMetrics": notification.summary_metrics,
                "status": notification.status,
                "decidedAt": notification.decided_at.map(|ts| ts.to_string()),
                "decisionChannel": notification.decision_channel,
                "approverLabel": notification.approver_label,
                "decisionNote": notification.decision_note,
                "createdAt": notification.created_at.map(|ts| ts.to_string()),
            }),
            batch => json!({
                "id": batch.id,
                "batchCode": batch.batch_code,
                "preBalanceIdr": batch.pre_balance_idr,
                "totalAmountIdr": batch.total_amount_idr,
                "postBalanceIdr": batch.post_balance_idr,
                "liquidityStatus": batch.liquidity_status,
                "obligationCount": batch.obligation_count,
                "bundleSha256": batch.bundle_sha256,
                "status": batch.status,
                "externalBankRef": batch.external_bank_ref,
                "postedJournalEntryId": batch.posted_journal_entry_id,
                "executedAt": batch.executed_at.map(|ts| ts.to_string()),
                "createdAt": batch.created_at.map(|ts| ts.to_string()),
            }),
            obligations => ob_items,
            taxNtpnRefs => tax_ntpn_refs,
            downloadUrls => json!({
                "csv": csv_url,
                "xml": xml_url,
                "taxJson": tax_json_url,
            }),
        },
    )
    .into_response()
}

pub async fn one_click_download(
    Params(notification_id): Params<Uuid>,
    Query(query): Query<BatchDownloadQuery>,
) -> Response {
    let notification = match ApprovalNotification::find(notification_id).await {
        Ok(Some(n)) => n,
        Ok(None) => {
            return ApiError::not_found("NOTIFICATION_NOT_FOUND", "Notifikasi persetujuan tidak ditemukan.")
                .into_response();
        }
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "NOTIFICATION_LOAD_FAILED",
                "Gagal memuat notifikasi.",
            )
            .into_response();
        }
    };

    let batch = match PaymentBatch::find(notification.payment_batch_id).await {
        Ok(Some(b)) => b,
        Ok(None) => {
            return ApiError::not_found("BATCH_NOT_FOUND", "Berkas batch pembayaran tidak ditemukan.").into_response();
        }
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "BATCH_LOAD_FAILED",
                "Gagal memuat berkas batch pembayaran.",
            )
            .into_response();
        }
    };

    batch_download_response(batch, &query.format)
}

fn batch_download_response(batch: PaymentBatch, format: &str) -> Response {
    match format.to_ascii_lowercase().as_str() {
        "xml" => {
            let disposition = format!("attachment; filename=\"{}-pain001.xml\"", batch.batch_code);
            (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "application/xml; charset=utf-8".to_owned()),
                    (header::CONTENT_DISPOSITION, disposition),
                    (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
                ],
                batch.iso20022_xml,
            )
                .into_response()
        }
        "tax_json" | "json" => {
            let disposition = format!("attachment; filename=\"{}-ebilling.json\"", batch.batch_code);
            let pretty = serde_json::to_string_pretty(&batch.tax_ebilling_json).unwrap_or_else(|_| "{}".to_owned());
            (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "application/json; charset=utf-8".to_owned()),
                    (header::CONTENT_DISPOSITION, disposition),
                    (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
                ],
                pretty,
            )
                .into_response()
        }
        _ => {
            let disposition = format!("attachment; filename=\"{}-transfers.csv\"", batch.batch_code);
            (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_owned()),
                    (header::CONTENT_DISPOSITION, disposition),
                    (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
                ],
                batch.csv_payload,
            )
                .into_response()
        }
    }
}

fn signed_download_path(notification_id: Uuid, format: &str) -> String {
    url::temporary_signed_route(
        one_click_download,
        24.hours(),
        [
            ("notification_id", notification_id.to_string()),
            ("format", format.to_owned()),
        ],
    )
    .map(|full| relative_approval_path(&full))
    .unwrap_or_default()
}

fn relative_approval_path(full_url: &str) -> String {
    full_url
        .find("/approvals/")
        .map(|idx| full_url[idx..].to_owned())
        .unwrap_or_else(|| full_url.to_owned())
}

pub async fn verify_notification(
    Params((workspace_id, notification_id)): Params<(Uuid, Uuid)>,
    request: Request,
) -> Response {
    let workspace = match resolve_scoped_workspace(&request, workspace_id).await {
        Ok(ws) => ws,
        Err(resp) => return resp,
    };

    let Some(idempotency_key) = request
        .header("idempotency-key")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
    else {
        return ApiError::bad_request(
            "MISSING_IDEMPOTENCY_KEY",
            "Header Idempotency-Key wajib disertakan untuk verifikasi 1-klik.",
        )
        .into_response();
    };

    let body: VerifyNotificationBody = match request.content().and_then(|raw| serde_json::from_slice(raw).ok()) {
        Some(b) => b,
        None => {
            return ApiError::bad_request(
                "INVALID_VERIFICATION_PAYLOAD",
                "Payload keputusan verifikasi tidak valid.",
            )
            .into_response();
        }
    };

    match execute_notification_decision(
        Some(workspace.id),
        notification_id,
        body.action,
        Some(&idempotency_key),
        &idempotency_key,
        "IN_APP_ONE_CLICK",
        body.reason.as_deref(),
        body.approver_label.as_deref(),
        body.decision_note.as_deref(),
    )
    .await
    {
        Ok(outcome) => api_ok(outcome.to_json()),
        Err(err_resp) => err_resp,
    }
}

/// Cryptographically signed 1-click verification POST endpoint (protected by `ValidateSignature`).
pub async fn one_click_verify(Params(notification_id): Params<Uuid>, request: Request) -> Response {
    let is_inertia = request.header("x-inertia").is_some();
    let wants_json = !is_inertia && request.header("accept").is_some_and(|h| h.contains("application/json"));
    let redirect_path = relative_approval_path(&request.full_url());

    let body: OneClickVerifyBody = request
        .content()
        .and_then(|raw| serde_json::from_slice(raw).ok())
        .unwrap_or_default();
    let action = body.action.unwrap_or(VerificationAction::VerifyAndExecute);
    let explicit_idempotency = request
        .header("idempotency-key")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let audit_idempotency_key = explicit_idempotency
        .clone()
        .unwrap_or_else(|| format!("signed-one-click-{notification_id}-{}", str::uuid().simple()));

    match execute_notification_decision(
        None,
        notification_id,
        action,
        explicit_idempotency.as_deref(),
        &audit_idempotency_key,
        "SIGNED_ONE_CLICK_LINK",
        body.reason.as_deref(),
        body.approver_label.as_deref(),
        body.decision_note.as_deref(),
    )
    .await
    {
        Ok(outcome) => {
            if wants_json {
                api_ok(outcome.to_json())
            } else {
                let message = match outcome.batch_status {
                    PaymentBatchStatus::Rejected => {
                        format!("Batch {} ditolak dan dicatat ke log audit.", outcome.batch_code)
                    }
                    _ => format!(
                        "Batch {} berhasil dieksekusi permanen ({}).",
                        outcome.batch_code,
                        outcome.external_bank_ref.as_deref().unwrap_or("OK")
                    ),
                };
                let _ = inertia::flash("toast", message);
                Redirect::to(redirect_path).status(303).into_response()
            }
        }
        Err(err_resp) => {
            if is_inertia {
                let _ = inertia::flash(
                    "error",
                    "Keputusan gagal diproses atau batch telah diputuskan sebelumnya.",
                );
                Redirect::to(redirect_path).status(303).into_response()
            } else {
                err_resp
            }
        }
    }
}

struct SettlementOutcome {
    batch_code: String,
    batch_status: PaymentBatchStatus,
    notification_status: NotificationStatus,
    external_bank_ref: Option<String>,
    posted_journal_entry_id: Option<Uuid>,
    tax_ntpn_refs: Vec<(String, String)>,
    audit_log_id: Uuid,
    approver_label: Option<String>,
    decision_note: Option<String>,
    replayed: bool,
}

impl SettlementOutcome {
    fn to_json(&self) -> serde_json::Value {
        json!({
            "batchCode": self.batch_code,
            "batchStatus": self.batch_status,
            "notificationStatus": self.notification_status,
            "externalBankRef": self.external_bank_ref,
            "postedJournalEntryId": self.posted_journal_entry_id,
            "taxNtpnRefs": self.tax_ntpn_refs,
            "auditLogId": self.audit_log_id,
            "approverLabel": self.approver_label,
            "decisionNote": self.decision_note,
            "replayed": self.replayed,
        })
    }
}

enum ClaimResult {
    Replayed(Box<SettlementOutcome>),
    Claimed {
        notification: Box<ApprovalNotification>,
        batch: Box<PaymentBatch>,
    },
}

fn normalize_optional_text(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned)
}

async fn load_batch_obligations(
    workspace_id: Uuid,
    batch: &PaymentBatch,
) -> Result<Vec<FinancialObligation>, Response> {
    let included_ids: HashSet<Uuid> = batch
        .tax_ebilling_json
        .get("obligationIds")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().and_then(|s| Uuid::parse_str(s).ok()))
        .collect();

    let obligations = FinancialObligation::query()
        .filter(FinancialObligation::workspace_id.eq(workspace_id))
        .order_by(FinancialObligation::due_date.asc())
        .get()
        .await
        .map_err(|err| {
            laravel::report(err);
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "OBLIGATIONS_LOAD_FAILED",
                "Gagal memuat kewajiban dalam batch.",
            )
            .into_response()
        })?
        .into_iter()
        .filter(|o| {
            if included_ids.is_empty() {
                o.execution_status == ObligationExecutionStatus::PendingApproval
            } else {
                included_ids.contains(&o.id)
            }
        })
        .collect();

    Ok(obligations)
}

async fn revert_executing_batch_to_pending(batch_id: Uuid) {
    let _ = db::table("payment_batches")
        .filter(col("id").eq(batch_id) & col("status").eq(PaymentBatchStatus::Executing))
        .update(values! { status: PaymentBatchStatus::PendingApproval })
        .await;
}

async fn claim_batch_for_execution(
    scoped_workspace_id: Option<Uuid>,
    notification_id: Uuid,
    replay_idempotency_key: Option<&str>,
    mark_executing: bool,
) -> Result<ClaimResult, Response> {
    let replay_key = replay_idempotency_key.map(str::to_owned);

    let tx_res = db::transaction(async move |_| -> laravel::Result<Result<ClaimResult, Response>> {
        let Some(notification) = ApprovalNotification::find(notification_id).await? else {
            return Ok(Err(ApiError::not_found(
                "NOTIFICATION_NOT_FOUND",
                "Notifikasi persetujuan tidak ditemukan.",
            )
            .into_response()));
        };

        if let Some(expected_ws) = scoped_workspace_id
            && notification.workspace_id != expected_ws
        {
            return Ok(Err(ApiError::forbidden(
                "WORKSPACE_MISMATCH",
                "Notifikasi bukan milik workspace aktif.",
            )
            .into_response()));
        }

        let workspace_id = notification.workspace_id;

        if let Some(idemp) = replay_key.as_deref()
            && let Some(existing_audit) = AuditLog::query()
                .filter(AuditLog::workspace_id.eq(workspace_id) & AuditLog::idempotency_key.eq(idemp))
                .first()
                .await?
        {
            let batch = PaymentBatch::find(notification.payment_batch_id).await?;
            return Ok(Ok(ClaimResult::Replayed(Box::new(SettlementOutcome {
                batch_code: batch.as_ref().map(|b| b.batch_code.clone()).unwrap_or_default(),
                batch_status: batch.as_ref().map(|b| b.status).unwrap_or(PaymentBatchStatus::Executed),
                notification_status: notification.status,
                external_bank_ref: batch.as_ref().and_then(|b| b.external_bank_ref.clone()),
                posted_journal_entry_id: batch.as_ref().and_then(|b| b.posted_journal_entry_id),
                tax_ntpn_refs: Vec::new(),
                audit_log_id: existing_audit.id,
                approver_label: notification.approver_label.clone(),
                decision_note: notification.decision_note.clone(),
                replayed: true,
            }))));
        }

        let locked_status: Option<PaymentBatchStatus> = db::table("payment_batches")
            .filter(col("id").eq(notification.payment_batch_id))
            .lock_for_update()
            .value("status")
            .await?;

        let Some(current_status) = locked_status else {
            return Ok(Err(ApiError::not_found(
                "BATCH_NOT_FOUND",
                "Batch pembayaran terkait tidak ditemukan.",
            )
            .into_response()));
        };

        if current_status == PaymentBatchStatus::Executing {
            return Ok(Err(ApiError::conflict(
                "EXECUTION_IN_PROGRESS",
                "Batch pembayaran sedang dieksekusi oleh permintaan lain.",
            )
            .into_response()));
        }

        if notification.status != NotificationStatus::UnreadPending
            || current_status != PaymentBatchStatus::PendingApproval
        {
            return Ok(Err(ApiError::conflict(
                "ALREADY_DECIDED",
                "Notifikasi verifikasi ini sudah diputuskan sebelumnya dan tidak dapat dieksekusi ulang.",
            )
            .into_response()));
        }

        if mark_executing {
            db::table("payment_batches")
                .filter(col("id").eq(notification.payment_batch_id))
                .update(values! { status: PaymentBatchStatus::Executing })
                .await?;
        }

        let Some(batch) = PaymentBatch::find(notification.payment_batch_id).await? else {
            return Ok(Err(ApiError::not_found(
                "BATCH_NOT_FOUND",
                "Batch pembayaran terkait tidak ditemukan.",
            )
            .into_response()));
        };

        Ok(Ok(ClaimResult::Claimed {
            notification: Box::new(notification),
            batch: Box::new(batch),
        }))
    })
    .await;

    match tx_res {
        Ok(inner) => inner,
        Err(err) => {
            laravel::report(err);
            Err(ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "SETTLEMENT_LOCK_FAILED",
                "Gagal mengunci batch pembayaran untuk verifikasi.",
            )
            .into_response())
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn execute_notification_decision(
    scoped_workspace_id: Option<Uuid>,
    notification_id: Uuid,
    action: VerificationAction,
    replay_idempotency_key: Option<&str>,
    audit_idempotency_key: &str,
    decision_channel: &str,
    reason: Option<&str>,
    approver_label: Option<&str>,
    decision_note: Option<&str>,
) -> Result<SettlementOutcome, Response> {
    let clean_approver = normalize_optional_text(approver_label);
    let clean_note = normalize_optional_text(decision_note);
    let is_execute = matches!(action, VerificationAction::VerifyAndExecute);

    let (mut notification, mut batch) =
        match claim_batch_for_execution(scoped_workspace_id, notification_id, replay_idempotency_key, is_execute)
            .await?
        {
            ClaimResult::Replayed(outcome) => return Ok(*outcome),
            ClaimResult::Claimed { notification, batch } => (*notification, *batch),
        };

    let workspace_id = notification.workspace_id;
    let batch_id = batch.id;

    if !verify_bundle_sha256(
        &batch.bundle_sha256,
        &batch.batch_code,
        &batch.csv_payload,
        &batch.iso20022_xml,
        &batch.tax_ebilling_json,
    ) {
        if is_execute {
            revert_executing_batch_to_pending(batch_id).await;
        }
        return Err(ApiError::conflict(
            "BUNDLE_CHECKSUM_MISMATCH",
            "Checksum SHA-256 berkas pembayaran berubah sejak tahap persiapan. Eksekusi dibatalkan demi keamanan audit.",
        )
        .into_response());
    }

    let obligations = match load_batch_obligations(workspace_id, &batch).await {
        Ok(rows) => rows,
        Err(resp) => {
            if is_execute {
                revert_executing_batch_to_pending(batch_id).await;
            }
            return Err(resp);
        }
    };

    if matches!(action, VerificationAction::Reject) {
        let now: Timestamp = laravel::now().into();
        let reason_text = reason
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Ditolak oleh akuntan pada gerbang persetujuan 1-klik.");
        let wait_token = batch.wait_token.clone();
        let batch_code = batch.batch_code.clone();
        let idemp = audit_idempotency_key.to_owned();
        let channel = decision_channel.to_owned();
        let approver = clean_approver.clone();
        let note = clean_note.clone();

        let audit = db::transaction(async move |_| {
            let before = json!({
                "batchStatus": batch.status,
                "notificationStatus": notification.status,
                "bundleSha256": batch.bundle_sha256,
            });
            update!(batch {
                status: PaymentBatchStatus::Rejected,
            })
            .await?;

            update!(notification {
                status: NotificationStatus::Rejected,
                decided_at: now,
                decision_channel: channel,
                approver_label: approver.clone(),
                decision_note: note.clone(),
            })
            .await?;

            for mut ob in obligations {
                update!(ob {
                    execution_status: ObligationExecutionStatus::Rejected,
                })
                .await?;
            }

            let audit = create!(AuditLog {
                workspace_id,
                action: AuditAction::RejectSettlement,
                entity_type: "payment_batch",
                entity_id: batch.id,
                before_state: before,
                after_state: json!({
                    "batchStatus": "REJECTED",
                    "reason": reason_text,
                    "approverLabel": approver,
                    "decisionNote": note,
                }),
                idempotency_key: idemp,
            })
            .await?;

            Ok::<AuditLog, laravel::Error>(audit)
        })
        .await
        .map_err(|err| {
            laravel::report(err);
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "SETTLEMENT_REJECT_FAILED",
                "Gagal mencatat penolakan batch.",
            )
            .into_response()
        })?;

        let _ = workflow::resume(wait_token, SettlementDecision::Reject).await;

        return Ok(SettlementOutcome {
            batch_code,
            batch_status: PaymentBatchStatus::Rejected,
            notification_status: NotificationStatus::Rejected,
            external_bank_ref: None,
            posted_journal_entry_id: None,
            tax_ntpn_refs: Vec::new(),
            audit_log_id: audit.id,
            approver_label: clean_approver,
            decision_note: clean_note,
            replayed: false,
        });
    }

    // Permanent Execution checks: must not violate cash shortfall & period must not be closed.
    if batch.liquidity_status == LiquidityStatus::Shortfall {
        revert_executing_batch_to_pending(batch_id).await;
        return Err(ApiError::unprocessable(
            "INSUFFICIENT_CASH_FOR_BATCH",
            "Saldo kas/bank tidak mencukupi untuk mengeksekusi batch pembayaran ini.",
        )
        .into_response());
    }

    let period = match AccountingPeriod::find(batch.period_id).await.ok().flatten() {
        Some(p) => p,
        None => {
            revert_executing_batch_to_pending(batch_id).await;
            return Err(ApiError::not_found("PERIOD_NOT_FOUND", "Periode akuntansi tidak ditemukan.").into_response());
        }
    };

    if period.status == PeriodStatus::Closed {
        revert_executing_batch_to_pending(batch_id).await;
        return Err(ApiError::conflict(
            "PERIOD_CLOSED",
            "Periode akuntansi sudah ditutup sehingga eksekusi jurnal baru tidak diizinkan.",
        )
        .into_response());
    }

    let accounts = match Account::query()
        .filter(Account::workspace_id.eq(workspace_id))
        .get()
        .await
    {
        Ok(rows) => rows,
        Err(err) => {
            revert_executing_batch_to_pending(batch_id).await;
            laravel::report(err);
            return Err(ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ACCOUNTS_LOAD_FAILED",
                "Gagal memuat Bagan Akun.",
            )
            .into_response());
        }
    };

    let mut debit_by_code: BTreeMap<String, i64> = BTreeMap::new();
    let mut credit_by_code: BTreeMap<String, i64> = BTreeMap::new();
    let mut total_idr: i64 = 0;

    for ob in &obligations {
        total_idr = total_idr.saturating_add(ob.amount_idr);
        *debit_by_code.entry(ob.debit_account_code.clone()).or_insert(0) += ob.amount_idr;
        *credit_by_code.entry(ob.credit_account_code.clone()).or_insert(0) += ob.amount_idr;
    }

    if total_idr <= 0 {
        revert_executing_batch_to_pending(batch_id).await;
        return Err(ApiError::unprocessable(
            "EMPTY_SETTLEMENT_BATCH",
            "Tidak ada nominal kewajiban yang dapat diposting pada batch ini.",
        )
        .into_response());
    }

    let account_id_by_code: BTreeMap<String, Uuid> = accounts.into_iter().map(|a| (a.code, a.id)).collect();
    for code in debit_by_code.keys().chain(credit_by_code.keys()) {
        if !account_id_by_code.contains_key(code) {
            revert_executing_batch_to_pending(batch_id).await;
            return Err(ApiError::unprocessable(
                "MISSING_COA_ACCOUNT",
                format!("Kode akun `{code}` tidak tersedia di Bagan Akun workspace."),
            )
            .into_response());
        }
    }

    let receipt = match connectors::execute_connector_settlements(
        workspace_id,
        &batch.batch_code,
        &batch.bundle_sha256,
        &obligations,
    )
    .await
    {
        Ok(r) => r,
        Err(err) => {
            revert_executing_batch_to_pending(batch_id).await;
            laravel::report(err);
            return Err(ApiError::new(
                StatusCode::BAD_GATEWAY,
                "CONNECTOR_EXECUTION_FAILED",
                "Gagal mengirim konfirmasi pembayaran ke sistem keuangan/portal pajak.",
            )
            .into_response());
        }
    };

    let now: Timestamp = laravel::now().into();
    let entry_date = laravel::now().date();
    let memo = format!(
        "Eksekusi Pembayaran & Pajak {} ({})",
        batch.batch_code, receipt.external_bank_ref
    );
    let wait_token = batch.wait_token.clone();
    let batch_code = batch.batch_code.clone();
    let external_bank_ref = receipt.external_bank_ref.clone();
    let ntpn_refs = receipt.tax_ntpn_refs.clone();
    let idemp = audit_idempotency_key.to_owned();
    let channel = decision_channel.to_owned();
    let approver = clean_approver.clone();
    let note = clean_note.clone();

    let commit_result = db::transaction(async move |_| {
        let before = json!({
            "batchStatus": "PENDING_APPROVAL",
            "notificationStatus": notification.status,
            "bundleSha256": batch.bundle_sha256,
        });

        let entry = create!(JournalEntry {
            workspace_id,
            period_id: period.id,
            entry_date,
            memo,
            total_debit_idr: total_idr,
            total_credit_idr: total_idr,
        })
        .await?;

        for (code, amount) in &debit_by_code {
            if *amount > 0 {
                let acc_id = *account_id_by_code
                    .get(code)
                    .ok_or_else(|| laravel::Error::msg(format!("Missing COA account {code}")))?;
                create!(JournalLine {
                    journal_entry_id: entry.id,
                    account_id: acc_id,
                    debit_idr: *amount,
                    credit_idr: 0,
                })
                .await?;
            }
        }

        for (code, amount) in &credit_by_code {
            if *amount > 0 {
                let acc_id = *account_id_by_code
                    .get(code)
                    .ok_or_else(|| laravel::Error::msg(format!("Missing COA account {code}")))?;
                create!(JournalLine {
                    journal_entry_id: entry.id,
                    account_id: acc_id,
                    debit_idr: 0,
                    credit_idr: *amount,
                })
                .await?;
            }
        }

        for mut ob in obligations {
            let ref_str = ntpn_refs
                .iter()
                .find(|(ext, _)| *ext == ob.external_ref)
                .map(|(_, ntpn)| ntpn.clone())
                .unwrap_or_else(|| external_bank_ref.clone());

            update!(ob {
                execution_status: ObligationExecutionStatus::Settled,
                settlement_ref: Some(ref_str),
            })
            .await?;
        }

        update!(batch {
            status: PaymentBatchStatus::Executed,
            external_bank_ref: external_bank_ref.clone(),
            posted_journal_entry_id: entry.id,
            executed_at: now,
        })
        .await?;

        update!(notification {
            status: NotificationStatus::VerifiedExecuted,
            decided_at: now,
            decision_channel: channel.clone(),
            approver_label: approver.clone(),
            decision_note: note.clone(),
        })
        .await?;

        let audit = create!(AuditLog {
            workspace_id,
            action: AuditAction::ExecuteSettlement,
            entity_type: "payment_batch",
            entity_id: batch.id,
            before_state: before,
            after_state: json!({
                "batchStatus": "EXECUTED",
                "externalBankRef": external_bank_ref,
                "taxNtpnRefs": ntpn_refs,
                "journalEntryId": entry.id,
                "totalIdr": total_idr,
                "decisionChannel": channel,
                "approverLabel": approver,
                "decisionNote": note,
            }),
            idempotency_key: idemp,
        })
        .await?;

        Ok::<(JournalEntry, AuditLog), laravel::Error>((entry, audit))
    })
    .await;

    let (entry, audit) = match commit_result {
        Ok(res) => res,
        Err(err) => {
            revert_executing_batch_to_pending(batch_id).await;
            laravel::report(err);
            return Err(ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "SETTLEMENT_COMMIT_FAILED",
                "Gagal mengeksekusi pembayaran & jurnal secara permanen.",
            )
            .into_response());
        }
    };

    let _ = workflow::resume(wait_token, SettlementDecision::VerifyAndExecute).await;

    Ok(SettlementOutcome {
        batch_code,
        batch_status: PaymentBatchStatus::Executed,
        notification_status: NotificationStatus::VerifiedExecuted,
        external_bank_ref: Some(receipt.external_bank_ref),
        posted_journal_entry_id: Some(entry.id),
        tax_ntpn_refs: receipt.tax_ntpn_refs,
        audit_log_id: audit.id,
        approver_label: clean_approver,
        decision_note: clean_note,
        replayed: false,
    })
}
