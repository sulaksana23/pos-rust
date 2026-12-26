use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("customers", |table| {
            table.big_integer("debt").default(0);
        })
        .await?;

    tx.schema()
        .alter("transaction_returns", |table| {
            table.big_integer("debt_reduction").default(0);
        })
        .await?;

    tx.schema()
        .alter("cash_closings", |table| {
            table.big_integer("cash_debt_payments").default(0);
        })
        .await?;

    tx.schema()
        .create("debt_payments", |table| {
            table.id();
            table.foreign_id("customer_id").nullable().constrained().null_on_delete();
            table.foreign_id("user_id").constrained();
            table.string("method").length(16).default("cash");
            table.big_integer("amount");
            table.big_integer("debt_after").default(0);
            table.string("note").nullable();
            table.timestamps();

            table.index(["created_at"]);
        })
        .await
}
