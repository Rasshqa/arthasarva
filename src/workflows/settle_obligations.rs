use std::collections::HashSet;
use std::time::Instant;

use laravel::model::{create, update};
use laravel::queue::Queueable;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::workflow::{Run, workflow};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::config::services::Connectors;
use crate::domain::accounting::settlement::{
    LiquidityMatchSummary, ObligationMatchOutcome, build_payment_batch_artifacts, match_obligations_to_cash,
};
use crate::models::{
    AccountingPeriod, AgentRun, AgentRunStatus, AgentRunStep, AgentStepStatus, ConnectorSystemType,
    FinancialObligation, ObligationExecutionStatus, PaymentBatch, PaymentBatchStatus, Workspace,
};
use crate::services::{approval_notifier, connectors};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SettlementDecision {
    VerifyAndExecute,
    Reject,
}

#[derive(Clone, Debug, Queueable)]
pub struct SettleObligationsV1 {
    pub workspace_id: Uuid,
    pub agent_run_id: Uuid,
    pub period_code: String,
}

pub fn settlement_wait_token(agent_run_id: Uuid) -> String {
    format!("settlement-run.{agent_run_id}.approval")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct StepPullSummary {
    obligation_ids: Vec<Uuid>,
    finance_count: usize,
    tax_count: usize,
    total_liquid_cash_idr: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct StepBatchSummary {
    batch_id: Uuid,
    notification_id: Option<Uuid>,
    total_amount_idr: i64,
    obligation_count: usize,
}

#[workflow]
impl SettleObligationsV1 {
    pub async fn handle(self, run: &Run) -> laravel::Result<()> {
        let pulled = run
            .step("pull_obligations_and_balances", async {
                self.step_pull_obligations().await
            })
            .await?;

        let matched = run
            .step("match_obligations_to_cash", async {
                self.step_match_obligations(&pulled).await
            })
            .await?;

        let batch_summary = run
            .step("prepare_payment_files_and_notify", async {
                self.step_prepare_batch_and_notify(&pulled, &matched).await
            })
            .await?;

        if batch_summary.obligation_count == 0 {
            run.step("finalize_empty_settlement", async {
                self.step_mark_run_completed().await
            })
            .await?;
            return Ok(());
        }

        let token = settlement_wait_token(self.agent_run_id);
        let decision = run.wait_for::<SettlementDecision>(token).await?;

        run.step("finalize_settlement_gate", async {
            self.step_finalize_after_gate(decision, batch_summary.batch_id).await
        })
        .await?;

        Ok(())
    }
}

impl SettleObligationsV1 {
    async fn step_pull_obligations(&self) -> laravel::Result<StepPullSummary> {
        let started = Instant::now();
        let now: Timestamp = laravel::now().into();

        if let Some(mut agent_run) = AgentRun::find(self.agent_run_id).await? {
            let _ = update!(agent_run {
                status: AgentRunStatus::Running,
                started_at: now,
            })
            .await;
        }

        let period = AccountingPeriod::query()
            .filter(
                AccountingPeriod::workspace_id.eq(self.workspace_id)
                    & AccountingPeriod::period_code.eq(&self.period_code),
            )
            .first()
            .await?
            .ok_or_else(|| laravel::Error::msg("Periode akuntansi tidak ditemukan."))?;

        let pulled_specs = connectors::pull_obligations_from_connectors(self.workspace_id, &self.period_code).await?;
        let connections = connectors::ensure_workspace_connections(self.workspace_id).await?;
        let balances = connectors::query_workspace_cash_balances(self.workspace_id).await?;
        let total_liquid_cash_idr: i64 = balances.iter().map(|b| b.balance_idr.max(0)).sum();

        let existing = FinancialObligation::query()
            .filter(FinancialObligation::workspace_id.eq(self.workspace_id))
            .get()
            .await?;

        let mut obligation_ids = Vec::new();
        let mut finance_count = 0usize;
        let mut tax_count = 0usize;

        for spec in pulled_specs {
            let conn_id = connections
                .iter()
                .find(|c| c.system_type == spec.source_system)
                .map(|c| c.id);

            let record = if let Some(found) = existing
                .iter()
                .find(|e| e.source_system == spec.source_system && e.external_ref == spec.external_ref)
            {
                if found.execution_status == ObligationExecutionStatus::Settled {
                    continue;
                }
                let mut cloned = found.clone();
                update!(cloned {
                    amount_idr: spec.amount_idr,
                    billing_code: spec.billing_code.clone(),
                    tax_code: spec.tax_code.clone(),
                    execution_status: ObligationExecutionStatus::Pulled,
                })
                .await?;
                cloned
            } else {
                create!(FinancialObligation {
                    workspace_id: self.workspace_id,
                    period_id: period.id,
                    connection_id: conn_id,
                    source_system: spec.source_system,
                    external_ref: spec.external_ref,
                    category: spec.category,
                    counterparty_name: spec.counterparty_name,
                    tax_code: spec.tax_code,
                    billing_code: spec.billing_code,
                    due_date: connectors::parse_date_or_default(&spec.due_date),
                    amount_idr: spec.amount_idr,
                    debit_account_code: spec.debit_account_code,
                    credit_account_code: spec.credit_account_code,
                    execution_status: connectors::default_execution_status_after_pull(),
                    metadata_json: json!({ "periodCode": self.period_code }),
                })
                .await?
            };

            match record.source_system {
                ConnectorSystemType::FinanceErp => finance_count += 1,
                ConnectorSystemType::TaxPortal => tax_count += 1,
            }
            obligation_ids.push(record.id);
        }

        let _ = record_step(
            self.agent_run_id,
            1,
            "pull_obligations_and_balances",
            json!({ "periodCode": self.period_code }),
            json!({
                "financeCount": finance_count,
                "taxCount": tax_count,
                "totalLiquidCashIdr": total_liquid_cash_idr,
            }),
            started.elapsed().as_millis() as i32,
            AgentStepStatus::Ok,
        )
        .await;

        Ok(StepPullSummary {
            obligation_ids,
            finance_count,
            tax_count,
            total_liquid_cash_idr,
        })
    }

    async fn step_match_obligations(&self, pulled: &StepPullSummary) -> laravel::Result<LiquidityMatchSummary> {
        let started = Instant::now();
        let balances = connectors::query_workspace_cash_balances(self.workspace_id).await?;
        let reserve_idr = laravel::config().section::<Connectors>().minimum_cash_reserve_idr;

        let all_obligations = FinancialObligation::query()
            .filter(FinancialObligation::workspace_id.eq(self.workspace_id))
            .order_by(FinancialObligation::due_date.asc())
            .get()
            .await?;

        let pulled_set: HashSet<Uuid> = pulled.obligation_ids.iter().copied().collect();
        let selected: Vec<FinancialObligation> = all_obligations
            .into_iter()
            .filter(|o| pulled_set.contains(&o.id))
            .collect();

        let candidates: Vec<_> = selected.iter().map(connectors::obligation_to_candidate).collect();
        let match_summary = match_obligations_to_cash(&balances, &candidates, reserve_idr);

        for item in &match_summary.items {
            if let Ok(ob_id) = Uuid::parse_str(&item.obligation_id)
                && let Some(ob) = selected.iter().find(|o| o.id == ob_id)
            {
                let mut cloned = ob.clone();
                let next_match = connectors::obligation_status_for_match(item.match_outcome);
                let _ = update!(cloned {
                    balance_match_status: next_match,
                })
                .await;
            }
        }

        let _ = record_step(
            self.agent_run_id,
            2,
            "match_obligations_to_cash",
            json!({ "obligationCount": candidates.len(), "reserveIdr": reserve_idr }),
            json!({
                "preBalanceIdr": match_summary.pre_balance_idr,
                "totalObligationIdr": match_summary.total_obligation_idr,
                "postBalanceIdr": match_summary.post_balance_idr,
                "liquidityStatus": match_summary.liquidity_status,
            }),
            started.elapsed().as_millis() as i32,
            AgentStepStatus::Ok,
        )
        .await;

        Ok(match_summary)
    }

    async fn step_prepare_batch_and_notify(
        &self,
        pulled: &StepPullSummary,
        matched: &LiquidityMatchSummary,
    ) -> laravel::Result<StepBatchSummary> {
        let started = Instant::now();
        let workspace = Workspace::find(self.workspace_id)
            .await?
            .ok_or_else(|| laravel::Error::msg("Workspace tidak ditemukan."))?;
        let period = AccountingPeriod::query()
            .filter(
                AccountingPeriod::workspace_id.eq(self.workspace_id)
                    & AccountingPeriod::period_code.eq(&self.period_code),
            )
            .first()
            .await?
            .ok_or_else(|| laravel::Error::msg("Periode akuntansi tidak ditemukan."))?;

        let all_obligations = FinancialObligation::query()
            .filter(FinancialObligation::workspace_id.eq(self.workspace_id))
            .order_by(FinancialObligation::due_date.asc())
            .get()
            .await?;

        let payable_ids: HashSet<String> = matched
            .items
            .iter()
            .filter(|item| item.match_outcome != ObligationMatchOutcome::DuplicateFlag)
            .map(|item| item.obligation_id.clone())
            .collect();

        let included: Vec<FinancialObligation> = all_obligations
            .into_iter()
            .filter(|o| payable_ids.contains(&o.id.to_string()))
            .collect();

        if included.is_empty() {
            return Ok(StepBatchSummary {
                batch_id: Uuid::nil(),
                notification_id: None,
                total_amount_idr: 0,
                obligation_count: 0,
            });
        }

        let candidates: Vec<_> = included.iter().map(connectors::obligation_to_candidate).collect();
        let refs: Vec<&_> = candidates.iter().collect();

        let batch_code = format!(
            "BATCH-{}-{}",
            self.period_code.replace('-', ""),
            self.agent_run_id.simple().to_string()[..6].to_ascii_uppercase()
        );
        let artifacts = build_payment_batch_artifacts(&batch_code, &workspace.name, &refs, matched);

        let batch = create!(PaymentBatch {
            workspace_id: self.workspace_id,
            period_id: period.id,
            agent_run_id: Some(self.agent_run_id),
            batch_code: artifacts.batch_code.clone(),
            wait_token: settlement_wait_token(self.agent_run_id),
            pre_balance_idr: matched.pre_balance_idr,
            total_amount_idr: artifacts.total_amount_idr,
            post_balance_idr: matched.post_balance_idr,
            liquidity_status: connectors::batch_liquidity_status(matched.liquidity_status),
            obligation_count: artifacts.obligation_count as i32,
            csv_payload: artifacts.csv_payload,
            iso20022_xml: artifacts.iso20022_xml,
            tax_ebilling_json: artifacts.tax_ebilling_json,
            bundle_sha256: artifacts.bundle_sha256.clone(),
            status: PaymentBatchStatus::PendingApproval,
        })
        .await?;

        for ob in &included {
            let mut cloned = ob.clone();
            let _ = update!(cloned {
                execution_status: ObligationExecutionStatus::PendingApproval,
            })
            .await;
        }

        let notification = approval_notifier::dispatch_batch_approval_notification(
            self.workspace_id,
            &batch,
            pulled.finance_count,
            pulled.tax_count,
        )
        .await?;

        if let Some(mut agent_run) = AgentRun::find(self.agent_run_id).await? {
            let _ = update!(agent_run {
                status: AgentRunStatus::AwaitingHuman,
            })
            .await;
        }

        let _ = record_step(
            self.agent_run_id,
            3,
            "prepare_payment_files_and_notify",
            json!({ "obligationCount": artifacts.obligation_count }),
            json!({
                "batchId": batch.id,
                "batchCode": batch.batch_code,
                "bundleSha256": artifacts.bundle_sha256,
                "notificationId": notification.id,
                "gate": "PAUSED_AWAITING_ONE_CLICK_HUMAN_VERIFY",
            }),
            started.elapsed().as_millis() as i32,
            AgentStepStatus::Ok,
        )
        .await;

        Ok(StepBatchSummary {
            batch_id: batch.id,
            notification_id: Some(notification.id),
            total_amount_idr: batch.total_amount_idr,
            obligation_count: artifacts.obligation_count,
        })
    }

    async fn step_mark_run_completed(&self) -> laravel::Result<()> {
        let now: Timestamp = laravel::now().into();
        if let Some(mut agent_run) = AgentRun::find(self.agent_run_id).await? {
            let _ = update!(agent_run {
                status: AgentRunStatus::Completed,
                finished_at: now,
            })
            .await;
        }
        Ok(())
    }

    async fn step_finalize_after_gate(&self, decision: SettlementDecision, batch_id: Uuid) -> laravel::Result<()> {
        let now: Timestamp = laravel::now().into();
        let _ = record_step(
            self.agent_run_id,
            4,
            "finalize_settlement_gate",
            json!({ "batchId": batch_id }),
            json!({ "humanDecision": decision }),
            5,
            AgentStepStatus::Ok,
        )
        .await;

        if let Some(mut agent_run) = AgentRun::find(self.agent_run_id).await? {
            let _ = update!(agent_run {
                status: AgentRunStatus::Completed,
                finished_at: now,
            })
            .await;
        }
        Ok(())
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
