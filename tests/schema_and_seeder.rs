use std::collections::BTreeMap;

use app::models::{
    Account, AccountCategory, AccountingPeriod, AgentRun, AgentRunStatus, AgentRunStep, AgentStepStatus, AuditAction,
    AuditLog, BankTransaction, DocumentStatus, DocumentType, JournalEntry, JournalLine, JournalProposal, MatchStatus,
    NormalBalance, PeriodStatus, ProposalStatus, ProposalType, RiskLevel, SourceDocument, TransactionDirection, User,
    Workspace, WorkspaceMembership, WorkspaceRole,
};
use app::seeders::{self, GOLDEN_TEMPLATE_DEMO_TOKEN, SAK_EMKM_COA};
use laravel::db;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::civil::Date;

fn sample_date() -> Date {
    Date::new(2026, 12, 11).expect("valid calendar date")
}

#[laravel::test]
async fn all_12_domain_tables_and_workflow_tables_exist_with_bigint_monetary_columns(
    _app: Application,
) -> laravel::Result<()> {
    let expected_tables = [
        "workspaces",
        "workspace_memberships",
        "accounting_periods",
        "accounts",
        "source_documents",
        "bank_transactions",
        "agent_runs",
        "agent_run_steps",
        "journal_proposals",
        "journal_entries",
        "journal_lines",
        "audit_logs",
        "workflow_runs",
        "workflow_steps",
        "workflow_waits",
        "workflow_resumes",
        "workflow_attributes",
    ];

    for table_name in expected_tables {
        let count = db::query!(
            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = 'public' AND table_name = {table_name}"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);

        assert_eq!(count, 1, "expected table `{table_name}` to exist");
    }

    let monetary_columns = [
        ("bank_transactions", "amount_idr"),
        ("journal_entries", "total_debit_idr"),
        ("journal_entries", "total_credit_idr"),
        ("journal_lines", "debit_idr"),
        ("journal_lines", "credit_idr"),
    ];

    for (table_name, column_name) in monetary_columns {
        let data_type = db::query!(
            "SELECT data_type FROM information_schema.columns WHERE table_schema = 'public' AND table_name = {table_name} AND column_name = {column_name}"
        )
        .scalar::<String>()
        .await?;

        assert_eq!(
            data_type.as_deref(),
            Some("bigint"),
            "monetary column `{table_name}.{column_name}` must be BIGINT"
        );
    }

    let float_count = db::query!(
        "SELECT COUNT(*) FROM information_schema.columns
         WHERE table_schema = 'public'
           AND table_name IN (
               'workspaces', 'workspace_memberships', 'accounting_periods', 'accounts',
               'source_documents', 'bank_transactions', 'agent_runs', 'agent_run_steps',
               'journal_proposals', 'journal_entries', 'journal_lines', 'audit_logs'
           )
           AND data_type IN ('real', 'double precision')"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    assert_eq!(float_count, 0, "domain tables must not contain floating-point columns");

    let domain_uuid_tables = [
        "workspaces",
        "workspace_memberships",
        "accounting_periods",
        "accounts",
        "source_documents",
        "bank_transactions",
        "agent_runs",
        "agent_run_steps",
        "journal_proposals",
        "journal_entries",
        "journal_lines",
        "audit_logs",
    ];

    for table_name in domain_uuid_tables {
        let pk_type = db::query!(
            "SELECT data_type FROM information_schema.columns WHERE table_schema = 'public' AND table_name = {table_name} AND column_name = 'id'"
        )
        .scalar::<String>()
        .await?;

        assert_eq!(
            pk_type.as_deref(),
            Some("uuid"),
            "domain table `{table_name}.id` must be UUID"
        );
    }

    let user_fk_columns = [
        ("users", "id"),
        ("workspace_memberships", "user_id"),
        ("accounting_periods", "closed_by"),
        ("journal_proposals", "reviewed_by"),
        ("journal_entries", "approved_by"),
        ("audit_logs", "actor_id"),
    ];

    for (table_name, column_name) in user_fk_columns {
        let data_type = db::query!(
            "SELECT data_type FROM information_schema.columns WHERE table_schema = 'public' AND table_name = {table_name} AND column_name = {column_name}"
        )
        .scalar::<String>()
        .await?;

        assert_eq!(
            data_type.as_deref(),
            Some("bigint"),
            "user key column `{table_name}.{column_name}` must be BIGINT"
        );
    }

    Ok(())
}

#[laravel::test]
async fn sak_emkm_coa_seeder_is_idempotent_and_isolated_per_workspace(app: Application) -> laravel::Result<()> {
    assert!((12..=15).contains(&SAK_EMKM_COA.len()));

    let workspace_a = create!(Workspace {
        name: "Toko Kue Nusantara A",
        is_demo: true,
    })
    .await?;
    let workspace_b = create!(Workspace {
        name: "Toko Kopi Nusantara B",
        is_demo: true,
    })
    .await?;

    let seeded_first = seeders::seed_coa_for_workspace(workspace_a.id).await?;
    assert_eq!(seeded_first, SAK_EMKM_COA.len());

    let first_ids: BTreeMap<String, Uuid> = Account::query()
        .filter(Account::workspace_id.eq(workspace_a.id))
        .get()
        .await?
        .into_iter()
        .map(|account| (account.code, account.id))
        .collect();

    assert_eq!(first_ids.len(), SAK_EMKM_COA.len());

    let seeded_second = seeders::seed_coa_for_workspace(workspace_a.id).await?;
    assert_eq!(seeded_second, SAK_EMKM_COA.len());

    let accounts_a = Account::query()
        .filter(Account::workspace_id.eq(workspace_a.id))
        .order_by(Account::code.asc())
        .get()
        .await?;

    assert_eq!(accounts_a.len(), SAK_EMKM_COA.len());
    for account in &accounts_a {
        assert_eq!(first_ids.get(&account.code), Some(&account.id));
    }

    for category in [
        AccountCategory::Asset,
        AccountCategory::Liability,
        AccountCategory::Equity,
        AccountCategory::Revenue,
        AccountCategory::Expense,
    ] {
        assert!(
            accounts_a.iter().any(|account| account.category == category),
            "CoA must include category {category:?}"
        );
    }

    seeders::seed_coa_for_workspace(workspace_b.id).await?;
    let count_b = Account::query()
        .filter(Account::workspace_id.eq(workspace_b.id))
        .count()
        .await?;
    assert_eq!(count_b, SAK_EMKM_COA.len() as u64);

    app.seed(seeders::sak_emkm_coa).await;
    app.seed(seeders::sak_emkm_coa).await;

    let template = Workspace::query()
        .filter(Workspace::demo_token.eq(GOLDEN_TEMPLATE_DEMO_TOKEN))
        .first()
        .await?
        .expect("golden template workspace should exist");
    let template_accounts = Account::query()
        .filter(Account::workspace_id.eq(template.id))
        .count()
        .await?;
    assert_eq!(template_accounts, SAK_EMKM_COA.len() as u64);

    Ok(())
}

#[laravel::test]
async fn rejects_duplicate_sha256_period_code_and_account_code_within_workspace(
    _app: Application,
) -> laravel::Result<()> {
    let workspace_a = create!(Workspace {
        name: "UMKM Satu",
        is_demo: true,
    })
    .await?;
    let workspace_b = create!(Workspace {
        name: "UMKM Dua",
        is_demo: true,
    })
    .await?;

    let sha256 = "a".repeat(64);
    create!(SourceDocument {
        workspace_id: workspace_a.id,
        doc_type: DocumentType::ReceiptImage,
        storage_key: "uploads/a/nota-1.jpg",
        sha256_hash: sha256.clone(),
    })
    .await?;

    let dup_same_ws = create!(SourceDocument {
        workspace_id: workspace_a.id,
        doc_type: DocumentType::ReceiptImage,
        storage_key: "uploads/a/nota-1-copy.jpg",
        sha256_hash: sha256.clone(),
    })
    .await;
    assert!(dup_same_ws.is_err(), "duplicate (workspace_id, sha256_hash) must fail");

    let same_hash_other_ws = create!(SourceDocument {
        workspace_id: workspace_b.id,
        doc_type: DocumentType::ReceiptImage,
        storage_key: "uploads/b/nota-1.jpg",
        sha256_hash: sha256,
    })
    .await;
    assert!(
        same_hash_other_ws.is_ok(),
        "different workspace may store same file hash"
    );

    create!(AccountingPeriod {
        workspace_id: workspace_a.id,
        period_code: "2026-12",
    })
    .await?;
    let dup_period = create!(AccountingPeriod {
        workspace_id: workspace_a.id,
        period_code: "2026-12",
    })
    .await;
    assert!(dup_period.is_err(), "duplicate (workspace_id, period_code) must fail");

    create!(Account {
        workspace_id: workspace_a.id,
        code: "1101",
        name: "Kas",
        category: AccountCategory::Asset,
        normal_balance: NormalBalance::Debit,
    })
    .await?;
    let dup_account = create!(Account {
        workspace_id: workspace_a.id,
        code: "1101",
        name: "Kas Ganda",
        category: AccountCategory::Asset,
        normal_balance: NormalBalance::Debit,
    })
    .await;
    assert!(dup_account.is_err(), "duplicate (workspace_id, code) must fail");

    Ok(())
}

#[laravel::test]
async fn enforces_journal_entry_balance_positive_and_unique_proposal_id(_app: Application) -> laravel::Result<()> {
    let approver = User::factory().create().await?;
    let workspace = create!(Workspace {
        name: "Toko Kue Validasi",
        is_demo: true,
    })
    .await?;
    let period = create!(AccountingPeriod {
        workspace_id: workspace.id,
        period_code: "2026-12",
    })
    .await?;
    let proposal = create!(JournalProposal {
        workspace_id: workspace.id,
        wait_token: "wait-proposal-balance-01",
        proposal_type: ProposalType::NewEntry,
        risk_level: RiskLevel::Low,
        confidence_score: "0.9650".parse::<Decimal>()?,
        proposed_lines: json!([]),
        explanation_text: "Pembelian tepung terigu tunai",
    })
    .await?;

    let unbalanced = create!(JournalEntry {
        workspace_id: workspace.id,
        period_id: period.id,
        entry_date: sample_date(),
        memo: "Tidak seimbang",
        total_debit_idr: 450_000,
        total_credit_idr: 540_000,
    })
    .await;
    assert!(
        unbalanced.is_err(),
        "unbalanced journal entry must be rejected by DB CHECK"
    );

    let zero_entry = create!(JournalEntry {
        workspace_id: workspace.id,
        period_id: period.id,
        entry_date: sample_date(),
        memo: "Nominal nol",
        total_debit_idr: 0,
        total_credit_idr: 0,
    })
    .await;
    assert!(
        zero_entry.is_err(),
        "zero-amount journal entry must be rejected by DB CHECK"
    );

    let negative_entry = create!(JournalEntry {
        workspace_id: workspace.id,
        period_id: period.id,
        entry_date: sample_date(),
        memo: "Nominal negatif",
        total_debit_idr: -100_000,
        total_credit_idr: -100_000,
    })
    .await;
    assert!(
        negative_entry.is_err(),
        "negative journal entry must be rejected by DB CHECK"
    );

    let valid_entry = create!(JournalEntry {
        workspace_id: workspace.id,
        period_id: period.id,
        proposal_id: proposal.id,
        entry_date: sample_date(),
        memo: "Pembelian bahan baku tunai",
        total_debit_idr: 450_000,
        total_credit_idr: 450_000,
        approved_by: approver.id,
    })
    .await?;
    assert_eq!(valid_entry.total_debit_idr, 450_000);
    assert_eq!(valid_entry.approved_by, Some(approver.id));

    let duplicate_proposal_commit = create!(JournalEntry {
        workspace_id: workspace.id,
        period_id: period.id,
        proposal_id: proposal.id,
        entry_date: sample_date(),
        memo: "Commit ganda dari proposal yang sama",
        total_debit_idr: 450_000,
        total_credit_idr: 450_000,
    })
    .await;
    assert!(
        duplicate_proposal_commit.is_err(),
        "duplicate proposal_id must be rejected"
    );

    Ok(())
}

#[laravel::test]
async fn enforces_journal_line_single_sided_positive_and_audit_idempotency(_app: Application) -> laravel::Result<()> {
    let workspace_a = create!(Workspace {
        name: "UMKM Jurnal Line A",
        is_demo: true,
    })
    .await?;
    let workspace_b = create!(Workspace {
        name: "UMKM Jurnal Line B",
        is_demo: true,
    })
    .await?;
    seeders::seed_coa_for_workspace(workspace_a.id).await?;

    let kas = Account::query()
        .filter(Account::workspace_id.eq(workspace_a.id) & Account::code.eq("1101"))
        .first()
        .await?
        .expect("1101 Kas account must exist");
    let beban = Account::query()
        .filter(Account::workspace_id.eq(workspace_a.id) & Account::code.eq("5101"))
        .first()
        .await?
        .expect("5101 Beban Bahan Baku account must exist");

    let period = create!(AccountingPeriod {
        workspace_id: workspace_a.id,
        period_code: "2026-12",
    })
    .await?;
    let entry = create!(JournalEntry {
        workspace_id: workspace_a.id,
        period_id: period.id,
        entry_date: sample_date(),
        memo: "Beli kopi biji tunai",
        total_debit_idr: 250_000,
        total_credit_idr: 250_000,
    })
    .await?;

    create!(JournalLine {
        journal_entry_id: entry.id,
        account_id: beban.id,
        debit_idr: 250_000,
        credit_idr: 0,
    })
    .await?;
    create!(JournalLine {
        journal_entry_id: entry.id,
        account_id: kas.id,
        debit_idr: 0,
        credit_idr: 250_000,
    })
    .await?;

    let both_positive = create!(JournalLine {
        journal_entry_id: entry.id,
        account_id: kas.id,
        debit_idr: 100_000,
        credit_idr: 100_000,
    })
    .await;
    assert!(
        both_positive.is_err(),
        "journal line with both debit and credit > 0 must fail"
    );

    let both_zero = create!(JournalLine {
        journal_entry_id: entry.id,
        account_id: kas.id,
        debit_idr: 0,
        credit_idr: 0,
    })
    .await;
    assert!(both_zero.is_err(), "journal line with debit=0 and credit=0 must fail");

    let negative_side = create!(JournalLine {
        journal_entry_id: entry.id,
        account_id: kas.id,
        debit_idr: -50_000,
        credit_idr: 0,
    })
    .await;
    assert!(negative_side.is_err(), "journal line with negative amount must fail");

    create!(AuditLog {
        workspace_id: workspace_a.id,
        action: AuditAction::ApproveProposal,
        entity_type: "journal_proposal",
        entity_id: entry.id,
        before_state: json!({ "status": "PENDING_REVIEW" }),
        after_state: json!({ "status": "APPROVED" }),
        idempotency_key: "idem-approve-001",
    })
    .await?;

    let dup_idem_same_ws = create!(AuditLog {
        workspace_id: workspace_a.id,
        action: AuditAction::ApproveProposal,
        entity_type: "journal_proposal",
        entity_id: entry.id,
        idempotency_key: "idem-approve-001",
    })
    .await;
    assert!(
        dup_idem_same_ws.is_err(),
        "duplicate (workspace_id, idempotency_key) in audit_logs must fail"
    );

    let same_idem_other_ws = create!(AuditLog {
        workspace_id: workspace_b.id,
        action: AuditAction::ApproveProposal,
        entity_type: "journal_proposal",
        entity_id: entry.id,
        idempotency_key: "idem-approve-001",
    })
    .await;
    assert!(
        same_idem_other_ws.is_ok(),
        "different workspace may reuse idempotency_key"
    );

    Ok(())
}

#[laravel::test]
async fn typed_models_persist_full_reconciliation_graph_and_relationships(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let workspace = create!(Workspace {
        name: "Toko Kue & Kopi Nusantara",
        is_demo: true,
        demo_token: "demo-graph-test-001",
    })
    .await?;

    let membership = create!(WorkspaceMembership {
        workspace_id: workspace.id,
        user_id: user.id,
        role: WorkspaceRole::OwnerAdmin,
    })
    .await?;
    assert_eq!(membership.role, WorkspaceRole::OwnerAdmin);

    let period = create!(AccountingPeriod {
        workspace_id: workspace.id,
        period_code: "2026-12",
    })
    .await?;
    assert_eq!(period.status, PeriodStatus::Open);

    let doc = create!(SourceDocument {
        workspace_id: workspace.id,
        doc_type: DocumentType::BankCsv,
        storage_key: "uploads/demo/bca-dec.csv",
        sha256_hash: "b".repeat(64),
        extracted_payload: json!({ "rows": 1 }),
    })
    .await?;
    assert_eq!(doc.status, DocumentStatus::Uploaded);

    let bank_tx = create!(BankTransaction {
        workspace_id: workspace.id,
        source_document_id: doc.id,
        tx_date: sample_date(),
        description: "TRF SUPPLIER TEPUNG",
        amount_idr: 540_000,
        direction: TransactionDirection::Outflow,
        fingerprint_hash: "c".repeat(64),
    })
    .await?;
    assert_eq!(bank_tx.match_status, MatchStatus::Unmatched);

    let run = create!(AgentRun {
        workspace_id: workspace.id,
        workflow_run_id: "wf-run-001",
        goal: "Rekonsiliasi Desember 2026",
    })
    .await?;
    assert_eq!(run.status, AgentRunStatus::Queued);

    let step = create!(AgentRunStep {
        agent_run_id: run.id,
        step_index: 1,
        tool_name: "normalize_bank_csv",
        input_summary: json!({ "doc_id": doc.id }),
        output_summary: json!({ "parsed_rows": 1 }),
        latency_ms: 42,
        status: AgentStepStatus::Ok,
    })
    .await?;
    assert_eq!(step.latency_ms, 42);

    let proposal = create!(JournalProposal {
        workspace_id: workspace.id,
        agent_run_id: run.id,
        source_document_id: doc.id,
        bank_transaction_id: bank_tx.id,
        wait_token: "wait-token-graph-001",
        proposal_type: ProposalType::Correction,
        risk_level: RiskLevel::High,
        confidence_score: "0.8200".parse::<Decimal>()?,
        proposed_lines: json!([
            { "code": "5101", "debit_idr": 540000, "credit_idr": 0 },
            { "code": "1102", "debit_idr": 0, "credit_idr": 540000 }
        ]),
        anomaly_flags: json!(["TRANSPOSITION_SWAP"]),
        explanation_text: "Selisih 450000 vs 540000 terdeteksi sebagai tukar digit bersebelahan",
        reviewed_by: user.id,
    })
    .await?;
    assert_eq!(proposal.status, ProposalStatus::PendingReview);

    let loaded_run = AgentRun::query()
        .with((AgentRun::steps, AgentRun::journal_proposals))
        .find_or_fail(run.id)
        .await?;
    assert_eq!(loaded_run.steps.len(), 1);
    assert_eq!(loaded_run.journal_proposals.len(), 1);

    Ok(())
}
