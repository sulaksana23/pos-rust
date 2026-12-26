use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("products", |table| {
            table.string("barcode").length(64).nullable().unique();
            table.big_integer("wholesale_min_qty").nullable();
            table.big_integer("wholesale_price").nullable();
        })
        .await
}
