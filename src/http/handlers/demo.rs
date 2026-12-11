use laravel::prelude::*;
use serde_json::json;

use crate::actions::demo::{bootstrap_demo_workspace, reset_demo_workspace};
use crate::http::api::{ApiError, api_data, api_ok};
use crate::http::middleware::parse_workspace_header;

pub async fn bootstrap(request: Request) -> Response {
    let workspace_id = match parse_workspace_header(&request) {
        Ok(id) => id,
        Err(err) => return err.into_response(),
    };

    match bootstrap_demo_workspace(workspace_id).await {
        Ok(result) => {
            let status = if result.created {
                StatusCode::CREATED
            } else {
                StatusCode::OK
            };
            api_data(status, result)
        }
        Err(err) => {
            laravel::report(err);
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "DEMO_BOOTSTRAP_FAILED",
                "Gagal menyiapkan workspace demo UMKM.",
            )
            .into_response()
        }
    }
}

pub async fn reset(request: Request) -> Response {
    let workspace_id = match parse_workspace_header(&request) {
        Ok(id) => id,
        Err(err) => return err.into_response(),
    };

    match reset_demo_workspace(workspace_id).await {
        Ok(result) => api_ok(json!({
            "workspaceId": result.workspace_id,
            "name": result.name,
            "periodId": result.period_id,
            "periodCode": result.period_code,
            "documentsCount": result.documents_count,
            "resetAt": laravel::now().to_string(),
        })),
        Err(err) => {
            laravel::report(err);
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "DEMO_RESET_FAILED",
                "Gagal mengatur ulang workspace demo.",
            )
            .into_response()
        }
    }
}
