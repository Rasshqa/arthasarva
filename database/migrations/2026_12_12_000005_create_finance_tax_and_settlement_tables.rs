use laravel::db::{self, Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("external_connections", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.enumeration("system_type", ["FINANCE_ERP", "TAX_PORTAL"]);
            table.string("provider_name");
            table.enumeration("mode", ["SANDBOX", "HTTP_WEBHOOK"]).default("SANDBOX");
            table.string("endpoint_url").nullable();
            table.string("api_token_hint").nullable();
            table.enumeration("status", ["CONNECTED", "ERROR"]).default("CONNECTED");
            table.timestamp("last_synced_at").nullable();
            table.jsonb("metadata_json").default("{}");
            table.timestamps();

            table.unique(["workspace_id", "system_type"]);
            table.index("workspace_id");
        })
        .await?;

    tx.schema()
        .create("financial_obligations", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.foreign_uuid("period_id").references("accounting_periods").cascade_on_delete();
            table
                .foreign_uuid("connection_id")
                .nullable()
                .references("external_connections")
                .null_on_delete();
            table.enumeration("source_system", ["FINANCE_ERP", "TAX_PORTAL"]);
            table.string("external_ref");
            table.enumeration(
                "category",
                ["VENDOR_AP", "PAYROLL", "TAX_PPH21", "TAX_PPH23", "TAX_PPH_FINAL", "TAX_PPN"],
            );
            table.string("counterparty_name");
            table.string("tax_code").nullable();
            table.string("billing_code").nullable();
            table.date("due_date");
            table.big_integer("amount_idr");
            table.string("debit_account_code");
            table.string("credit_account_code");
            table
                .enumeration(
                    "balance_match_status",
                    ["UNCHECKED", "MATCHED_SUFFICIENT", "TIGHT_BUFFER", "SHORTFALL", "DUPLICATE_FLAG"],
                )
                .default("UNCHECKED");
            table
                .enumeration(
                    "execution_status",
                    ["PULLED", "BATCHED", "PENDING_APPROVAL", "SETTLED", "REJECTED"],
                )
                .default("PULLED");
            table.string("settlement_ref").nullable();
            table.jsonb("metadata_json").default("{}");
            table.timestamps();

            table.check("financial_obligations_amount_positive", col("amount_idr").gt(0));
            table.unique(["workspace_id", "source_system", "external_ref"]);
            table.index(["workspace_id", "period_id", "execution_status"]);
        })
        .await?;

    tx.schema()
        .create("payment_batches", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.foreign_uuid("period_id").references("accounting_periods").cascade_on_delete();
            table
                .foreign_uuid("agent_run_id")
                .nullable()
                .references("agent_runs")
                .null_on_delete();
            table.string("batch_code");
            table.string("wait_token").unique();
            table.big_integer("pre_balance_idr");
            table.big_integer("total_amount_idr");
            table.big_integer("post_balance_idr");
            table.enumeration("liquidity_status", ["SUFFICIENT", "TIGHT_BUFFER", "SHORTFALL"]);
            table.integer("obligation_count");
            table.text("csv_payload");
            table.text("iso20022_xml");
            table.jsonb("tax_ebilling_json").default("{}");
            table.string("bundle_sha256").length(64);
            table
                .enumeration("status", ["PREPARED", "PENDING_APPROVAL", "EXECUTED", "REJECTED"])
                .default("PREPARED");
            table.string("external_bank_ref").nullable();
            table
                .foreign_uuid("posted_journal_entry_id")
                .nullable()
                .references("journal_entries")
                .null_on_delete();
            table.timestamp("executed_at").nullable();
            table.timestamps();

            table.check("payment_batches_total_non_negative", col("total_amount_idr").ge(0));
            table.index(["workspace_id", "status", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("approval_notifications", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table
                .foreign_uuid("payment_batch_id")
                .references("payment_batches")
                .cascade_on_delete();
            table.enumeration("channel", ["IN_APP", "EMAIL", "WEBHOOK"]).default("IN_APP");
            table.string("recipient_label");
            table.string("title");
            table.text("summary_text");
            table.jsonb("summary_metrics").default("{}");
            table.text("signed_verify_url");
            table.string("verification_token").unique();
            table
                .enumeration("status", ["UNREAD_PENDING", "VERIFIED_EXECUTED", "REJECTED", "EXPIRED"])
                .default("UNREAD_PENDING");
            table.foreign_id("decided_by").nullable().references("users").null_on_delete();
            table.timestamp("decided_at").nullable();
            table.string("decision_channel").nullable();
            table.timestamps();

            table.index(["workspace_id", "status", "created_at"]);
        })
        .await?;

    db::query!("ALTER TABLE audit_logs DROP CONSTRAINT IF EXISTS audit_logs_action_check")
        .statement()
        .await?;

    db::query!(
        "ALTER TABLE audit_logs ADD CONSTRAINT audit_logs_action_check CHECK (action::text = ANY (ARRAY['APPROVE_PROPOSAL'::character varying, 'EDIT_PROPOSAL'::character varying, 'REJECT_PROPOSAL'::character varying, 'CLOSE_PERIOD'::character varying, 'EXECUTE_SETTLEMENT'::character varying, 'REJECT_SETTLEMENT'::character varying]::text[]))"
    )
    .statement()
    .await?;

    Ok(())
}
