use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("source_documents", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.enumeration("doc_type", ["RECEIPT_IMAGE", "WA_TRANSFER", "BANK_CSV", "BANK_XLSX"]);
            table.string("storage_key");
            table.string("sha256_hash").length(64);
            table.jsonb("extracted_payload").nullable();
            table.enumeration("status", ["UPLOADED", "PARSED", "FAILED"]).default("UPLOADED");
            table.timestamps();

            table.unique(["workspace_id", "sha256_hash"]);
            table.index(["workspace_id", "status"]);
        })
        .await?;

    tx.schema()
        .create("bank_transactions", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.foreign_uuid("source_document_id").constrained().cascade_on_delete();
            table.date("tx_date");
            table.text("description");
            table.big_integer("amount_idr");
            table.enumeration("direction", ["INFLOW", "OUTFLOW"]);
            table.string("fingerprint_hash").length(64);
            table.enumeration("match_status", ["UNMATCHED", "MATCHED", "ANOMALY"]).default("UNMATCHED");
            table.timestamps();

            table.check("bank_transactions_amount_idr_positive", col("amount_idr").gt(0));
            table.index(["workspace_id", "tx_date"]);
            table.index(["workspace_id", "fingerprint_hash"]);
            table.index(["workspace_id", "match_status"]);
        })
        .await?;

    tx.schema()
        .create("agent_runs", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.string("workflow_run_id").length(64).unique();
            table.text("goal");
            table
                .enumeration("status", ["QUEUED", "RUNNING", "AWAITING_HUMAN", "COMPLETED", "FAILED"])
                .default("QUEUED");
            table.jsonb("plan_steps").default("[]");
            table.timestamp("started_at").nullable();
            table.timestamp("finished_at").nullable();
            table.timestamps();

            table.index(["workspace_id", "status"]);
        })
        .await?;

    tx.schema()
        .create("agent_run_steps", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("agent_run_id").constrained().cascade_on_delete();
            table.integer("step_index");
            table.string("tool_name");
            table.jsonb("input_summary").default("{}");
            table.jsonb("output_summary").default("{}");
            table.integer("latency_ms").default(0);
            table.enumeration("status", ["RUNNING", "OK", "ERROR"]).default("RUNNING");
            table.timestamp("created_at").use_current();

            table.unique(["agent_run_id", "step_index"]);
            table.check("agent_run_steps_latency_non_negative", col("latency_ms").ge(0));
        })
        .await
}
