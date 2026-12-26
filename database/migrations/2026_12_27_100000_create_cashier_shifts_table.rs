use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cashier_shifts", |table| {
            table.id();
            table.foreign_id("user_id").constrained();
            table.timestamp("opened_at");
            table.timestamp("closed_at").nullable();
            table.foreign_id("closed_by").nullable().references("users");
            table.big_integer("opening_cash").default(0);
            table.big_integer("cash_sales").default(0);
            table.big_integer("cash_debt_payments").default(0);
            table.big_integer("cash_refunds").default(0);
            table.big_integer("cash_expenses").default(0);
            table.big_integer("cash_in").default(0);
            table.big_integer("cash_out").default(0);
            table.big_integer("expected_cash").default(0);
            table.big_integer("counted_cash").default(0);
            table.big_integer("difference").default(0);
            table.string("note").nullable();
            table.timestamps();

            table.index(["user_id", "closed_at"]);
        })
        .await?;

    tx.schema()
        .create("cashier_shift_movements", |table| {
            table.id();
            table.foreign_id("cashier_shift_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained();
            table.string("direction").length(8);
            table.big_integer("amount");
            table.string("note");
            table.timestamps();
        })
        .await
}
