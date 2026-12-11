use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{agent_runs, demo, documents, periods, proposals, reports};
use crate::http::middleware::require_workspace_header;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.prefix("/v1").middleware(require_workspace_header).group(|route| {
        route
            .post("/demo/bootstrap", demo::bootstrap)
            .middleware(Throttle::per_hour(60));
        route
            .post("/demo/reset", demo::reset)
            .middleware(Throttle::per_hour(60));

        route.get("/workspaces/{workspace_id}/documents", documents::index);
        route
            .post("/workspaces/{workspace_id}/documents", documents::store)
            .middleware(Throttle::per_hour(30));
        route.get(
            "/workspaces/{workspace_id}/documents/{doc_id}/file",
            documents::show_file,
        );

        route.get("/workspaces/{workspace_id}/agent-runs", agent_runs::index);
        route
            .post("/workspaces/{workspace_id}/agent-runs", agent_runs::store)
            .middleware(Throttle::per_hour(30));
        route.get("/workspaces/{workspace_id}/agent-runs/{run_id}", agent_runs::show);

        route.get("/workspaces/{workspace_id}/proposals", proposals::index);
        route.post(
            "/workspaces/{workspace_id}/proposals/{proposal_id}/decision",
            proposals::decide,
        );
        route.get("/workspaces/{workspace_id}/audit-logs", proposals::audit_logs);

        route.get("/workspaces/{workspace_id}/periods", periods::index);
        route.post("/workspaces/{workspace_id}/periods/{period_id}/close", periods::close);

        route.get("/workspaces/{workspace_id}/reports/sak-emkm", reports::sak_emkm);
    });
}
