use app::actions::demo::{GOLDEN_RECEIPTS, build_synthetic_receipt_png};
use app::http::api::sha256_hex;
use app::models::JournalEntry;
use app::services::gemini_ocr;
use laravel::storage;
use laravel::str;
use laravel::testing::prelude::*;

#[laravel::test]
async fn full_agentic_reconciliation_hitl_period_close_and_sak_emkm_e2e(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("uploads")?;
    let ws = str::uuid();

    // 1. Bootstrap demo workspace
    let boot = app
        .post("/api/v1/demo/bootstrap")
        .header("x-workspace-id", ws.to_string())
        .await;
    boot.assert_created();
    let period_id = boot.json()["data"]["periodId"].as_str().expect("periodId").to_owned();

    // 2. Start durable ReconcilePeriodV1 workflow
    let run_resp = app
        .post(format!("/api/v1/workspaces/{ws}/agent-runs"))
        .header("x-workspace-id", ws.to_string())
        .json(json!({ "periodCode": "2026-12" }))
        .await;
    run_resp.assert_accepted();
    let run_id = run_resp.json()["data"]["runId"].as_str().expect("runId").to_owned();

    // Verify 5 real tool steps persisted and workflow suspended at AWAITING_HUMAN
    let trace = app
        .get(format!("/api/v1/workspaces/{ws}/agent-runs/{run_id}"))
        .header("x-workspace-id", ws.to_string())
        .await;
    trace
        .assert_ok()
        .assert_json_path("data.run.status", "AWAITING_HUMAN")
        .assert_json_count_at("data.steps", 5);

    // Structural HITL invariant: only the 1 opening balance entry exists before human approval
    let posted_before = JournalEntry::query()
        .filter(JournalEntry::workspace_id.eq(ws))
        .count()
        .await?;
    assert_eq!(posted_before, 1);

    // 3. Period close must be blocked while proposals are pending
    app.post(format!("/api/v1/workspaces/{ws}/periods/{period_id}/close"))
        .header("x-workspace-id", ws.to_string())
        .header("idempotency-key", "close-early-01")
        .json(json!({ "confirmZeroPending": true }))
        .await
        .assert_unprocessable()
        .assert_json_path("error.code", "PENDING_PROPOSALS_EXIST");

    // 4. Fetch risk-ranked proposals
    let props_resp = app
        .get(format!("/api/v1/workspaces/{ws}/proposals?status=PENDING_REVIEW"))
        .header("x-workspace-id", ws.to_string())
        .await;
    props_resp.assert_ok();
    let proposals = props_resp.json()["data"].as_array().expect("proposals array").clone();
    assert!(proposals.len() >= 5, "expected at least 5 staged proposals");
    assert_eq!(proposals[0]["riskLevel"], "HIGH");

    // Verify unbalanced EDIT_AND_APPROVE is rejected by Rust i64 validator
    let first_id = proposals[0]["id"].as_str().unwrap();
    app.post(format!("/api/v1/workspaces/{ws}/proposals/{first_id}/decision"))
        .header("x-workspace-id", ws.to_string())
        .header("idempotency-key", "bad-edit-01")
        .json(json!({
            "action": "EDIT_AND_APPROVE",
            "editedLines": [
                { "accountCode": "5101", "debitIdr": 450000, "creditIdr": 0 },
                { "accountCode": "1102", "debitIdr": 0, "creditIdr": 540000 }
            ]
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("error.code", "INVALID_JOURNAL_ENTRY");

    // 5. Decide every proposal (Reject duplicate, Edit+Approve transposition, Approve others)
    let mut approved_count = 0usize;
    for (idx, prop) in proposals.iter().enumerate() {
        let prop_id = prop["id"].as_str().unwrap();
        let prop_type = prop["proposalType"].as_str().unwrap();
        let idem_key = format!("decide-{idx}-{prop_id}");

        if prop_type == "DUPLICATE_FLAG" {
            app.post(format!("/api/v1/workspaces/{ws}/proposals/{prop_id}/decision"))
                .header("x-workspace-id", ws.to_string())
                .header("idempotency-key", &idem_key)
                .json(json!({ "action": "REJECT", "reason": "Nota duplikat terverifikasi" }))
                .await
                .assert_ok()
                .assert_json_path("data.proposalStatus", "REJECTED");
        } else if prop_type == "CORRECTION" {
            let first = app
                .post(format!("/api/v1/workspaces/{ws}/proposals/{prop_id}/decision"))
                .header("x-workspace-id", ws.to_string())
                .header("idempotency-key", &idem_key)
                .json(json!({
                    "action": "EDIT_AND_APPROVE",
                    "editedLines": [
                        { "accountCode": "5101", "debitIdr": 540000, "creditIdr": 0 },
                        { "accountCode": "1102", "debitIdr": 0, "creditIdr": 540000 }
                    ]
                }))
                .await;
            first
                .assert_ok()
                .assert_json_path("data.proposalStatus", "EDITED_APPROVED")
                .assert_json_path("data.replayed", false);

            // Re-sending same Idempotency-Key replays cleanly without double-posting
            app.post(format!("/api/v1/workspaces/{ws}/proposals/{prop_id}/decision"))
                .header("x-workspace-id", ws.to_string())
                .header("idempotency-key", &idem_key)
                .json(json!({ "action": "APPROVE" }))
                .await
                .assert_ok()
                .assert_json_path("data.replayed", true);

            approved_count += 1;
        } else {
            app.post(format!("/api/v1/workspaces/{ws}/proposals/{prop_id}/decision"))
                .header("x-workspace-id", ws.to_string())
                .header("idempotency-key", &idem_key)
                .json(json!({ "action": "APPROVE" }))
                .await
                .assert_ok()
                .assert_json_path("data.proposalStatus", "APPROVED");
            approved_count += 1;
        }
    }

    // Verify durable workflow resumed and finalized to COMPLETED (step 6)
    app.get(format!("/api/v1/workspaces/{ws}/agent-runs/{run_id}"))
        .header("x-workspace-id", ws.to_string())
        .await
        .assert_ok()
        .assert_json_path("data.run.status", "COMPLETED")
        .assert_json_count_at("data.steps", 6);

    // 6. Close accounting period (HITL Gate #2)
    app.post(format!("/api/v1/workspaces/{ws}/periods/{period_id}/close"))
        .header("x-workspace-id", ws.to_string())
        .header("idempotency-key", "close-final-01")
        .json(json!({ "confirmZeroPending": true }))
        .await
        .assert_ok()
        .assert_json_path("data.periodStatus", "CLOSED");

    // 7. Fetch 3-component SAK EMKM report
    let report = app
        .get(format!("/api/v1/workspaces/{ws}/reports/sak-emkm?periodCode=2026-12"))
        .header("x-workspace-id", ws.to_string())
        .await;
    report
        .assert_ok()
        .assert_json_path("data.isBalanced", true)
        .assert_json_path("data.periodStatus", "CLOSED")
        .assert_json_path(
            "data.calkSummary.accountingStandard",
            "SAK EMKM (Ikatan Akuntan Indonesia)",
        );

    let body = report.json();
    assert_eq!(
        body["data"]["balanceSheet"]["totalAssetsIdr"],
        body["data"]["balanceSheet"]["totalLiabilitiesAndEquityIdr"]
    );
    assert_eq!(
        body["data"]["journalEntries"].as_array().unwrap().len(),
        1 + approved_count
    );

    // Verify immutable audit logs recorded every decision + period close
    let audits = app
        .get(format!("/api/v1/workspaces/{ws}/audit-logs"))
        .header("x-workspace-id", ws.to_string())
        .await;
    audits.assert_ok();
    assert_eq!(audits.json()["data"].as_array().unwrap().len(), proposals.len() + 1);

    Ok(())
}

#[laravel::test]
async fn golden_receipts_pass_10_consecutive_deterministic_ocr_runs(_app: Application) -> laravel::Result<()> {
    for fixture in GOLDEN_RECEIPTS {
        let bytes = build_synthetic_receipt_png(fixture.seed_byte);
        let hash = sha256_hex(&bytes);

        let first = gemini_ocr::extract_receipt(&hash, &bytes, "image/png", fixture.filename).await?;
        assert_eq!(first.amount_idr, fixture.amount_idr);
        assert_eq!(first.vendor, fixture.vendor);

        for _ in 0..9 {
            let next = gemini_ocr::extract_receipt(&hash, &bytes, "image/png", fixture.filename).await?;
            assert_eq!(next.amount_idr, first.amount_idr);
            assert_eq!(next.vendor, first.vendor);
            assert_eq!(next.tx_date, first.tx_date);
            assert_eq!(next.confidence_score, first.confidence_score);
        }
    }

    Ok(())
}
