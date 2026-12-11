use laravel::model::create;
use laravel::prelude::*;
use laravel::str::{self, Uuid};
use serde::Deserialize;
use serde_json::json;

use crate::actions::demo::DEFAULT_DEMO_PERIOD_CODE;
use crate::http::api::{ApiError, api_data, api_ok};
use crate::http::middleware::resolve_scoped_workspace;
use crate::models::{AgentRun, AgentRunStatus, AgentRunStep};
use crate::workflows::ReconcilePeriodV1;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartAgentRunBody {
    pub goal: Option<String>,
    pub period_code: Option<String>,
    #[serde(default)]
    pub document_ids: Vec<Uuid>,
}

pub async fn index(Params(workspace_id): Params<Uuid>, request: Request) -> Response {
    let workspace = match resolve_scoped_workspace(&request, workspace_id).await {
        Ok(ws) => ws,
        Err(resp) => return resp,
    };

    let runs = match AgentRun::query()
        .filter(AgentRun::workspace_id.eq(workspace.id))
        .order_by(AgentRun::created_at.desc())
        .limit(10)
        .get()
        .await
    {
        Ok(rows) => rows,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "AGENT_RUNS_LOAD_FAILED",
                "Gagal memuat riwayat eksekusi agen.",
            )
            .into_response();
        }
    };

    let payload: Vec<serde_json::Value> = runs
        .into_iter()
        .map(|run| {
            json!({
                "id": run.id,
                "workflowRunId": run.workflow_run_id,
                "goal": run.goal,
                "status": run.status,
                "planSteps": run.plan_steps,
                "startedAt": run.started_at.map(|ts| ts.to_string()),
                "finishedAt": run.finished_at.map(|ts| ts.to_string()),
                "createdAt": run.created_at.map(|ts| ts.to_string()),
            })
        })
        .collect();

    api_ok(payload)
}

pub async fn store(Params(workspace_id): Params<Uuid>, request: Request) -> Response {
    let workspace = match resolve_scoped_workspace(&request, workspace_id).await {
        Ok(ws) => ws,
        Err(resp) => return resp,
    };

    let body: StartAgentRunBody = request
        .content()
        .and_then(|raw| serde_json::from_slice(raw).ok())
        .unwrap_or_default();
    let period_code = body
        .period_code
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_DEMO_PERIOD_CODE.to_owned());
    let goal = body
        .goal
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("Rekonsiliasi & Deteksi Anomali Periode {period_code}"));

    let agent_run_id = str::uuid();
    let workflow_key = format!("wf-{}", agent_run_id.simple());
    let plan_steps = json!([
        "extract_receipt_ocr",
        "normalize_bank_csv",
        "query_ledger_duplicates",
        "reconcile_and_trace_imbalance",
        "stage_proposed_actions",
        "finalize_agent_run"
    ]);

    let run_record = match create!(AgentRun {
        id: agent_run_id,
        workspace_id: workspace.id,
        workflow_run_id: workflow_key.clone(),
        goal,
        status: AgentRunStatus::Queued,
        plan_steps,
    })
    .await
    {
        Ok(r) => r,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "AGENT_RUN_CREATE_FAILED",
                "Gagal membuat catatan eksekusi agen.",
            )
            .into_response();
        }
    };

    let override_api_key = request
        .header("x-llm-api-key")
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(str::to_owned);

    let workflow = ReconcilePeriodV1 {
        workspace_id: workspace.id,
        agent_run_id: run_record.id,
        period_code,
        document_ids: body.document_ids,
        override_api_key,
    };

    let started_wf = match workflow.start().await {
        Ok(wf_run) => wf_run,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "WORKFLOW_START_FAILED",
                "Gagal menjadwalkan durable workflow rekonsiliasi.",
            )
            .into_response();
        }
    };

    // Reload status in case sync queue driver (in tests) already advanced the workflow
    let current_status = AgentRun::find(run_record.id)
        .await
        .ok()
        .flatten()
        .map(|r| r.status)
        .unwrap_or(run_record.status);

    api_data(
        StatusCode::ACCEPTED,
        json!({
            "runId": run_record.id,
            "workflowRunId": started_wf.to_string(),
            "status": current_status,
        }),
    )
}

pub async fn show(Params((workspace_id, run_id)): Params<(Uuid, Uuid)>, request: Request) -> Response {
    let workspace = match resolve_scoped_workspace(&request, workspace_id).await {
        Ok(ws) => ws,
        Err(resp) => return resp,
    };

    let run = match AgentRun::query()
        .filter(AgentRun::workspace_id.eq(workspace.id) & AgentRun::id.eq(run_id))
        .first()
        .await
    {
        Ok(Some(r)) => r,
        Ok(None) => {
            return ApiError::not_found(
                "AGENT_RUN_NOT_FOUND",
                "Eksekusi agen tidak ditemukan pada workspace ini.",
            )
            .into_response();
        }
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "AGENT_RUN_LOAD_FAILED",
                "Gagal memuat status eksekusi agen.",
            )
            .into_response();
        }
    };

    let steps = match AgentRunStep::query()
        .filter(AgentRunStep::agent_run_id.eq(run.id))
        .order_by(AgentRunStep::step_index.asc())
        .get()
        .await
    {
        Ok(rows) => rows,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "AGENT_STEPS_LOAD_FAILED",
                "Gagal memuat jejak langkah agen.",
            )
            .into_response();
        }
    };

    let steps_json: Vec<serde_json::Value> = steps
        .into_iter()
        .map(|step| {
            json!({
                "id": step.id,
                "stepIndex": step.step_index,
                "toolName": step.tool_name,
                "inputSummary": step.input_summary,
                "outputSummary": step.output_summary,
                "latencyMs": step.latency_ms,
                "status": step.status,
                "createdAt": step.created_at.to_string(),
            })
        })
        .collect();

    api_ok(json!({
        "run": {
            "id": run.id,
            "workflowRunId": run.workflow_run_id,
            "goal": run.goal,
            "status": run.status,
            "planSteps": run.plan_steps,
            "startedAt": run.started_at.map(|ts| ts.to_string()),
            "finishedAt": run.finished_at.map(|ts| ts.to_string()),
            "createdAt": run.created_at.map(|ts| ts.to_string()),
        },
        "steps": steps_json,
    }))
}
