use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Transfers made before this moved stock at once, so they count as received.
    tx.schema()
        .alter("stock_transfers", |table| {
            table.string("status").length(16).default("received");
            table.foreign_id("received_by").nullable().references("users");
            table.timestamp("received_at").nullable();

            table.index(["to_branch_id", "status"]);
        })
        .await?;

    tx.schema()
        .alter("stock_transfer_items", |table| {
            table.big_integer("qty_received").nullable();
        })
        .await?;

    tx.query("UPDATE stock_transfer_items SET qty_received = qty")
        .statement()
        .await?;

    tx.schema()
        .create("stock_transfer_batches", |table| {
            table.id();
            table.foreign_id("stock_transfer_item_id").constrained().cascade_on_delete();
            table.foreign_id("purchase_id").nullable().constrained().null_on_delete();
            table.date("expires_at");
            table.big_integer("qty");
            table.timestamps();

            table.index(["stock_transfer_item_id"]);
        })
        .await?;

    tx.schema()
        .create("branch_prices", |table| {
            table.id();
            table.foreign_id("branch_id").constrained();
            table.foreign_id("product_id").constrained().cascade_on_delete();
            table.big_integer("price");
            table.timestamps();

            table.unique(["branch_id", "product_id"]);
        })
        .await
}
