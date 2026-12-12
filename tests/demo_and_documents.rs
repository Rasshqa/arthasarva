use app::actions::demo::{build_synthetic_receipt_png, cleanup_expired_demo_workspaces};
use app::models::{Account, JournalEntry, SourceDocument, Workspace};
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::str;
use laravel::testing::prelude::*;

#[laravel::test]
async fn rejects_missing_or_invalid_workspace_header(app: Application) {
    app.post("/api/v1/demo/bootstrap")
        .await
        .assert_bad_request()
        .assert_json_path("error.code", "MISSING_WORKSPACE_HEADER");

    app.post("/api/v1/demo/bootstrap")
        .header("x-workspace-id", "not-a-valid-uuid")
        .await
        .assert_bad_request()
        .assert_json_path("error.code", "INVALID_WORKSPACE_HEADER");
}

#[laravel::test]
async fn demo_bootstrap_is_idempotent_and_isolated_per_workspace(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("uploads")?;

    let ws_a = str::uuid();
    let ws_b = str::uuid();

    app.post("/api/v1/demo/bootstrap")
        .header("x-workspace-id", ws_a.to_string())
        .await
        .assert_created()
        .assert_json_path("data.workspaceId", ws_a.to_string())
        .assert_json_path("data.isDemo", true)
        .assert_json_path("data.periodCode", "2026-12")
        .assert_json_path("data.documentsCount", 5);

    app.post("/api/v1/demo/bootstrap")
        .header("x-workspace-id", ws_a.to_string())
        .await
        .assert_ok()
        .assert_json_path("data.workspaceId", ws_a.to_string())
        .assert_json_path("data.documentsCount", 5);

    app.post("/api/v1/demo/bootstrap")
        .header("x-workspace-id", ws_b.to_string())
        .await
        .assert_created();

    let coa_count = Account::query().filter(Account::workspace_id.eq(ws_a)).count().await?;
    assert_eq!(coa_count, 16);

    let opening_entries = JournalEntry::query()
        .filter(JournalEntry::workspace_id.eq(ws_a))
        .count()
        .await?;
    assert_eq!(opening_entries, 1);

    // Cross-workspace access must be blocked
    app.get(format!("/api/v1/workspaces/{ws_a}/documents"))
        .header("x-workspace-id", ws_b.to_string())
        .await
        .assert_forbidden()
        .assert_json_path("error.code", "WORKSPACE_MISMATCH");

    Ok(())
}

#[laravel::test]
async fn upload_dedup_streaming_and_isolated_demo_reset(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("uploads")?;

    let ws_a = str::uuid();
    let ws_b = str::uuid();

    app.post("/api/v1/demo/bootstrap")
        .header("x-workspace-id", ws_a.to_string())
        .await
        .assert_created();
    app.post("/api/v1/demo/bootstrap")
        .header("x-workspace-id", ws_b.to_string())
        .await
        .assert_created();

    let png_bytes = build_synthetic_receipt_png(99);

    let upload_resp = app
        .post(format!("/api/v1/workspaces/{ws_a}/documents"))
        .header("x-workspace-id", ws_a.to_string())
        .attach("file", Attachment::from_data(png_bytes.clone(), "nota-tambahan.png"))
        .await;
    upload_resp
        .assert_accepted()
        .assert_json_path("data.docType", "RECEIPT_IMAGE")
        .assert_json_path("data.status", "UPLOADED");

    let doc_id = upload_resp.json()["data"]["documentId"]
        .as_str()
        .expect("documentId string")
        .to_owned();

    // Exact same bytes in same workspace returns duplicateOfId
    app.post(format!("/api/v1/workspaces/{ws_a}/documents"))
        .header("x-workspace-id", ws_a.to_string())
        .attach("file", Attachment::from_data(png_bytes.clone(), "nota-salinan.png"))
        .await
        .assert_accepted()
        .assert_json_path("data.duplicateOfId", doc_id.clone());

    // Unsupported file type returns 422
    app.post(format!("/api/v1/workspaces/{ws_a}/documents"))
        .header("x-workspace-id", ws_a.to_string())
        .attach("file", Attachment::from_data(b"not allowed".to_vec(), "script.exe"))
        .await
        .assert_unprocessable()
        .assert_json_path("error.code", "UNSUPPORTED_FILE_TYPE");

    // Stream file back with validated MIME and nosniff
    let file_resp = app
        .get(format!("/api/v1/workspaces/{ws_a}/documents/{doc_id}/file"))
        .header("x-workspace-id", ws_a.to_string())
        .await;
    file_resp
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("x-content-type-options", "nosniff");

    // Workspace B cannot stream Workspace A's document
    app.get(format!("/api/v1/workspaces/{ws_a}/documents/{doc_id}/file"))
        .header("x-workspace-id", ws_b.to_string())
        .await
        .assert_forbidden();

    // Reset Workspace A restores 5 golden docs and leaves Workspace B untouched
    app.post("/api/v1/demo/reset")
        .header("x-workspace-id", ws_a.to_string())
        .await
        .assert_ok()
        .assert_json_path("data.documentsCount", 5);

    let docs_a = SourceDocument::query()
        .filter(SourceDocument::workspace_id.eq(ws_a))
        .count()
        .await?;
    let docs_b = SourceDocument::query()
        .filter(SourceDocument::workspace_id.eq(ws_b))
        .count()
        .await?;
    assert_eq!(docs_a, 5);
    assert_eq!(docs_b, 5);
    disk.assert_missing(&format!("{ws_a}/{doc_id}.png")).await;

    Ok(())
}

#[laravel::test]
async fn hourly_cleanup_prunes_expired_demo_workspaces_and_files(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("uploads")?;

    let ws_old = str::uuid();
    app.post("/api/v1/demo/bootstrap")
        .header("x-workspace-id", ws_old.to_string())
        .await
        .assert_created();

    let old_doc = SourceDocument::query()
        .filter(SourceDocument::workspace_id.eq(ws_old))
        .first()
        .await?
        .expect("seeded doc");
    disk.assert_exists(&old_doc.storage_key).await;

    app.travel(25.hours());

    let ws_fresh = str::uuid();
    app.post("/api/v1/demo/bootstrap")
        .header("x-workspace-id", ws_fresh.to_string())
        .await
        .assert_created();

    let removed = cleanup_expired_demo_workspaces().await?;
    assert_eq!(removed, 1);
    assert!(Workspace::find(ws_old).await?.is_none());
    assert!(Workspace::find(ws_fresh).await?.is_some());
    disk.assert_missing(&old_doc.storage_key).await;

    Ok(())
}
