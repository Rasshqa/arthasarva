use app::models::{ApprovalNotification, AuditLog, JournalEntry, NotificationStatus, PaymentBatch, PaymentBatchStatus};
use laravel::db::{self, col, values};
use laravel::model::update;
use laravel::storage;
use laravel::str;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

fn relative_path(url: &str) -> &str {
    url.find("/approvals/").map(|idx| &url[idx..]).unwrap_or(url)
}

#[laravel::test]
async fn autonomous_finance_tax_pull_and_one_click_hitl_settlement_e2e(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("uploads")?;
    let ws = str::uuid();

    // 1. Bootstrap isolated demo workspace
    let boot = app
        .post("/api/v1/demo/bootstrap")
        .header("x-workspace-id", ws.to_string())
        .await;
    boot.assert_created();

    // Verify 2 Sandbox Connectors + opening cash balances (Kas 5jt + Bank 12jt = 17jt)
    let ov_before = app
        .get(format!("/api/v1/workspaces/{ws}/finance-tax/overview"))
        .header("x-workspace-id", ws.to_string())
        .await;
    ov_before.assert_ok();
    let ov_json = ov_before.json();
    assert_eq!(ov_json["data"]["connections"].as_array().map(|v| v.len()), Some(2));

    // 2. Trigger autonomous SettleObligationsV1 workflow -> 202 Accepted
    let run_resp = app
        .post(format!("/api/v1/workspaces/{ws}/settlement-runs"))
        .header("x-workspace-id", ws.to_string())
        .json(json!({ "periodCode": "2026-12" }))
        .await;
    run_resp.assert_accepted();

    // Workflow syncs in tests up to run.wait_for and pauses strictly at HITL gate
    let ov_paused = app
        .get(format!("/api/v1/workspaces/{ws}/finance-tax/overview"))
        .header("x-workspace-id", ws.to_string())
        .await;
    ov_paused.assert_ok();
    let paused_data = &ov_paused.json()["data"];

    assert_eq!(paused_data["obligations"].as_array().map(|v| v.len()), Some(4));
    assert_eq!(paused_data["paymentBatches"].as_array().map(|v| v.len()), Some(1));
    assert_eq!(paused_data["notifications"].as_array().map(|v| v.len()), Some(1));

    let batch = &paused_data["paymentBatches"][0];
    let batch_id_str = batch["id"].as_str().expect("batch id");
    let batch_id = str::Uuid::parse_str(batch_id_str)?;
    assert_eq!(batch["status"], "PENDING_APPROVAL");
    assert_eq!(batch["preBalanceIdr"], 17_000_000);
    assert_eq!(batch["totalAmountIdr"], 4_650_000);
    assert_eq!(batch["postBalanceIdr"], 12_350_000);
    assert_eq!(batch["liquidityStatus"], "SUFFICIENT");

    let notification = &paused_data["notifications"][0];
    let notif_id_str = notification["id"].as_str().expect("notification id");
    let notif_id = str::Uuid::parse_str(notif_id_str)?;
    let signed_url = notification["signedVerifyUrl"].as_str().expect("signedVerifyUrl");
    assert_eq!(notification["status"], "UNREAD_PENDING");

    // Invariant: Zero permanent journal mutation before human 1-click approval
    let posted_before = JournalEntry::query()
        .filter(JournalEntry::workspace_id.eq(ws))
        .count()
        .await?;
    assert_eq!(posted_before, 1);

    // 3. Forged signed 1-click link must fail ValidateSignature with 403 and render ApprovalVerify INVALID_SIGNATURE
    app.get(format!("/approvals/one-click/{notif_id_str}?signature=invalid_sig"))
        .await
        .assert_status(403)
        .assert_inertia()
        .component("ApprovalVerify")
        .equals("linkState", "INVALID_SIGNATURE");

    // 4. Anti-Prefetch Invariant: GET on valid signed /approvals/one-click/{id} is strictly read-only
    let verify_path = relative_path(signed_url);
    assert!(verify_path.contains("signature="), "expected signed URL: {signed_url}");

    let get_page = app.get(verify_path).await;
    get_page.assert_ok();
    let mut csv_signed_url = String::new();
    let mut xml_signed_url = String::new();
    let mut tax_signed_url = String::new();
    get_page
        .assert_inertia()
        .component("ApprovalVerify")
        .equals("linkState", "VALID")
        .equals("checksumValid", true)
        .equals("notification.status", "UNREAD_PENDING")
        .equals("batch.status", "PENDING_APPROVAL")
        .has_count("obligations", 4)
        .satisfies("downloadUrls.csv", |u: String| {
            csv_signed_url = u;
            !csv_signed_url.is_empty()
        })
        .satisfies("downloadUrls.xml", |u: String| {
            xml_signed_url = u;
            !xml_signed_url.is_empty()
        })
        .satisfies("downloadUrls.taxJson", |u: String| {
            tax_signed_url = u;
            !tax_signed_url.is_empty()
        });

    let batch_after_get = PaymentBatch::find(batch_id).await?.expect("batch exists");
    let notif_after_get = ApprovalNotification::find(notif_id)
        .await?
        .expect("notification exists");
    assert_eq!(batch_after_get.status, PaymentBatchStatus::PendingApproval);
    assert_eq!(notif_after_get.status, NotificationStatus::UnreadPending);
    assert_eq!(
        JournalEntry::query()
            .filter(JournalEntry::workspace_id.eq(ws))
            .count()
            .await?,
        1
    );
    assert_eq!(
        AuditLog::query().filter(AuditLog::workspace_id.eq(ws)).count().await?,
        0
    );

    // 5. Out-of-band signed downloads work WITHOUT X-Workspace-ID header
    let csv_dl = app.get(relative_path(&csv_signed_url)).await;
    csv_dl.assert_ok();
    assert!(csv_dl.text().contains("820261200104521"));

    let xml_dl = app.get(relative_path(&xml_signed_url)).await;
    xml_dl.assert_ok();
    assert!(xml_dl.text().contains("pain.001.001.03"));

    let tax_dl = app.get(relative_path(&tax_signed_url)).await;
    tax_dl.assert_ok();
    assert!(tax_dl.text().contains("411121-100"));

    // Forged download signature must fail with 403
    app.get(format!(
        "/approvals/one-click/{notif_id_str}/download?format=csv&signature=bad"
    ))
    .await
    .assert_status(403);

    // 6. Execute permanent settlement strictly via signed POST with approver metadata
    let post_resp = app
        .post(verify_path)
        .header("accept", "application/json")
        .json(json!({
            "action": "VERIFY_AND_EXECUTE",
            "approverLabel": "Budi Santoso - Direktur Keuangan",
            "decisionNote": "Sesuai PO dan e-Billing DJP Desember 2026"
        }))
        .await;
    post_resp.assert_ok();
    let post_data = &post_resp.json()["data"];
    assert_eq!(post_data["batchStatus"], "EXECUTED");
    assert_eq!(post_data["notificationStatus"], "VERIFIED_EXECUTED");
    assert!(
        post_data["externalBankRef"]
            .as_str()
            .unwrap_or("")
            .starts_with("BANK-REF-")
    );
    assert_eq!(post_data["taxNtpnRefs"].as_array().map(|v| v.len()), Some(2));
    assert_eq!(post_data["approverLabel"], "Budi Santoso - Direktur Keuangan");
    assert_eq!(post_data["decisionNote"], "Sesuai PO dan e-Billing DJP Desember 2026");

    // 7. Verify permanent ledger posting + balanced entry + reduced cash balance + AuditLog + approver metadata
    let posted_entries = JournalEntry::query()
        .filter(JournalEntry::workspace_id.eq(ws))
        .get()
        .await?;
    assert_eq!(posted_entries.len(), 2);
    for entry in &posted_entries {
        assert_eq!(entry.total_debit_idr, entry.total_credit_idr);
    }

    let audit_count = AuditLog::query().filter(AuditLog::workspace_id.eq(ws)).count().await?;
    assert_eq!(audit_count, 1);

    let saved_approver: Option<String> = db::table("approval_notifications")
        .filter(col("id").eq(notif_id))
        .value("approver_label")
        .await?;
    let saved_note: Option<String> = db::table("approval_notifications")
        .filter(col("id").eq(notif_id))
        .value("decision_note")
        .await?;
    assert_eq!(saved_approver.as_deref(), Some("Budi Santoso - Direktur Keuangan"));
    assert_eq!(saved_note.as_deref(), Some("Sesuai PO dan e-Billing DJP Desember 2026"));

    let ov_after = app
        .get(format!("/api/v1/workspaces/{ws}/finance-tax/overview"))
        .header("x-workspace-id", ws.to_string())
        .await;
    ov_after.assert_ok();
    let after_json = &ov_after.json()["data"];
    let bank_row = after_json["cashBalances"]
        .as_array()
        .expect("cashBalances")
        .iter()
        .find(|row| row["accountCode"] == "1102")
        .expect("1102 Bank");
    assert_eq!(bank_row["balanceIdr"], 7_350_000);

    // 8. Subsequent GET on already-executed signed URL returns 200 Read-Only Receipt Mode (not 409)
    app.get(verify_path)
        .await
        .assert_ok()
        .assert_inertia()
        .component("ApprovalVerify")
        .equals("linkState", "VALID")
        .equals("notification.status", "VERIFIED_EXECUTED")
        .equals("notification.approverLabel", "Budi Santoso - Direktur Keuangan")
        .equals("notification.decisionNote", "Sesuai PO dan e-Billing DJP Desember 2026")
        .equals("batch.status", "EXECUTED")
        .has("batch.externalBankRef")
        .has_count("taxNtpnRefs", 2);

    // 9. Repeating POST on already-decided signed URL or in-app endpoint returns 409 ALREADY_DECIDED
    let repeat_signed = app
        .post(verify_path)
        .header("accept", "application/json")
        .json(json!({ "action": "VERIFY_AND_EXECUTE" }))
        .await;
    repeat_signed.assert_status(409);
    assert_eq!(repeat_signed.json()["error"]["code"], "ALREADY_DECIDED");

    let repeat_api = app
        .post(format!("/api/v1/workspaces/{ws}/notifications/{notif_id_str}/verify"))
        .header("x-workspace-id", ws.to_string())
        .header("idempotency-key", "repeat-click-02")
        .json(json!({ "action": "VERIFY_AND_EXECUTE" }))
        .await;
    repeat_api.assert_status(409);
    assert_eq!(repeat_api.json()["error"]["code"], "ALREADY_DECIDED");

    Ok(())
}

#[laravel::test]
async fn expired_signed_one_click_link_renders_expired_approval_verify(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("uploads")?;
    let ws = str::uuid();

    app.post("/api/v1/demo/bootstrap")
        .header("x-workspace-id", ws.to_string())
        .await
        .assert_created();

    app.post(format!("/api/v1/workspaces/{ws}/settlement-runs"))
        .header("x-workspace-id", ws.to_string())
        .json(json!({ "periodCode": "2026-12" }))
        .await
        .assert_accepted();

    let ov = app
        .get(format!("/api/v1/workspaces/{ws}/finance-tax/overview"))
        .header("x-workspace-id", ws.to_string())
        .await;
    ov.assert_ok();
    let signed_url = ov.json()["data"]["notifications"][0]["signedVerifyUrl"]
        .as_str()
        .expect("signedVerifyUrl")
        .to_owned();
    let batch_id = str::Uuid::parse_str(ov.json()["data"]["paymentBatches"][0]["id"].as_str().expect("batch id"))?;
    let verify_path = relative_path(&signed_url);

    // Advance clock past the 24-hour expiration window
    app.travel(25.hours());

    app.get(verify_path)
        .await
        .assert_status(403)
        .assert_inertia()
        .component("ApprovalVerify")
        .equals("linkState", "EXPIRED");

    app.post(verify_path)
        .header("accept", "application/json")
        .json(json!({ "action": "VERIFY_AND_EXECUTE" }))
        .await
        .assert_status(403);

    let batch = PaymentBatch::find(batch_id).await?.expect("batch exists");
    assert_eq!(batch.status, PaymentBatchStatus::PendingApproval);
    assert_eq!(
        JournalEntry::query()
            .filter(JournalEntry::workspace_id.eq(ws))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn settlement_rejects_tampered_batch_payload(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("uploads")?;
    let ws = str::uuid();

    app.post("/api/v1/demo/bootstrap")
        .header("x-workspace-id", ws.to_string())
        .await
        .assert_created();

    app.post(format!("/api/v1/workspaces/{ws}/settlement-runs"))
        .header("x-workspace-id", ws.to_string())
        .json(json!({ "periodCode": "2026-12" }))
        .await
        .assert_accepted();

    let ov = app
        .get(format!("/api/v1/workspaces/{ws}/finance-tax/overview"))
        .header("x-workspace-id", ws.to_string())
        .await;
    ov.assert_ok();
    let batch_id_str = ov.json()["data"]["paymentBatches"][0]["id"]
        .as_str()
        .expect("batch id")
        .to_owned();
    let notif_id_str = ov.json()["data"]["notifications"][0]["id"]
        .as_str()
        .expect("notif id")
        .to_owned();
    let signed_url = ov.json()["data"]["notifications"][0]["signedVerifyUrl"]
        .as_str()
        .expect("signedVerifyUrl")
        .to_owned();
    let batch_id = str::Uuid::parse_str(&batch_id_str)?;

    // Simulate tampering of prepared CSV file prior to execution
    let mut batch = PaymentBatch::find(batch_id).await?.expect("batch exists");
    let tampered = batch.csv_payload.replace("2250000", "9999999");
    update!(batch { csv_payload: tampered }).await?;

    // GET still renders 200 OK with checksumValid = false so reviewer sees the security warning
    app.get(relative_path(&signed_url))
        .await
        .assert_ok()
        .assert_inertia()
        .component("ApprovalVerify")
        .equals("linkState", "VALID")
        .equals("checksumValid", false);

    // POST via signed link returns 409 BUNDLE_CHECKSUM_MISMATCH and keeps/reverts batch to PENDING_APPROVAL
    let signed_err = app
        .post(relative_path(&signed_url))
        .header("accept", "application/json")
        .json(json!({ "action": "VERIFY_AND_EXECUTE" }))
        .await;
    signed_err.assert_status(409);
    assert_eq!(signed_err.json()["error"]["code"], "BUNDLE_CHECKSUM_MISMATCH");

    let batch_after = PaymentBatch::find(batch_id).await?.expect("batch exists");
    assert_eq!(batch_after.status, PaymentBatchStatus::PendingApproval);

    let err_resp = app
        .post(format!("/api/v1/workspaces/{ws}/notifications/{notif_id_str}/verify"))
        .header("x-workspace-id", ws.to_string())
        .header("idempotency-key", "tamper-verify-01")
        .json(json!({ "action": "VERIFY_AND_EXECUTE" }))
        .await;

    err_resp.assert_status(409);
    assert_eq!(err_resp.json()["error"]["code"], "BUNDLE_CHECKSUM_MISMATCH");
    assert_eq!(
        JournalEntry::query()
            .filter(JournalEntry::workspace_id.eq(ws))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn two_phase_lock_blocks_executing_batch_and_persists_in_app_approver_metadata(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("uploads")?;
    let ws = str::uuid();

    app.post("/api/v1/demo/bootstrap")
        .header("x-workspace-id", ws.to_string())
        .await
        .assert_created();

    app.post(format!("/api/v1/workspaces/{ws}/settlement-runs"))
        .header("x-workspace-id", ws.to_string())
        .json(json!({ "periodCode": "2026-12" }))
        .await
        .assert_accepted();

    let ov = app
        .get(format!("/api/v1/workspaces/{ws}/finance-tax/overview"))
        .header("x-workspace-id", ws.to_string())
        .await;
    ov.assert_ok();
    let batch_id = str::Uuid::parse_str(ov.json()["data"]["paymentBatches"][0]["id"].as_str().expect("batch id"))?;
    let notif_id_str = ov.json()["data"]["notifications"][0]["id"]
        .as_str()
        .expect("notif id")
        .to_owned();

    // Simulate another worker holding the Phase 1 EXECUTING lock
    db::table("payment_batches")
        .filter(col("id").eq(batch_id))
        .update(values! { status: "EXECUTING" })
        .await?;

    let conflict_resp = app
        .post(format!("/api/v1/workspaces/{ws}/notifications/{notif_id_str}/verify"))
        .header("x-workspace-id", ws.to_string())
        .header("idempotency-key", "concurrent-lock-01")
        .json(json!({ "action": "VERIFY_AND_EXECUTE" }))
        .await;
    conflict_resp.assert_status(409);
    assert_eq!(
        JournalEntry::query()
            .filter(JournalEntry::workspace_id.eq(ws))
            .count()
            .await?,
        1
    );

    // Release lock back to PENDING_APPROVAL and verify in-app execution with approver metadata
    db::table("payment_batches")
        .filter(col("id").eq(batch_id))
        .update(values! { status: "PENDING_APPROVAL" })
        .await?;

    let ok_resp = app
        .post(format!("/api/v1/workspaces/{ws}/notifications/{notif_id_str}/verify"))
        .header("x-workspace-id", ws.to_string())
        .header("idempotency-key", "in-app-meta-01")
        .json(json!({
            "action": "VERIFY_AND_EXECUTE",
            "approverLabel": "Siti Rahma - Akuntan Senior",
            "decisionNote": "Verifikasi in-app selesai"
        }))
        .await;
    ok_resp.assert_ok();
    assert_eq!(ok_resp.json()["data"]["batchStatus"], "EXECUTED");
    assert_eq!(ok_resp.json()["data"]["approverLabel"], "Siti Rahma - Akuntan Senior");
    assert_eq!(ok_resp.json()["data"]["decisionNote"], "Verifikasi in-app selesai");

    let ov_after = app
        .get(format!("/api/v1/workspaces/{ws}/finance-tax/overview"))
        .header("x-workspace-id", ws.to_string())
        .await;
    ov_after.assert_ok();
    let notif_after = &ov_after.json()["data"]["notifications"][0];
    assert_eq!(notif_after["approverLabel"], "Siti Rahma - Akuntan Senior");
    assert_eq!(notif_after["decisionNote"], "Verifikasi in-app selesai");

    Ok(())
}
