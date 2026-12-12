use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("ALTER TABLE payment_batches DROP CONSTRAINT IF EXISTS payment_batches_status_check")
        .statement()
        .await?;

    tx.query(
        "ALTER TABLE payment_batches ADD CONSTRAINT payment_batches_status_check CHECK (status::text = ANY (ARRAY['PREPARED'::character varying, 'PENDING_APPROVAL'::character varying, 'EXECUTING'::character varying, 'EXECUTED'::character varying, 'REJECTED'::character varying]::text[]))",
    )
    .statement()
    .await?;

    tx.schema()
        .alter("approval_notifications", |table| {
            table.string("approver_label").nullable();
            table.text("decision_note").nullable();
        })
        .await?;

    Ok(())
}
