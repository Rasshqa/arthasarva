use laravel::http::{UploadedFile, header};
use laravel::model::create;
use laravel::prelude::*;
use laravel::storage;
use laravel::str::{self, Uuid};
use laravel::validation::ValidRequest;
use serde::Serialize;
use serde_json::json;

use crate::http::api::{ApiError, api_data, api_ok, sha256_hex};
use crate::http::middleware::resolve_scoped_workspace;
use crate::models::{DocumentStatus, DocumentType, SourceDocument};

const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MAX_STATEMENT_BYTES: usize = 5 * 1024 * 1024;

#[laravel::input]
#[validate(anyone)]
pub struct UploadDocumentForm {
    #[validate(required)]
    pub file: UploadedFile,
    pub doc_type: Option<DocumentType>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSummary {
    pub id: Uuid,
    pub doc_type: DocumentType,
    pub status: DocumentStatus,
    pub sha256_hash: String,
    pub filename: String,
    pub file_url: String,
    pub extracted_payload: Option<serde_json::Value>,
    pub created_at: Option<String>,
}

pub async fn index(Params(workspace_id): Params<Uuid>, request: Request) -> Response {
    let workspace = match resolve_scoped_workspace(&request, workspace_id).await {
        Ok(ws) => ws,
        Err(resp) => return resp,
    };

    let docs = match SourceDocument::query()
        .filter(SourceDocument::workspace_id.eq(workspace.id))
        .order_by(SourceDocument::created_at.desc())
        .get()
        .await
    {
        Ok(rows) => rows,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "DOCUMENT_LIST_FAILED",
                "Gagal memuat daftar dokumen workspace.",
            )
            .into_response();
        }
    };

    let items: Vec<DocumentSummary> = docs
        .into_iter()
        .map(|doc| {
            let filename = doc
                .extracted_payload
                .as_ref()
                .and_then(|p| p.get("filename"))
                .and_then(|v| v.as_str())
                .map(str::to_owned)
                .unwrap_or_else(|| doc.storage_key.rsplit('/').next().unwrap_or("dokumen").to_owned());
            let file_url = format!("/api/v1/workspaces/{}/documents/{}/file", workspace.id, doc.id);

            DocumentSummary {
                id: doc.id,
                doc_type: doc.doc_type,
                status: doc.status,
                sha256_hash: doc.sha256_hash,
                filename,
                file_url,
                extracted_payload: doc.extracted_payload,
                created_at: doc.created_at.map(|ts| ts.to_string()),
            }
        })
        .collect();

    api_ok(items)
}

pub async fn store(Params(workspace_id): Params<Uuid>, input: ValidRequest<UploadDocumentForm>) -> Response {
    let (form, request) = input.into_parts();
    let workspace = match resolve_scoped_workspace(&request, workspace_id).await {
        Ok(ws) => ws,
        Err(resp) => return resp,
    };

    let (doc_type, ext, max_bytes) = match classify_uploaded_file(&form.file, form.doc_type) {
        Ok(meta) => meta,
        Err(err) => return err.into_response(),
    };

    let bytes = match form.file.bytes().await {
        Ok(raw) => raw,
        Err(_) => {
            return ApiError::unprocessable(
                "FILE_READ_FAILED",
                "Berkas tidak dapat dibaca. Pastikan berkas tidak rusak.",
            )
            .into_response();
        }
    };

    if bytes.is_empty() {
        return ApiError::unprocessable(
            "EMPTY_FILE",
            "Berkas yang diunggah kosong. Pilih foto nota atau file mutasi yang valid.",
        )
        .into_response();
    }

    if bytes.len() > max_bytes {
        return ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "FILE_TOO_LARGE",
            format!(
                "Ukuran berkas melebihi batas maksimum {} MB.",
                max_bytes / (1024 * 1024)
            ),
        )
        .into_response();
    }

    let hash = sha256_hex(&bytes);
    let existing = match SourceDocument::query()
        .filter(SourceDocument::workspace_id.eq(workspace.id) & SourceDocument::sha256_hash.eq(&hash))
        .first()
        .await
    {
        Ok(found) => found,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "DOCUMENT_CHECK_FAILED",
                "Gagal memeriksa duplikasi dokumen.",
            )
            .into_response();
        }
    };

    if let Some(dup) = existing {
        let file_url = format!("/api/v1/workspaces/{}/documents/{}/file", workspace.id, dup.id);
        return api_data(
            StatusCode::ACCEPTED,
            json!({
                "documentId": dup.id,
                "docType": dup.doc_type,
                "status": dup.status,
                "sha256Hash": dup.sha256_hash,
                "duplicateOfId": dup.id,
                "fileUrl": file_url,
            }),
        );
    }

    let doc_id = str::uuid();
    let storage_key = format!("{}/{}.{}", workspace.id, doc_id, ext);

    let disk = match storage::disk("uploads") {
        Ok(disk) => disk,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "STORAGE_UNAVAILABLE",
                "Penyimpanan lokal dokumen tidak tersedia.",
            )
            .into_response();
        }
    };

    if let Err(err) = disk.put(&storage_key, bytes).await {
        laravel::report(err);
        return ApiError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "STORAGE_WRITE_FAILED",
            "Gagal menyimpan berkas dokumen ke volume lokal.",
        )
        .into_response();
    }

    let safe_client_name = sanitize_display_filename(form.file.client_name(), ext);

    let created = match create!(SourceDocument {
        id: doc_id,
        workspace_id: workspace.id,
        doc_type,
        storage_key,
        sha256_hash: hash.clone(),
        status: DocumentStatus::Uploaded,
        extracted_payload: json!({
            "filename": safe_client_name,
            "syntheticGolden": false,
        }),
    })
    .await
    {
        Ok(doc) => doc,
        Err(err) => {
            let _ = disk.delete(&format!("{}/{}.{}", workspace.id, doc_id, ext)).await;
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "DOCUMENT_SAVE_FAILED",
                "Gagal mencatat metadata dokumen di database.",
            )
            .into_response();
        }
    };

    let file_url = format!("/api/v1/workspaces/{}/documents/{}/file", workspace.id, created.id);

    api_data(
        StatusCode::ACCEPTED,
        json!({
            "documentId": created.id,
            "docType": created.doc_type,
            "status": created.status,
            "sha256Hash": created.sha256_hash,
            "duplicateOfId": null,
            "fileUrl": file_url,
        }),
    )
}

pub async fn show_file(Params((workspace_id, doc_id)): Params<(Uuid, Uuid)>, request: Request) -> Response {
    let workspace = match resolve_scoped_workspace(&request, workspace_id).await {
        Ok(ws) => ws,
        Err(resp) => return resp,
    };

    let doc = match SourceDocument::query()
        .filter(SourceDocument::workspace_id.eq(workspace.id) & SourceDocument::id.eq(doc_id))
        .first()
        .await
    {
        Ok(Some(doc)) => doc,
        Ok(None) => {
            return ApiError::not_found("DOCUMENT_NOT_FOUND", "Dokumen tidak ditemukan pada workspace ini.")
                .into_response();
        }
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "DOCUMENT_LOAD_FAILED",
                "Gagal memuat metadata dokumen.",
            )
            .into_response();
        }
    };

    if doc.storage_key.contains("..") || doc.storage_key.starts_with('/') {
        return ApiError::forbidden("INVALID_STORAGE_KEY", "Jalur penyimpanan dokumen tidak valid.").into_response();
    }

    let disk = match storage::disk("uploads") {
        Ok(disk) => disk,
        Err(err) => {
            laravel::report(err);
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "STORAGE_UNAVAILABLE",
                "Penyimpanan lokal dokumen tidak tersedia.",
            )
            .into_response();
        }
    };

    let bytes = match disk.get(&doc.storage_key).await {
        Ok(bytes) => bytes,
        Err(_) => {
            return ApiError::not_found(
                "DOCUMENT_FILE_MISSING",
                "Berkas fisik dokumen tidak ditemukan di penyimpanan lokal.",
            )
            .into_response();
        }
    };

    let content_type = validated_mime_for_key(&doc.storage_key);

    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, content_type),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CACHE_CONTROL, "private, max-age=3600"),
        ],
        bytes,
    )
        .into_response()
}

fn classify_uploaded_file(
    file: &UploadedFile,
    requested_type: Option<DocumentType>,
) -> Result<(DocumentType, &'static str, usize), ApiError> {
    if let Some(detected_mime) = file.content_type() {
        match detected_mime {
            "image/png" => {
                let doc_type = match requested_type {
                    Some(DocumentType::WaTransfer) => DocumentType::WaTransfer,
                    _ => DocumentType::ReceiptImage,
                };
                return Ok((doc_type, "png", MAX_IMAGE_BYTES));
            }
            "image/jpeg" => {
                let doc_type = match requested_type {
                    Some(DocumentType::WaTransfer) => DocumentType::WaTransfer,
                    _ => DocumentType::ReceiptImage,
                };
                return Ok((doc_type, "jpg", MAX_IMAGE_BYTES));
            }
            _ => {}
        }
    }

    let client_ext = file
        .client_name()
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();

    match client_ext.as_str() {
        "csv" => Ok((DocumentType::BankCsv, "csv", MAX_STATEMENT_BYTES)),
        "xlsx" => Ok((DocumentType::BankXlsx, "xlsx", MAX_STATEMENT_BYTES)),
        _ => Err(ApiError::unprocessable(
            "UNSUPPORTED_FILE_TYPE",
            "Format berkas tidak didukung. Unggah foto nota (JPG/PNG maks 10 MB) atau mutasi bank (CSV/XLSX maks 5 MB).",
        )),
    }
}

fn validated_mime_for_key(storage_key: &str) -> &'static str {
    match storage_key
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "csv" => "text/csv; charset=utf-8",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        _ => "application/octet-stream",
    }
}

fn sanitize_display_filename(raw: &str, fallback_ext: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let cleaned: String = base
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_' | ' '))
        .take(120)
        .collect();

    if cleaned.is_empty() {
        format!("dokumen.{fallback_ext}")
    } else {
        cleaned
    }
}
