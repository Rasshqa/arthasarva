use std::collections::HashMap;

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::Deserialize;
use serde_json::json;

use crate::domain::accounting::{self, PeriodCloseMeta, PostedLine};
use crate::http::api::{ApiError, api_ok};
use crate::http::handlers::proposals::to_account_def;
use crate::http::middleware::resolve_scoped_workspace;
use crate::models::{
    Account, AccountingPeriod, AuditAction, AuditLog, JournalEntry, JournalLine, JournalProposal, PeriodStatus,
    ProposalStatus, RiskLevel,
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClosePeriodBody {
    pub confirm_zero_pending: bool,
}

pub async fn index(Params(workspace_id): Params<Uuid>, request: Request) -> Response {
    let workspace = match resolve_scoped_workspace(&request, workspace_id).await {
        Ok(ws) => ws,
        Err(resp) => return resp,
    };

    let periods = match AccountingPeriod::query()
        .filter(AccountingPeriod::workspace_id.eq(workspace.id))
        .order_by(AccountingPeriod::period_code.desc())
        .get()
        .await
    {
        Ok(rows) => rows,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "PERIODS_LOAD_FAILED",
                "Gagal memuat periode akuntansi.",
            )
            .into_response();
        }
    };

    let pending_proposals = JournalProposal::query()
        .filter(
            JournalProposal::workspace_id.eq(workspace.id) & JournalProposal::status.eq(ProposalStatus::PendingReview),
        )
        .get()
        .await
        .unwrap_or_default();
    let pending_count = pending_proposals.len();
    let high_risk_count = pending_proposals
        .iter()
        .filter(|p| p.risk_level == RiskLevel::High)
        .count();

    let mut payload = Vec::with_capacity(periods.len());
    for period in periods {
        let entries_count = JournalEntry::query()
            .filter(JournalEntry::workspace_id.eq(workspace.id) & JournalEntry::period_id.eq(period.id))
            .count()
            .await
            .unwrap_or(0);

        payload.push(json!({
            "id": period.id,
            "periodCode": period.period_code,
            "status": period.status,
            "closedAt": period.closed_at.map(|ts| ts.to_string()),
            "pendingProposalsCount": pending_count,
            "highRiskPendingCount": high_risk_count,
            "postedEntriesCount": entries_count,
        }));
    }

    api_ok(payload)
}

pub async fn close(Params((workspace_id, period_id)): Params<(Uuid, Uuid)>, request: Request) -> Response {
    let workspace = match resolve_scoped_workspace(&request, workspace_id).await {
        Ok(ws) => ws,
        Err(resp) => return resp,
    };

    let Some(idempotency_key) = request
        .header("idempotency-key")
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(str::to_owned)
    else {
        return ApiError::bad_request(
            "MISSING_IDEMPOTENCY_KEY",
            "Header Idempotency-Key wajib disertakan untuk tutup buku periode.",
        )
        .into_response();
    };

    if let Ok(Some(existing_audit)) = AuditLog::query()
        .filter(AuditLog::workspace_id.eq(workspace.id) & AuditLog::idempotency_key.eq(&idempotency_key))
        .first()
        .await
    {
        return api_ok(json!({
            "periodStatus": "CLOSED",
            "auditLogId": existing_audit.id,
            "replayed": true,
        }));
    }

    let body: ClosePeriodBody = match request.content().and_then(|raw| serde_json::from_slice(raw).ok()) {
        Some(b) => b,
        None => {
            return ApiError::unprocessable(
                "INVALID_CLOSE_PAYLOAD",
                "Konfirmasi eksplisit confirmZeroPending: true wajib dikirim untuk menutup buku.",
            )
            .into_response();
        }
    };

    if !body.confirm_zero_pending {
        return ApiError::unprocessable(
            "CONFIRMATION_REQUIRED",
            "Centang konfirmasi persetujuan manusia sebelum mengunci periode akuntansi.",
        )
        .into_response();
    }

    let period = match AccountingPeriod::query()
        .filter(AccountingPeriod::workspace_id.eq(workspace.id) & AccountingPeriod::id.eq(period_id))
        .first()
        .await
    {
        Ok(Some(p)) => p,
        Ok(None) => {
            return ApiError::not_found("PERIOD_NOT_FOUND", "Periode akuntansi tidak ditemukan.").into_response();
        }
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "PERIOD_LOAD_FAILED",
                "Gagal memuat periode akuntansi.",
            )
            .into_response();
        }
    };

    if period.status == PeriodStatus::Closed {
        return ApiError::conflict(
            "PERIOD_ALREADY_CLOSED",
            "Periode akuntansi ini sudah ditutup sebelumnya.",
        )
        .into_response();
    }

    let pending_count = JournalProposal::query()
        .filter(
            JournalProposal::workspace_id.eq(workspace.id) & JournalProposal::status.eq(ProposalStatus::PendingReview),
        )
        .count()
        .await
        .unwrap_or(0);

    if pending_count > 0 {
        return ApiError::unprocessable(
            "PENDING_PROPOSALS_EXIST",
            format!(
                "Tutup buku diblokir: masih ada {pending_count} proposal jurnal yang menunggu persetujuan manusia."
            ),
        )
        .with_details(json!({ "pendingProposalsCount": pending_count }))
        .into_response();
    }

    // Verify trial balance is balanced before locking
    let accounts = Account::query()
        .filter(Account::workspace_id.eq(workspace.id))
        .get()
        .await
        .unwrap_or_default();
    let code_by_id: HashMap<Uuid, String> = accounts.iter().map(|a| (a.id, a.code.clone())).collect();
    let coa_defs: Vec<_> = accounts.iter().map(to_account_def).collect();

    let entries = JournalEntry::query()
        .filter(JournalEntry::workspace_id.eq(workspace.id) & JournalEntry::period_id.eq(period.id))
        .with(JournalEntry::lines)
        .get()
        .await
        .unwrap_or_default();

    let posted_lines: Vec<PostedLine> = entries
        .iter()
        .flat_map(|e| e.lines.iter())
        .filter_map(|line: &JournalLine| {
            code_by_id.get(&line.account_id).map(|code| PostedLine {
                account_code: code.clone(),
                debit_idr: line.debit_idr,
                credit_idr: line.credit_idr,
            })
        })
        .collect();

    let snapshot = accounting::aggregate_sak_emkm(
        &posted_lines,
        &coa_defs,
        &PeriodCloseMeta {
            workspace_name: workspace.name.clone(),
            period_code: period.period_code.clone(),
            period_status: "CLOSED".to_owned(),
            closed_at: Some(laravel::now().to_string()),
            approved_entries_count: entries.len(),
        },
    );

    if !snapshot.is_balanced {
        return ApiError::unprocessable(
            "TRIAL_BALANCE_UNBALANCED",
            "Tutup buku diblokir: Neraca Saldo tidak seimbang (Aset != Liabilitas + Ekuitas).",
        )
        .into_response();
    }

    let now: Timestamp = laravel::now().into();
    let result = db::transaction(async |_| {
        let mut p = AccountingPeriod::find_or_fail(period.id).await?;
        let before = json!({ "status": p.status });

        update!(p {
            status: PeriodStatus::Closed,
            closed_at: now,
        })
        .await?;

        let audit = create!(AuditLog {
            workspace_id: workspace.id,
            action: AuditAction::ClosePeriod,
            entity_type: "accounting_period",
            entity_id: period.id,
            before_state: before,
            after_state: json!({
                "status": "CLOSED",
                "closedAt": now.to_string(),
                "totalAssetsIdr": snapshot.balance_sheet.total_assets_idr,
                "netIncomeIdr": snapshot.income_statement.net_income_idr,
            }),
            idempotency_key: idempotency_key.clone(),
        })
        .await?;

        Ok::<AuditLog, laravel::Error>(audit)
    })
    .await;

    match result {
        Ok(audit) => api_ok(json!({
            "periodId": period.id,
            "periodCode": period.period_code,
            "periodStatus": "CLOSED",
            "closedAt": now.to_string(),
            "auditLogId": audit.id,
            "replayed": false,
        })),
        Err(err) => {
            laravel::report(err);
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "PERIOD_CLOSE_FAILED",
                "Gagal mengunci periode akuntansi.",
            )
            .into_response()
        }
    }
}
