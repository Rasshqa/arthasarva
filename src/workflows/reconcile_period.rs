use std::collections::HashMap;
use std::time::Instant;

use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::queue::Queueable;
use laravel::storage;
use laravel::str::{self, Uuid};
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::workflow::{Run, workflow};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::domain::accounting::{
    self, BankRow, DomainProposalType, DomainRiskLevel, FlowDirection, ReceiptCandidate, ReconciliationReport,
    StatementFormat,
};
use crate::models::{
    Account, AgentRun, AgentRunStatus, AgentRunStep, AgentStepStatus, BankTransaction, DocumentStatus, DocumentType,
    JournalEntry, JournalProposal, MatchStatus, ProposalStatus, ProposalType, RiskLevel, SourceDocument,
    TransactionDirection,
};
use crate::services::gemini_ocr;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RunCompletionSignal {
    pub decided_count: usize,
}

#[derive(Clone, Debug, Queueable)]
pub struct ReconcilePeriodV1 {
    pub workspace_id: Uuid,
    pub agent_run_id: Uuid,
    pub period_code: String,
    pub document_ids: Vec<Uuid>,
    pub override_api_key: Option<String>,
}

pub fn run_completion_token(agent_run_id: Uuid) -> String {
    format!("agent-run.{agent_run_id}.complete")
}

#[workflow]
impl ReconcilePeriodV1 {
    async fn handle(self, run: &Run) -> laravel::Result<()> {
        let receipts = run.step("extract_receipt_ocr", self.step_extract_receipts()).await?;

        let bank_rows = run.step("normalize_bank_csv", self.step_normalize_bank_csv()).await?;

        let ledger_fingerprints = run
            .step("query_ledger_duplicates", self.step_query_ledger_duplicates())
            .await?;

        let report = run
            .step(
                "reconcile_and_trace_imbalance",
                self.step_reconcile(bank_rows, receipts, ledger_fingerprints),
            )
            .await?;

        let staged_count = run
            .step("stage_proposed_actions", self.step_stage_proposals(report))
            .await?;

        if staged_count > 0 {
            let token = run_completion_token(self.agent_run_id);
            let signal = run.wait_for::<RunCompletionSignal>(&token).await?;
            run.step("finalize_agent_run", self.step_finalize(signal.decided_count))
                .await?;
        } else {
            run.step("finalize_agent_run", self.step_finalize(0)).await?;
        }

        Ok(())
    }

    async fn step_extract_receipts(&self) -> laravel::Result<Vec<ReceiptCandidate>> {
        let started = Instant::now();
        let mut agent_run = AgentRun::find_or_fail(self.agent_run_id).await?;
        let now: Timestamp = laravel::now().into();
        update!(agent_run {
            status: AgentRunStatus::Running,
            started_at: now,
        })
        .await?;

        let docs = self.load_target_documents().await?;
        let disk = storage::disk("uploads")?;
        let mut candidates = Vec::new();
        let mut cache_hits = 0usize;

        for mut doc in docs {
            if !matches!(doc.doc_type, DocumentType::ReceiptImage | DocumentType::WaTransfer) {
                continue;
            }

            let bytes = disk.get(&doc.storage_key).await?;
            let mime = if doc.storage_key.ends_with(".jpg") || doc.storage_key.ends_with(".jpeg") {
                "image/jpeg"
            } else {
                "image/png"
            };
            let filename = doc
                .extracted_payload
                .as_ref()
                .and_then(|v| v.get("filename"))
                .and_then(|v| v.as_str())
                .unwrap_or("nota.png")
                .to_owned();

            let extracted = gemini_ocr::extract_receipt_with_key(
                &doc.sha256_hash,
                &bytes,
                mime,
                &filename,
                self.override_api_key.as_deref(),
            )
            .await?;
            if extracted.source == "golden_cache" {
                cache_hits += 1;
            }

            let merged_payload = json!({
                "filename": filename,
                "vendor": extracted.vendor,
                "txDate": extracted.tx_date,
                "amountIdr": extracted.amount_idr,
                "suggestedExpenseCode": extracted.suggested_expense_code,
                "description": extracted.description,
                "confidenceScore": extracted.confidence_score,
                "ocrSource": extracted.source,
            });

            update!(doc {
                extracted_payload: merged_payload,
                status: DocumentStatus::Parsed,
            })
            .await?;

            candidates.push(ReceiptCandidate {
                document_id: doc.id.to_string(),
                vendor: extracted.vendor,
                tx_date: extracted.tx_date,
                amount_idr: extracted.amount_idr,
                suggested_expense_code: extracted.suggested_expense_code,
                description: extracted.description,
                confidence_score: extracted.confidence_score,
            });
        }

        record_step(
            self.agent_run_id,
            1,
            "extract_receipt_ocr",
            json!({ "workspaceId": self.workspace_id, "periodCode": self.period_code }),
            json!({ "receiptsParsed": candidates.len(), "goldenCacheHits": cache_hits }),
            started.elapsed().as_millis() as i32,
            AgentStepStatus::Ok,
        )
        .await?;

        Ok(candidates)
    }

    async fn step_normalize_bank_csv(&self) -> laravel::Result<Vec<BankRow>> {
        let started = Instant::now();
        let docs = self.load_target_documents().await?;
        let disk = storage::disk("uploads")?;
        let mut all_rows = Vec::new();

        for mut doc in docs {
            let format = match doc.doc_type {
                DocumentType::BankCsv => StatementFormat::Csv,
                DocumentType::BankXlsx => StatementFormat::Xlsx,
                _ => continue,
            };

            let bytes = disk.get(&doc.storage_key).await?;
            let parsed = match accounting::parse_bank_statement(format, &bytes) {
                Ok(p) => p,
                Err(err) => {
                    update!(doc {
                        status: DocumentStatus::Failed
                    })
                    .await?;
                    record_step(
                        self.agent_run_id,
                        2,
                        "normalize_bank_csv",
                        json!({ "documentId": doc.id }),
                        json!({ "error": err.to_string() }),
                        started.elapsed().as_millis() as i32,
                        AgentStepStatus::Error,
                    )
                    .await?;
                    continue;
                }
            };

            for row in &parsed.rows {
                let exists = BankTransaction::query()
                    .filter(
                        BankTransaction::workspace_id.eq(self.workspace_id)
                            & BankTransaction::fingerprint_hash.eq(&row.fingerprint_hash),
                    )
                    .first()
                    .await?;

                if exists.is_none() {
                    let tx_date = parse_civil_date(&row.tx_date);
                    let direction = match row.direction {
                        FlowDirection::Inflow => TransactionDirection::Inflow,
                        FlowDirection::Outflow => TransactionDirection::Outflow,
                    };

                    create!(BankTransaction {
                        workspace_id: self.workspace_id,
                        source_document_id: doc.id,
                        tx_date,
                        description: row.description.clone(),
                        amount_idr: row.amount_idr,
                        direction,
                        fingerprint_hash: row.fingerprint_hash.clone(),
                        match_status: MatchStatus::Unmatched,
                    })
                    .await?;
                }
            }

            update!(doc {
                status: DocumentStatus::Parsed
            })
            .await?;
            all_rows.extend(parsed.rows);
        }

        record_step(
            self.agent_run_id,
            2,
            "normalize_bank_csv",
            json!({ "workspaceId": self.workspace_id }),
            json!({ "normalizedBankRows": all_rows.len() }),
            started.elapsed().as_millis() as i32,
            AgentStepStatus::Ok,
        )
        .await?;

        Ok(all_rows)
    }

    async fn step_query_ledger_duplicates(&self) -> laravel::Result<Vec<String>> {
        let started = Instant::now();
        let existing_entries = JournalEntry::query()
            .filter(JournalEntry::workspace_id.eq(self.workspace_id))
            .get()
            .await?;

        let fingerprints: Vec<String> = existing_entries
            .iter()
            .map(|entry| {
                format!(
                    "{}|{}|{}",
                    entry.memo.to_ascii_lowercase(),
                    entry.entry_date,
                    entry.total_debit_idr
                )
            })
            .collect();

        record_step(
            self.agent_run_id,
            3,
            "query_ledger_duplicates",
            json!({ "workspaceId": self.workspace_id }),
            json!({ "existingPostedEntries": existing_entries.len() }),
            started.elapsed().as_millis() as i32,
            AgentStepStatus::Ok,
        )
        .await?;

        Ok(fingerprints)
    }

    async fn step_reconcile(
        &self,
        bank_rows: Vec<BankRow>,
        receipts: Vec<ReceiptCandidate>,
        ledger_fingerprints: Vec<String>,
    ) -> laravel::Result<ReconciliationReport> {
        let started = Instant::now();
        let report = accounting::reconcile(&bank_rows, &receipts, &ledger_fingerprints);

        for fp in &report.matched_bank_fingerprints {
            if let Some(mut tx) = BankTransaction::query()
                .filter(BankTransaction::workspace_id.eq(self.workspace_id) & BankTransaction::fingerprint_hash.eq(fp))
                .first()
                .await?
            {
                update!(tx {
                    match_status: MatchStatus::Matched
                })
                .await?;
            }
        }

        for fp in &report.anomaly_bank_fingerprints {
            if let Some(mut tx) = BankTransaction::query()
                .filter(BankTransaction::workspace_id.eq(self.workspace_id) & BankTransaction::fingerprint_hash.eq(fp))
                .first()
                .await?
            {
                update!(tx {
                    match_status: MatchStatus::Anomaly
                })
                .await?;
            }
        }

        let high_count = report
            .proposals
            .iter()
            .filter(|p| p.risk_level == DomainRiskLevel::High)
            .count();
        let medium_count = report
            .proposals
            .iter()
            .filter(|p| p.risk_level == DomainRiskLevel::Medium)
            .count();

        record_step(
            self.agent_run_id,
            4,
            "reconcile_and_trace_imbalance",
            json!({ "bankRows": bank_rows.len(), "receipts": receipts.len() }),
            json!({
                "totalProposals": report.proposals.len(),
                "highRiskAnomalies": high_count,
                "mediumRiskLowConfidence": medium_count,
            }),
            started.elapsed().as_millis() as i32,
            AgentStepStatus::Ok,
        )
        .await?;

        Ok(report)
    }

    async fn step_stage_proposals(&self, report: ReconciliationReport) -> laravel::Result<usize> {
        let started = Instant::now();
        let accounts = Account::query()
            .filter(Account::workspace_id.eq(self.workspace_id))
            .get()
            .await?;
        let account_names: HashMap<String, String> = accounts.into_iter().map(|a| (a.code, a.name)).collect();

        let bank_txs = BankTransaction::query()
            .filter(BankTransaction::workspace_id.eq(self.workspace_id))
            .get()
            .await?;
        let bank_id_by_fp: HashMap<String, Uuid> =
            bank_txs.into_iter().map(|tx| (tx.fingerprint_hash, tx.id)).collect();

        let mut staged = 0usize;
        for item in &report.proposals {
            let source_doc_id = item
                .source_document_id
                .as_deref()
                .and_then(|raw| Uuid::parse_str(raw).ok());
            let bank_tx_id = item
                .bank_row_fingerprint
                .as_deref()
                .and_then(|fp| bank_id_by_fp.get(fp).copied());

            let enriched_lines: Vec<serde_json::Value> = item
                .proposed_lines
                .iter()
                .map(|line| {
                    let name = account_names
                        .get(&line.account_code)
                        .cloned()
                        .unwrap_or_else(|| line.account_code.clone());
                    json!({
                        "accountCode": line.account_code,
                        "accountName": name,
                        "debitIdr": line.debit_idr,
                        "creditIdr": line.credit_idr,
                    })
                })
                .collect();

            let proposal_type = match item.proposal_type {
                DomainProposalType::NewEntry => ProposalType::NewEntry,
                DomainProposalType::Correction => ProposalType::Correction,
                DomainProposalType::DuplicateFlag => ProposalType::DuplicateFlag,
            };
            let risk_level = match item.risk_level {
                DomainRiskLevel::Low => RiskLevel::Low,
                DomainRiskLevel::Medium => RiskLevel::Medium,
                DomainRiskLevel::High => RiskLevel::High,
            };
            let confidence_str = format!("{:.4}", item.confidence_score.clamp(0.0, 1.0));
            let confidence_score = confidence_str.parse::<Decimal>()?;

            let proposal_id = str::uuid();
            let wait_token = format!("proposal.{proposal_id}.decision");

            create!(JournalProposal {
                id: proposal_id,
                workspace_id: self.workspace_id,
                agent_run_id: self.agent_run_id,
                source_document_id: source_doc_id,
                bank_transaction_id: bank_tx_id,
                wait_token,
                proposal_type,
                risk_level,
                confidence_score,
                proposed_lines: json!({
                    "entryDate": item.entry_date,
                    "memo": item.memo,
                    "lines": enriched_lines,
                }),
                anomaly_flags: json!(item.anomaly_flags),
                explanation_text: item.explanation_text.clone(),
                status: ProposalStatus::PendingReview,
            })
            .await?;

            staged += 1;
        }

        let mut anomaly_flags: Vec<String> = report
            .proposals
            .iter()
            .flat_map(|p| p.anomaly_flags.iter().cloned())
            .collect();
        anomaly_flags.sort();
        anomaly_flags.dedup();

        let high_count = report
            .proposals
            .iter()
            .filter(|p| p.risk_level == DomainRiskLevel::High)
            .count();
        let medium_count = report
            .proposals
            .iter()
            .filter(|p| p.risk_level == DomainRiskLevel::Medium)
            .count();
        let low_count = report
            .proposals
            .iter()
            .filter(|p| p.risk_level == DomainRiskLevel::Low)
            .count();
        let receipt_count = report
            .proposals
            .iter()
            .filter(|p| p.source_document_id.is_some())
            .count();
        let bank_count = report.matched_bank_fingerprints.len() + report.anomaly_bank_fingerprints.len();

        let mut agent_run = AgentRun::find_or_fail(self.agent_run_id).await?;
        let ai_summary = gemini_ocr::synthesize_reconciliation_brief(gemini_ocr::ReconciliationBriefInput {
            goal: &agent_run.goal,
            receipts_count: receipt_count,
            bank_rows_count: bank_count,
            high_risk_count: high_count,
            medium_risk_count: medium_count,
            low_risk_count: low_count,
            anomaly_flags: &anomaly_flags,
            override_api_key: self.override_api_key.as_deref(),
        })
        .await;

        let next_status = if staged > 0 {
            AgentRunStatus::AwaitingHuman
        } else {
            AgentRunStatus::Completed
        };
        update!(agent_run { status: next_status }).await?;

        record_step(
            self.agent_run_id,
            5,
            "stage_proposed_actions",
            json!({ "workspaceId": self.workspace_id }),
            json!({
                "stagedProposals": staged,
                "awaitingHuman": staged > 0,
                "aiSummary": ai_summary,
            }),
            started.elapsed().as_millis() as i32,
            AgentStepStatus::Ok,
        )
        .await?;

        Ok(staged)
    }

    async fn step_finalize(&self, decided_count: usize) -> laravel::Result<()> {
        let started = Instant::now();
        let mut agent_run = AgentRun::find_or_fail(self.agent_run_id).await?;
        let now: Timestamp = laravel::now().into();
        update!(agent_run {
            status: AgentRunStatus::Completed,
            finished_at: now,
        })
        .await?;

        record_step(
            self.agent_run_id,
            6,
            "finalize_agent_run",
            json!({ "decidedCount": decided_count }),
            json!({ "status": "COMPLETED" }),
            started.elapsed().as_millis() as i32,
            AgentStepStatus::Ok,
        )
        .await?;

        Ok(())
    }

    async fn load_target_documents(&self) -> laravel::Result<Vec<SourceDocument>> {
        let all = SourceDocument::query()
            .filter(SourceDocument::workspace_id.eq(self.workspace_id))
            .order_by(SourceDocument::created_at.asc())
            .get()
            .await?;

        if self.document_ids.is_empty() {
            Ok(all)
        } else {
            Ok(all
                .into_iter()
                .filter(|doc| self.document_ids.contains(&doc.id))
                .collect())
        }
    }
}

async fn record_step(
    agent_run_id: Uuid,
    step_index: i32,
    tool_name: &str,
    input_summary: serde_json::Value,
    output_summary: serde_json::Value,
    latency_ms: i32,
    status: AgentStepStatus,
) -> laravel::Result<()> {
    create!(AgentRunStep {
        agent_run_id,
        step_index,
        tool_name,
        input_summary,
        output_summary,
        latency_ms: latency_ms.max(0),
        status,
    })
    .await?;

    Ok(())
}

fn parse_civil_date(iso: &str) -> Date {
    let parts: Vec<&str> = iso.split('-').collect();
    if parts.len() == 3
        && let (Ok(y), Ok(m), Ok(d)) = (parts[0].parse::<i16>(), parts[1].parse::<i8>(), parts[2].parse::<i8>())
        && let Ok(date) = Date::new(y, m, d)
    {
        return date;
    }
    Date::new(2026, 12, 11).expect("valid fallback date")
}
