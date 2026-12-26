use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("purchase_items", |table| {
            table.date("expires_at").nullable();
        })
        .await?;

    tx.schema()
        .create("product_batches", |table| {
            table.id();
            table.foreign_id("product_id").constrained().cascade_on_delete();
            table.foreign_id("purchase_id").nullable().constrained().null_on_delete();
            table.date("expires_at");
            table.big_integer("qty");
            table.timestamps();

            table.index(["product_id", "expires_at"]);
        })
        .await
}
