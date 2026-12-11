use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("journal_proposals", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.foreign_uuid("agent_run_id").nullable().constrained().null_on_delete();
            table.foreign_uuid("source_document_id").nullable().constrained().null_on_delete();
            table.foreign_uuid("bank_transaction_id").nullable().constrained().null_on_delete();
            table.string("wait_token").unique();
            table.enumeration("proposal_type", ["NEW_ENTRY", "CORRECTION", "DUPLICATE_FLAG"]);
            table.enumeration("risk_level", ["LOW", "MEDIUM", "HIGH"]);
            table.decimal("confidence_score", 5, 4);
            table.jsonb("proposed_lines");
            table.jsonb("anomaly_flags").default("[]");
            table.text("explanation_text");
            table
                .enumeration("status", ["PENDING_REVIEW", "APPROVED", "EDITED_APPROVED", "REJECTED"])
                .default("PENDING_REVIEW");
            table.foreign_id("reviewed_by").nullable().references("users").null_on_delete();
            table.timestamp("reviewed_at").nullable();
            table.timestamps();

            table.check(
                "journal_proposals_confidence_range",
                col("confidence_score").ge(0) & col("confidence_score").le(1),
            );
            table.index(["workspace_id", "status", "risk_level"]);
        })
        .await?;

    tx.schema()
        .create("journal_entries", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.foreign_uuid("period_id").references("accounting_periods").restrict_on_delete();
            table
                .foreign_uuid("proposal_id")
                .nullable()
                .unique()
                .references("journal_proposals")
                .restrict_on_delete();
            table
                .foreign_uuid("reverses_entry_id")
                .nullable()
                .references("journal_entries")
                .restrict_on_delete();
            table.date("entry_date");
            table.text("memo");
            table.big_integer("total_debit_idr");
            table.big_integer("total_credit_idr");
            table.foreign_id("approved_by").nullable().references("users").null_on_delete();
            table.timestamp("posted_at").use_current();
            table.timestamp("created_at").use_current();

            table.check(
                "journal_entries_balanced_positive",
                col("total_debit_idr").eq(col("total_credit_idr")) & col("total_debit_idr").gt(0),
            );
            table.index(["workspace_id", "period_id", "entry_date"]);
        })
        .await?;

    tx.schema()
        .create("journal_lines", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("journal_entry_id").constrained().cascade_on_delete();
            table.foreign_uuid("account_id").constrained().restrict_on_delete();
            table.big_integer("debit_idr").default(0);
            table.big_integer("credit_idr").default(0);

            table.check(
                "journal_lines_single_sided_positive",
                (col("debit_idr").gt(0) & col("credit_idr").eq(0))
                    | (col("credit_idr").gt(0) & col("debit_idr").eq(0)),
            );
            table.index("journal_entry_id");
            table.index("account_id");
        })
        .await?;

    tx.schema()
        .create("audit_logs", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.foreign_id("actor_id").nullable().references("users").null_on_delete();
            table.enumeration(
                "action",
                ["APPROVE_PROPOSAL", "EDIT_PROPOSAL", "REJECT_PROPOSAL", "CLOSE_PERIOD"],
            );
            table.string("entity_type");
            table.uuid("entity_id");
            table.jsonb("before_state").nullable();
            table.jsonb("after_state").nullable();
            table.string("idempotency_key");
            table.timestamp("created_at").use_current();

            table.unique(["workspace_id", "idempotency_key"]);
            table.index(["workspace_id", "created_at"]);
        })
        .await
}
