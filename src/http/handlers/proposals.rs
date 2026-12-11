use std::collections::HashMap;

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::workflow;
use serde::Deserialize;
use serde_json::json;

use crate::actions::demo::DEFAULT_DEMO_PERIOD_CODE;
use crate::domain::accounting::{self, AccountDef, DomainAccountCategory, DomainNormalBalance, ProposedLine};
use crate::http::api::{ApiError, PaginationMeta, api_ok, api_paginated};
use crate::http::middleware::resolve_scoped_workspace;
use crate::models::{
    Account, AccountCategory, AccountingPeriod, AuditAction, AuditLog, BankTransaction, JournalEntry, JournalLine,
    JournalProposal, NormalBalance, PeriodStatus, ProposalStatus, RiskLevel, SourceDocument,
};
use crate::workflows::{RunCompletionSignal, run_completion_token};

#[laravel::query]
pub struct ProposalListQuery {
    pub status: Option<ProposalStatus>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
    #[default = 20]
    #[validate(min_value(1))]
    pub page_size: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DecisionAction {
    Approve,
    EditAndApprove,
    Reject,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposalDecisionBody {
    pub action: DecisionAction,
    pub edited_lines: Option<Vec<ProposedLine>>,
    pub memo: Option<String>,
    pub entry_date: Option<String>,
    pub reason: Option<String>,
}

pub async fn index(
    Params(workspace_id): Params<Uuid>,
    Query(filters): Query<ProposalListQuery>,
    request: Request,
) -> Response {
    let workspace = match resolve_scoped_workspace(&request, workspace_id).await {
        Ok(ws) => ws,
        Err(resp) => return resp,
    };

    let mut proposals = match JournalProposal::query()
        .filter(JournalProposal::workspace_id.eq(workspace.id))
        .order_by(JournalProposal::created_at.asc())
        .get()
        .await
    {
        Ok(rows) => rows,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "PROPOSALS_LOAD_FAILED",
                "Gagal memuat antrean persetujuan jurnal.",
            )
            .into_response();
        }
    };

    if let Some(status_filter) = filters.status {
        proposals.retain(|p| p.status == status_filter);
    }

    // Sort strictly by risk tier: HIGH -> MEDIUM -> LOW
    proposals.sort_by_key(|p| match p.risk_level {
        RiskLevel::High => 0,
        RiskLevel::Medium => 1,
        RiskLevel::Low => 2,
    });

    let total_items = proposals.len() as u64;
    let page_size = filters.page_size.clamp(1, 100);
    let total_pages = total_items.div_ceil(u64::from(page_size)).max(1);
    let start = ((filters.page.saturating_sub(1)) as usize) * (page_size as usize);
    let slice: Vec<JournalProposal> = proposals.into_iter().skip(start).take(page_size as usize).collect();

    let docs = SourceDocument::query()
        .filter(SourceDocument::workspace_id.eq(workspace.id))
        .get()
        .await
        .unwrap_or_default();
    let doc_map: HashMap<Uuid, SourceDocument> = docs.into_iter().map(|d| (d.id, d)).collect();

    let bank_txs = BankTransaction::query()
        .filter(BankTransaction::workspace_id.eq(workspace.id))
        .get()
        .await
        .unwrap_or_default();
    let bank_map: HashMap<Uuid, BankTransaction> = bank_txs.into_iter().map(|tx| (tx.id, tx)).collect();

    let items: Vec<serde_json::Value> = slice
        .into_iter()
        .map(|p| {
            let file_url = p
                .source_document_id
                .map(|doc_id| format!("/api/v1/workspaces/{}/documents/{}/file", workspace.id, doc_id));
            let source_doc = p.source_document_id.and_then(|id| doc_map.get(&id)).map(|doc| {
                json!({
                    "id": doc.id,
                    "docType": doc.doc_type,
                    "extractedPayload": doc.extracted_payload,
                    "fileUrl": file_url,
                })
            });
            let bank_tx = p.bank_transaction_id.and_then(|id| bank_map.get(&id)).map(|tx| {
                json!({
                    "id": tx.id,
                    "txDate": tx.tx_date.to_string(),
                    "description": tx.description,
                    "amountIdr": tx.amount_idr,
                    "direction": tx.direction,
                    "matchStatus": tx.match_status,
                })
            });

            json!({
                "id": p.id,
                "agentRunId": p.agent_run_id,
                "sourceDocumentId": p.source_document_id,
                "bankTransactionId": p.bank_transaction_id,
                "waitToken": p.wait_token,
                "proposalType": p.proposal_type,
                "riskLevel": p.risk_level,
                "confidenceScore": p.confidence_score.to_string().parse::<f64>().unwrap_or(0.0),
                "proposedLines": p.proposed_lines,
                "anomalyFlags": p.anomaly_flags,
                "explanationText": p.explanation_text,
                "status": p.status,
                "reviewedAt": p.reviewed_at.map(|ts| ts.to_string()),
                "createdAt": p.created_at.map(|ts| ts.to_string()),
                "fileUrl": file_url,
                "sourceDocument": source_doc,
                "bankTransaction": bank_tx,
            })
        })
        .collect();

    api_paginated(
        items,
        PaginationMeta {
            page: filters.page,
            page_size,
            total_items,
            total_pages,
        },
    )
}

pub async fn decide(Params((workspace_id, proposal_id)): Params<(Uuid, Uuid)>, request: Request) -> Response {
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
            "Header Idempotency-Key wajib disertakan untuk keputusan persetujuan.",
        )
        .into_response();
    };

    // Replay response if this idempotency key was already processed for this workspace
    if let Ok(Some(existing_audit)) = AuditLog::query()
        .filter(AuditLog::workspace_id.eq(workspace.id) & AuditLog::idempotency_key.eq(&idempotency_key))
        .first()
        .await
    {
        if existing_audit.entity_id != proposal_id {
            return ApiError::unprocessable(
                "IDEMPOTENCY_KEY_REUSED",
                "Idempotency-Key sudah digunakan untuk proposal lain.",
            )
            .into_response();
        }
        let status_val = existing_audit
            .after_state
            .as_ref()
            .and_then(|s| s.get("status"))
            .cloned()
            .unwrap_or_else(|| json!("APPROVED"));
        let entry_id_val = existing_audit
            .after_state
            .as_ref()
            .and_then(|s| s.get("journalEntryId"))
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        return api_ok(json!({
            "proposalStatus": status_val,
            "journalEntryId": entry_id_val,
            "auditLogId": existing_audit.id,
            "replayed": true,
        }));
    }

    let body: ProposalDecisionBody = match request.content().and_then(|raw| serde_json::from_slice(raw).ok()) {
        Some(b) => b,
        None => {
            return ApiError::unprocessable(
                "INVALID_DECISION_PAYLOAD",
                "Payload keputusan tidak valid. Gunakan action APPROVE, EDIT_AND_APPROVE, atau REJECT.",
            )
            .into_response();
        }
    };

    let proposal = match JournalProposal::query()
        .filter(JournalProposal::workspace_id.eq(workspace.id) & JournalProposal::id.eq(proposal_id))
        .first()
        .await
    {
        Ok(Some(p)) => p,
        Ok(None) => {
            return ApiError::not_found(
                "PROPOSAL_NOT_FOUND",
                "Proposal jurnal tidak ditemukan pada workspace ini.",
            )
            .into_response();
        }
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "PROPOSAL_LOAD_FAILED",
                "Gagal memuat proposal jurnal.",
            )
            .into_response();
        }
    };

    if proposal.status != ProposalStatus::PendingReview {
        return ApiError::conflict(
            "PROPOSAL_ALREADY_DECIDED",
            "Proposal ini sudah diputuskan sebelumnya dan tidak dapat diubah lagi.",
        )
        .into_response();
    }

    let now: Timestamp = laravel::now().into();
    let agent_run_id = proposal.agent_run_id;

    match body.action {
        DecisionAction::Reject => {
            let reason = body
                .reason
                .filter(|r| !r.trim().is_empty())
                .unwrap_or_else(|| "Ditolak oleh peninjau manusia pada antrean HITL.".to_owned());

            let result = db::transaction(async |_| {
                let mut prop = JournalProposal::find_or_fail(proposal.id).await?;
                let before = json!({ "status": prop.status });
                update!(prop {
                    status: ProposalStatus::Rejected,
                    reviewed_at: now,
                })
                .await?;

                let audit = create!(AuditLog {
                    workspace_id: workspace.id,
                    action: AuditAction::RejectProposal,
                    entity_type: "journal_proposal",
                    entity_id: proposal.id,
                    before_state: before,
                    after_state: json!({
                        "status": "REJECTED",
                        "reason": reason,
                        "journalEntryId": null,
                    }),
                    idempotency_key: idempotency_key.clone(),
                })
                .await?;

                Ok::<AuditLog, laravel::Error>(audit)
            })
            .await;

            match result {
                Ok(audit) => {
                    maybe_resume_agent_run(workspace.id, agent_run_id).await;
                    api_ok(json!({
                        "proposalStatus": "REJECTED",
                        "journalEntryId": null,
                        "auditLogId": audit.id,
                        "replayed": false,
                    }))
                }
                Err(err) => {
                    laravel::report(err);
                    ApiError::new(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "PROPOSAL_REJECT_FAILED",
                        "Gagal menyimpan penolakan proposal.",
                    )
                    .into_response()
                }
            }
        }
        DecisionAction::Approve | DecisionAction::EditAndApprove => {
            let period = match AccountingPeriod::query()
                .filter(
                    AccountingPeriod::workspace_id.eq(workspace.id)
                        & AccountingPeriod::period_code.eq(DEFAULT_DEMO_PERIOD_CODE),
                )
                .first()
                .await
            {
                Ok(Some(p)) => p,
                _ => {
                    return ApiError::unprocessable("PERIOD_NOT_FOUND", "Periode akuntansi aktif tidak ditemukan.")
                        .into_response();
                }
            };

            if period.status == PeriodStatus::Closed {
                return ApiError::conflict(
                    "PERIOD_CLOSED",
                    "Periode akuntansi sudah ditutup (CLOSED) dan tidak menerima entri baru.",
                )
                .into_response();
            }

            let accounts = Account::query()
                .filter(Account::workspace_id.eq(workspace.id))
                .get()
                .await
                .unwrap_or_default();
            let account_id_by_code: HashMap<String, Uuid> = accounts.iter().map(|a| (a.code.clone(), a.id)).collect();
            let coa_defs: Vec<AccountDef> = accounts.iter().map(to_account_def).collect();

            let raw_lines = match body.edited_lines {
                Some(lines) => lines,
                None => extract_lines_from_proposal(&proposal.proposed_lines),
            };

            let validated = match accounting::validate_journal(&raw_lines, &coa_defs) {
                Ok(v) => v,
                Err(err) => {
                    return ApiError::unprocessable("INVALID_JOURNAL_ENTRY", err.to_string()).into_response();
                }
            };

            let memo = body
                .memo
                .filter(|m| !m.trim().is_empty())
                .or_else(|| {
                    proposal
                        .proposed_lines
                        .get("memo")
                        .and_then(|v| v.as_str())
                        .map(str::to_owned)
                })
                .unwrap_or_else(|| "Jurnal hasil persetujuan HITL ArthaSarva".to_owned());

            let date_str = body
                .entry_date
                .filter(|d| !d.trim().is_empty())
                .or_else(|| {
                    proposal
                        .proposed_lines
                        .get("entryDate")
                        .and_then(|v| v.as_str())
                        .map(str::to_owned)
                })
                .unwrap_or_else(|| "2026-12-11".to_owned());
            let entry_date = parse_date_or_default(&date_str);

            let (next_status, audit_action) = match body.action {
                DecisionAction::EditAndApprove => (ProposalStatus::EditedApproved, AuditAction::EditProposal),
                _ => (ProposalStatus::Approved, AuditAction::ApproveProposal),
            };

            let result = db::transaction(async |_| {
                let mut prop = JournalProposal::find_or_fail(proposal.id).await?;
                let before = json!({
                    "status": prop.status,
                    "proposedLines": prop.proposed_lines,
                });

                let entry = create!(JournalEntry {
                    workspace_id: workspace.id,
                    period_id: period.id,
                    proposal_id: proposal.id,
                    entry_date,
                    memo: memo.clone(),
                    total_debit_idr: validated.total_debit_idr,
                    total_credit_idr: validated.total_credit_idr,
                })
                .await?;

                for line in &validated.lines {
                    let account_id = *account_id_by_code
                        .get(&line.account_code)
                        .expect("validated account exists");
                    create!(JournalLine {
                        journal_entry_id: entry.id,
                        account_id,
                        debit_idr: line.debit_idr,
                        credit_idr: line.credit_idr,
                    })
                    .await?;
                }

                update!(prop {
                    status: next_status,
                    reviewed_at: now,
                })
                .await?;

                let audit = create!(AuditLog {
                    workspace_id: workspace.id,
                    action: audit_action,
                    entity_type: "journal_proposal",
                    entity_id: proposal.id,
                    before_state: before,
                    after_state: json!({
                        "status": next_status,
                        "journalEntryId": entry.id,
                        "totalDebitIdr": validated.total_debit_idr,
                        "totalCreditIdr": validated.total_credit_idr,
                        "lines": validated.lines,
                    }),
                    idempotency_key: idempotency_key.clone(),
                })
                .await?;

                Ok::<(JournalEntry, AuditLog), laravel::Error>((entry, audit))
            })
            .await;

            match result {
                Ok((entry, audit)) => {
                    maybe_resume_agent_run(workspace.id, agent_run_id).await;
                    api_ok(json!({
                        "proposalStatus": next_status,
                        "journalEntryId": entry.id,
                        "totalDebitIdr": entry.total_debit_idr,
                        "totalCreditIdr": entry.total_credit_idr,
                        "auditLogId": audit.id,
                        "replayed": false,
                    }))
                }
                Err(err) => {
                    laravel::report(err);
                    ApiError::new(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "JOURNAL_COMMIT_FAILED",
                        "Gagal mencatat jurnal ke buku besar.",
                    )
                    .into_response()
                }
            }
        }
    }
}

pub async fn audit_logs(Params(workspace_id): Params<Uuid>, request: Request) -> Response {
    let workspace = match resolve_scoped_workspace(&request, workspace_id).await {
        Ok(ws) => ws,
        Err(resp) => return resp,
    };

    let logs = match AuditLog::query()
        .filter(AuditLog::workspace_id.eq(workspace.id))
        .order_by(AuditLog::created_at.desc())
        .limit(100)
        .get()
        .await
    {
        Ok(rows) => rows,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "AUDIT_LOGS_LOAD_FAILED",
                "Gagal memuat catatan audit.",
            )
            .into_response();
        }
    };

    let items: Vec<serde_json::Value> = logs
        .into_iter()
        .map(|log| {
            json!({
                "id": log.id,
                "action": log.action,
                "entityType": log.entity_type,
                "entityId": log.entity_id,
                "beforeState": log.before_state,
                "afterState": log.after_state,
                "idempotencyKey": log.idempotency_key,
                "createdAt": log.created_at.to_string(),
            })
        })
        .collect();

    api_ok(items)
}

async fn maybe_resume_agent_run(workspace_id: Uuid, agent_run_id: Option<Uuid>) {
    let Some(run_id) = agent_run_id else {
        return;
    };

    let pending = JournalProposal::query()
        .filter(
            JournalProposal::workspace_id.eq(workspace_id)
                & JournalProposal::agent_run_id.eq(run_id)
                & JournalProposal::status.eq(ProposalStatus::PendingReview),
        )
        .count()
        .await
        .unwrap_or(1);

    if pending == 0 {
        let total_decided = JournalProposal::query()
            .filter(JournalProposal::workspace_id.eq(workspace_id) & JournalProposal::agent_run_id.eq(run_id))
            .count()
            .await
            .unwrap_or(0) as usize;

        let token = run_completion_token(run_id);
        let _ = workflow::resume(
            token,
            RunCompletionSignal {
                decided_count: total_decided,
            },
        )
        .await;
    }
}

fn extract_lines_from_proposal(value: &serde_json::Value) -> Vec<ProposedLine> {
    let arr = value
        .get("lines")
        .and_then(|v| v.as_array())
        .or_else(|| value.as_array());

    let Some(items) = arr else {
        return Vec::new();
    };

    items
        .iter()
        .filter_map(|item| serde_json::from_value::<ProposedLine>(item.clone()).ok())
        .collect()
}

pub fn to_account_def(acc: &Account) -> AccountDef {
    AccountDef {
        code: acc.code.clone(),
        name: acc.name.clone(),
        category: match acc.category {
            AccountCategory::Asset => DomainAccountCategory::Asset,
            AccountCategory::Liability => DomainAccountCategory::Liability,
            AccountCategory::Equity => DomainAccountCategory::Equity,
            AccountCategory::Revenue => DomainAccountCategory::Revenue,
            AccountCategory::Expense => DomainAccountCategory::Expense,
        },
        normal_balance: match acc.normal_balance {
            NormalBalance::Debit => DomainNormalBalance::Debit,
            NormalBalance::Credit => DomainNormalBalance::Credit,
        },
    }
}

fn parse_date_or_default(iso: &str) -> Date {
    let parts: Vec<&str> = iso.split('-').collect();
    if parts.len() == 3
        && let (Ok(y), Ok(m), Ok(d)) = (parts[0].parse::<i16>(), parts[1].parse::<i8>(), parts[2].parse::<i8>())
        && let Ok(date) = Date::new(y, m, d)
    {
        return date;
    }
    Date::new(2026, 12, 11).expect("valid date")
}
