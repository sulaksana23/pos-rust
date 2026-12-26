use laravel::db::Transaction;

/// Records that belong to one branch. Existing rows become the first branch's.
const OWNED: [&str; 15] = [
    "transactions",
    "transaction_returns",
    "open_bills",
    "kitchen_tickets",
    "dining_tables",
    "table_reservations",
    "stock_adjustments",
    "product_batches",
    "purchases",
    "purchase_payments",
    "expenses",
    "debt_payments",
    "cash_closings",
    "cashier_shifts",
    "users",
];

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("branches", |table| {
            table.id();
            table.string("name").length(100).unique();
            table.string("address").nullable();
            table.string("phone").length(30).nullable();
            table.string("timezone").length(64).nullable();
            table.string("printer_host").nullable();
            table.boolean("is_active").default(true);
            table.timestamps();
        })
        .await?;

    tx.query("INSERT INTO branches (name, created_at, updated_at) VALUES ('Pusat', now(), now())")
        .statement()
        .await?;

    for owned in OWNED {
        tx.schema()
            .alter(owned, |table| {
                table.foreign_id("branch_id").default(1).constrained();
                table.index(["branch_id"]);
            })
            .await?;
    }

    tx.schema()
        .alter("dining_tables", |table| {
            table.drop_unique(["number"]);
            table.unique(["branch_id", "number"]);
        })
        .await?;

    tx.schema()
        .alter("cash_closings", |table| {
            table.drop_unique(["date"]);
            table.unique(["branch_id", "date"]);
        })
        .await?;

    // Stock outside the first branch; the first branch holds the rest of products.stock.
    tx.schema()
        .create("branch_stocks", |table| {
            table.id();
            table.foreign_id("branch_id").constrained();
            table.foreign_id("product_id").constrained().cascade_on_delete();
            table.big_integer("qty").default(0);
            table.timestamps();

            table.unique(["branch_id", "product_id"]);
        })
        .await?;

    tx.schema()
        .create("stock_transfers", |table| {
            table.id();
            table.foreign_id("from_branch_id").references("branches");
            table.foreign_id("to_branch_id").references("branches");
            table.foreign_id("user_id").constrained();
            table.string("note").nullable();
            table.timestamps();

            table.index(["from_branch_id"]);
            table.index(["to_branch_id"]);
        })
        .await?;

    tx.schema()
        .create("stock_transfer_items", |table| {
            table.id();
            table.foreign_id("stock_transfer_id").constrained().cascade_on_delete();
            table.foreign_id("product_id").nullable().constrained().null_on_delete();
            table.string("product_name");
            table.big_integer("qty");
            table.timestamps();
        })
        .await
}
