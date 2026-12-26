use std::collections::HashMap;

use laravel::model::{create, update};

use crate::models::{Branch, BranchStock, Product};

/// Stock at one branch. `products.stock` is the total over every branch and `branch_stocks`
/// holds the other branches' share, so the first branch always has what is left.
pub struct Levels {
    branch_id: u64,
    elsewhere: HashMap<u64, i64>,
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

    /// The product with its stock narrowed from the total to this branch.
    pub fn apply(&self, mut product: Product) -> Product {
        product.stock = self.of(&product);

        product
    }
}

pub async fn levels() -> laravel::Result<Levels> {
    levels_at(Branch::current_id()).await
}

pub async fn levels_at(branch_id: u64) -> laravel::Result<Levels> {
    let mut rows = BranchStock::query();

    if branch_id != Branch::MAIN {
        rows = rows.filter(BranchStock::branch_id.eq(branch_id));
    }

    let mut elsewhere: HashMap<u64, i64> = HashMap::new();

    for row in rows.get().await? {
        *elsewhere.entry(row.product_id).or_default() += row.qty;
    }

    Ok(Levels { branch_id, elsewhere })
}

/// One product's stock at the current branch.
pub async fn here(product: &Product) -> laravel::Result<i64> {
    Ok(levels().await?.of(product))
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
