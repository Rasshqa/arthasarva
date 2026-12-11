use std::collections::HashMap;

use laravel::prelude::*;
use laravel::str::Uuid;
use serde_json::json;

use crate::actions::demo::DEFAULT_DEMO_PERIOD_CODE;
use crate::domain::accounting::{self, PeriodCloseMeta, PostedLine};
use crate::http::api::{ApiError, api_ok};
use crate::http::handlers::proposals::to_account_def;
use crate::http::middleware::resolve_scoped_workspace;
use crate::models::{Account, AccountingPeriod, JournalEntry, JournalLine};

#[laravel::query]
pub struct SakEmkmQuery {
    pub period_code: Option<String>,
}

pub async fn sak_emkm(
    Params(workspace_id): Params<Uuid>,
    Query(query): Query<SakEmkmQuery>,
    request: Request,
) -> Response {
    let workspace = match resolve_scoped_workspace(&request, workspace_id).await {
        Ok(ws) => ws,
        Err(resp) => return resp,
    };

    let period_code = query
        .period_code
        .filter(|c| !c.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_DEMO_PERIOD_CODE.to_owned());

    let period = match AccountingPeriod::query()
        .filter(AccountingPeriod::workspace_id.eq(workspace.id) & AccountingPeriod::period_code.eq(&period_code))
        .first()
        .await
    {
        Ok(Some(p)) => p,
        Ok(None) => {
            return ApiError::not_found(
                "PERIOD_NOT_FOUND",
                format!("Periode akuntansi `{period_code}` tidak ditemukan."),
            )
            .into_response();
        }
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "REPORT_LOAD_FAILED",
                "Gagal memuat periode laporan SAK EMKM.",
            )
            .into_response();
        }
    };

    let accounts = Account::query()
        .filter(Account::workspace_id.eq(workspace.id))
        .order_by(Account::code.asc())
        .get()
        .await
        .unwrap_or_default();

    let code_by_id: HashMap<Uuid, (String, String)> = accounts
        .iter()
        .map(|a| (a.id, (a.code.clone(), a.name.clone())))
        .collect();
    let coa_defs: Vec<_> = accounts.iter().map(to_account_def).collect();

    let entries = JournalEntry::query()
        .filter(JournalEntry::workspace_id.eq(workspace.id) & JournalEntry::period_id.eq(period.id))
        .with(JournalEntry::lines)
        .order_by(JournalEntry::entry_date.desc())
        .get()
        .await
        .unwrap_or_default();

    let posted_lines: Vec<PostedLine> = entries
        .iter()
        .flat_map(|e| e.lines.iter())
        .filter_map(|line: &JournalLine| {
            code_by_id.get(&line.account_id).map(|(code, _)| PostedLine {
                account_code: code.clone(),
                debit_idr: line.debit_idr,
                credit_idr: line.credit_idr,
            })
        })
        .collect();

    let period_status_str = serde_json::to_value(period.status)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| "OPEN".to_owned());

    let report = accounting::aggregate_sak_emkm(
        &posted_lines,
        &coa_defs,
        &PeriodCloseMeta {
            workspace_name: workspace.name.clone(),
            period_code: period.period_code.clone(),
            period_status: period_status_str,
            closed_at: period.closed_at.map(|ts| ts.to_string()),
            approved_entries_count: entries.len(),
        },
    );

    let journal_entries_json: Vec<serde_json::Value> = entries
        .iter()
        .map(|entry| {
            let lines: Vec<serde_json::Value> = entry
                .lines
                .iter()
                .map(|line| {
                    let (code, name) = code_by_id
                        .get(&line.account_id)
                        .cloned()
                        .unwrap_or_else(|| ("?".to_owned(), "Akun".to_owned()));
                    json!({
                        "accountCode": code,
                        "accountName": name,
                        "debitIdr": line.debit_idr,
                        "creditIdr": line.credit_idr,
                    })
                })
                .collect();
            json!({
                "id": entry.id,
                "proposalId": entry.proposal_id,
                "entryDate": entry.entry_date.to_string(),
                "memo": entry.memo,
                "totalDebitIdr": entry.total_debit_idr,
                "totalCreditIdr": entry.total_credit_idr,
                "postedAt": entry.posted_at.to_string(),
                "lines": lines,
            })
        })
        .collect();

    let accounts_json: Vec<serde_json::Value> = accounts
        .iter()
        .map(|a| {
            json!({
                "id": a.id,
                "code": a.code,
                "name": a.name,
                "category": a.category,
                "normalBalance": a.normal_balance,
            })
        })
        .collect();

    api_ok(json!({
        "periodId": period.id,
        "periodCode": period.period_code,
        "periodStatus": period.status,
        "incomeStatement": report.income_statement,
        "balanceSheet": report.balance_sheet,
        "calkSummary": report.calk_summary,
        "isBalanced": report.is_balanced,
        "journalEntries": journal_entries_json,
        "accounts": accounts_json,
    }))
}
