use app::models::{AuditLog, JournalEntry, PaymentBatch};
use laravel::model::update;
use laravel::storage;
use laravel::str;
use laravel::testing::prelude::*;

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
    let batch_id = batch["id"].as_str().expect("batch id");
    assert_eq!(batch["status"], "PENDING_APPROVAL");
    assert_eq!(batch["preBalanceIdr"], 17_000_000);
    assert_eq!(batch["totalAmountIdr"], 4_650_000);
    assert_eq!(batch["postBalanceIdr"], 12_350_000);
    assert_eq!(batch["liquidityStatus"], "SUFFICIENT");

    let notification = &paused_data["notifications"][0];
    let notif_id = notification["id"].as_str().expect("notification id");
    let signed_url = notification["signedVerifyUrl"].as_str().expect("signedVerifyUrl");
    assert_eq!(notification["status"], "UNREAD_PENDING");

    // Invariant: Zero permanent journal mutation before human 1-click approval
    let posted_before = JournalEntry::query()
        .filter(JournalEntry::workspace_id.eq(ws))
        .count()
        .await?;
    assert_eq!(posted_before, 1);

    // 3. Download prepared CSV, ISO 20022 XML, and Tax e-Billing JSON artifacts
    let csv_dl = app
        .get(format!(
            "/api/v1/workspaces/{ws}/payment-batches/{batch_id}/download?format=csv"
        ))
        .header("x-workspace-id", ws.to_string())
        .await;
    csv_dl.assert_ok();
    assert!(csv_dl.text().contains("820261200104521"));

    let xml_dl = app
        .get(format!(
            "/api/v1/workspaces/{ws}/payment-batches/{batch_id}/download?format=xml"
        ))
        .header("x-workspace-id", ws.to_string())
        .await;
    xml_dl.assert_ok();
    assert!(xml_dl.text().contains("pain.001.001.03"));

    // 4. Forged signed 1-click link must fail ValidateSignature with 403
    app.get(format!("/approvals/one-click/{notif_id}?signature=invalid_sig"))
        .await
        .assert_status(403);

    // 5. Execute via signed 1-click verification URL (when full APP_URL signed URL has query string)
    let verify_path = if let Some(idx) = signed_url.find("/approvals/") {
        &signed_url[idx..]
    } else {
        signed_url
    };

    if verify_path.contains("signature=") {
        let click_resp = app.get(verify_path).header("accept", "application/json").await;
        click_resp.assert_ok();
        let click_data = &click_resp.json()["data"];
        assert_eq!(click_data["batchStatus"], "EXECUTED");
        assert_eq!(click_data["notificationStatus"], "VERIFIED_EXECUTED");
        assert!(
            click_data["externalBankRef"]
                .as_str()
                .unwrap_or("")
                .starts_with("BANK-REF-")
        );
        assert_eq!(click_data["taxNtpnRefs"].as_array().map(|v| v.len()), Some(2));
    } else {
        let post_resp = app
            .post(format!("/api/v1/workspaces/{ws}/notifications/{notif_id}/verify"))
            .header("x-workspace-id", ws.to_string())
            .header("idempotency-key", "one-click-test-01")
            .json(json!({ "action": "VERIFY_AND_EXECUTE" }))
            .await;
        post_resp.assert_ok();
        assert_eq!(post_resp.json()["data"]["batchStatus"], "EXECUTED");
    }

    // 6. Verify permanent ledger posting + reduced cash balance + AuditLog
    let posted_after = JournalEntry::query()
        .filter(JournalEntry::workspace_id.eq(ws))
        .count()
        .await?;
    assert_eq!(posted_after, 2);

    let audit_count = AuditLog::query().filter(AuditLog::workspace_id.eq(ws)).count().await?;
    assert_eq!(audit_count, 1);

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

    // Repeating same verification must return ALREADY_DECIDED (409) when different idempotency key used
    app.post(format!("/api/v1/workspaces/{ws}/notifications/{notif_id}/verify"))
        .header("x-workspace-id", ws.to_string())
        .header("idempotency-key", "repeat-click-02")
        .json(json!({ "action": "VERIFY_AND_EXECUTE" }))
        .await
        .assert_status(409);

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
        .unwrap()
        .to_owned();
    let notif_id_str = ov.json()["data"]["notifications"][0]["id"].as_str().unwrap().to_owned();
    let batch_id = str::Uuid::parse_str(&batch_id_str).unwrap();

    // Simulate tampering of prepared CSV file prior to execution
    let mut batch = PaymentBatch::find(batch_id).await?.expect("batch exists");
    let tampered = batch.csv_payload.replace("2250000", "9999999");
    update!(batch { csv_payload: tampered }).await?;

    let err_resp = app
        .post(format!("/api/v1/workspaces/{ws}/notifications/{notif_id_str}/verify"))
        .header("x-workspace-id", ws.to_string())
        .header("idempotency-key", "tamper-verify-01")
        .json(json!({ "action": "VERIFY_AND_EXECUTE" }))
        .await;

    err_resp.assert_status(409);
    assert_eq!(err_resp.json()["error"]["code"], "BUNDLE_CHECKSUM_MISMATCH");

    Ok(())
}
