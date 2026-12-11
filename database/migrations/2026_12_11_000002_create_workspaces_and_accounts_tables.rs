use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("workspaces", |table| {
            table.uuid("id").primary();
            table.string("name");
            table.boolean("is_demo").default(false);
            table.string("demo_token").nullable().unique();
            table.timestamp("expires_at").nullable();
            table.timestamps();

            table.index(["is_demo", "expires_at"]);
        })
        .await?;

    tx.schema()
        .create("workspace_memberships", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.enumeration("role", ["OWNER_ADMIN", "ACCOUNTANT_APPROVER", "VIEWER"]);
            table.timestamps();

            table.unique(["workspace_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("accounting_periods", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.string("period_code").length(7);
            table.enumeration("status", ["OPEN", "PENDING_CLOSE", "CLOSED"]).default("OPEN");
            table.foreign_id("closed_by").nullable().references("users").null_on_delete();
            table.timestamp("closed_at").nullable();
            table.timestamps();

            table.unique(["workspace_id", "period_code"]);
        })
        .await?;

    tx.schema()
        .create("accounts", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.string("code").length(16);
            table.string("name");
            table.enumeration("category", ["ASSET", "LIABILITY", "EQUITY", "REVENUE", "EXPENSE"]);
            table.enumeration("normal_balance", ["DEBIT", "CREDIT"]);
            table.timestamps();

            table.unique(["workspace_id", "code"]);
            table.index(["workspace_id", "category"]);
        })
        .await
}
