use laravel::context;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::http::api::ApiError;
use crate::models::Workspace;

pub const WORKSPACE_HEADER: &str = "x-workspace-id";

pub fn parse_workspace_header(request: &Request) -> Result<Uuid, ApiError> {
    let raw = request
        .header(WORKSPACE_HEADER)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            ApiError::bad_request(
                "MISSING_WORKSPACE_HEADER",
                "Header X-Workspace-ID wajib disertakan dengan format UUIDv4.",
            )
        })?;

    let parsed = Uuid::parse_str(raw).map_err(|_| {
        ApiError::bad_request(
            "INVALID_WORKSPACE_HEADER",
            "Header X-Workspace-ID tidak valid. Gunakan UUIDv4 yang sah.",
        )
    })?;

    Ok(parsed)
}

pub async fn resolve_scoped_workspace(request: &Request, path_workspace_id: Uuid) -> Result<Workspace, Response> {
    let header_workspace_id = match parse_workspace_header(request) {
        Ok(id) => id,
        Err(err) => return Err(err.into_response()),
    };

    if header_workspace_id != path_workspace_id {
        return Err(ApiError::forbidden(
            "WORKSPACE_MISMATCH",
            "Akses ditolak: X-Workspace-ID tidak cocok dengan workspace pada URL.",
        )
        .into_response());
    }

    let workspace = match Workspace::find(path_workspace_id).await {
        Ok(Some(ws)) => ws,
        Ok(None) => {
            return Err(ApiError::not_found(
                "WORKSPACE_NOT_FOUND",
                "Workspace tidak ditemukan atau sudah kedaluwarsa.",
            )
            .into_response());
        }
        Err(err) => {
            laravel::report(err);
            return Err(ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "DATABASE_ERROR",
                "Gagal memuat data workspace.",
            )
            .into_response());
        }
    };

    if let Some(expires_at) = workspace.expires_at
        && expires_at <= laravel::now().into()
    {
        return Err(ApiError::not_found(
            "WORKSPACE_EXPIRED",
            "Sesi demo workspace telah kedaluwarsa. Muat ulang demo untuk membuat sesi baru.",
        )
        .into_response());
    }

    Ok(workspace)
}

#[middleware]
pub async fn require_workspace_header(request: Request, next: Next) -> Response {
    let workspace_id = match parse_workspace_header(&request) {
        Ok(id) => id,
        Err(err) => return err.into_response(),
    };

    context::add("workspace_id", workspace_id.to_string());

    let response = next.run(request).await;
    response.with_header(WORKSPACE_HEADER, workspace_id.to_string())
}
