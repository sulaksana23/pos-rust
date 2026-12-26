use std::collections::HashMap;

use laravel::model::{create, update};

use crate::models::{Branch, BranchPrice, BranchStock, Product, StockTransfer, StockTransferItem};

/// Stock and prices at one branch. `products.stock` is the total over every branch and `branch_stocks`
/// holds the other branches' share, so the first branch always has what is left.
pub struct Levels {
    branch_id: u64,
    elsewhere: HashMap<u64, i64>,
    prices: HashMap<u64, i64>,
}

impl Levels {
    pub fn of(&self, product: &Product) -> i64 {
        let qty = self.elsewhere.get(&product.id).copied().unwrap_or(0);

        if self.branch_id == Branch::MAIN {
            product.stock - qty
        } else {
            qty
        }
    }

    pub fn price(&self, product: &Product) -> i64 {
        self.prices.get(&product.id).copied().unwrap_or(product.price)
    }

    /// The shared wholesale price, unless this branch already sells for less.
    pub fn wholesale_price(&self, product: &Product) -> Option<i64> {
        product.wholesale_price.filter(|price| *price < self.price(product))
    }

    /// The product as this branch sees it: its own stock and price instead of the shared ones.
    pub fn apply(&self, mut product: Product) -> Product {
        product.stock = self.of(&product);
        product.wholesale_price = self.wholesale_price(&product);
        product.price = self.price(&product);

        product
    }
}

pub async fn levels() -> laravel::Result<Levels> {
    levels_at(Branch::current_id()).await
}

async fn levels_at(branch_id: u64) -> laravel::Result<Levels> {
    let mut rows = BranchStock::query();

    if branch_id != Branch::MAIN {
        rows = rows.filter(BranchStock::branch_id.eq(branch_id));
    }

    let mut elsewhere: HashMap<u64, i64> = HashMap::new();

    for row in rows.get().await? {
        *elsewhere.entry(row.product_id).or_default() += row.qty;
    }

    let prices = BranchPrice::query()
        .filter(BranchPrice::branch_id.eq(branch_id))
        .get()
        .await?
        .iter()
        .map(|row| (row.product_id, row.price))
        .collect();

    Ok(Levels {
        branch_id,
        elsewhere,
        prices,
    })
}

/// One product's stock at the current branch.
pub async fn here(product: &Product) -> laravel::Result<i64> {
    Ok(levels().await?.of(product))
}

/// How much of a product is between branches, which `products.stock` leaves out.
pub async fn on_the_way(product_id: u64) -> laravel::Result<i64> {
    let transfers: Vec<u64> = StockTransfer::query()
        .filter(StockTransfer::on_the_way())
        .pluck(StockTransfer::id)
        .await?;

    Ok(StockTransferItem::query()
        .filter(StockTransferItem::stock_transfer_id.is_in(&transfers) & StockTransferItem::product_id.eq(product_id))
        .sum(StockTransferItem::qty)
        .await?
        .unwrap_or(0))
}

/// Adds to (or takes from) the current branch's stock.
pub async fn change(product_id: u64, qty: i64) -> laravel::Result<()> {
    update!(Product::query().filter(Product::id.eq(product_id)) { stock += qty }).await?;

    shift(Branch::current_id(), product_id, qty).await
}

/// Moves a branch's share without touching the total. Updating the product row first keeps
/// concurrent changes to the same product apart.
pub async fn shift(branch_id: u64, product_id: u64, qty: i64) -> laravel::Result<()> {
    if branch_id == Branch::MAIN {
        return Ok(());
    }

    let share =
        || BranchStock::query().filter(BranchStock::branch_id.eq(branch_id) & BranchStock::product_id.eq(product_id));

    if share().exists().await? {
        update!(share() { qty += qty }).await?;
    } else {
        create!(BranchStock {
            branch_id,
            product_id,
            qty,
        })
        .await?;
    }

    Ok(())
}
