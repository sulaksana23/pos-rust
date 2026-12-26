use std::collections::HashMap;

use laravel::model::{create, update};

use crate::actions::stock;
use crate::models::{Branch, Product, ProductBatch};

/// How far ahead the dashboard warns about stock that will expire.
pub const WARNING_DAYS: i32 = 30;

/// Every batch that should still have stock, with the quantity left.
///
/// Sales don't say which batch was sold, so this assumes the oldest date sells first and
/// spreads the current stock over the batches from the latest date back.
pub async fn remaining() -> laravel::Result<Vec<(ProductBatch, i64)>> {
    let batches = ProductBatch::query()
        .filter(ProductBatch::branch_id.eq(Branch::current_id()))
        .with(ProductBatch::product)
        .order_by(ProductBatch::expires_at.desc())
        .order_by(ProductBatch::id.desc())
        .get()
        .await?;
    let levels = stock::levels().await?;
    let mut available: HashMap<u64, i64> = HashMap::new();
    let mut left = Vec::new();

    for batch in batches {
        let available = available
            .entry(batch.product_id)
            .or_insert_with(|| levels.of(&batch.product));
        let qty = batch.qty.min(*available).max(0);
        *available -= qty;

        if qty > 0 {
            left.push((batch, qty));
        }
    }

    left.reverse();

    Ok(left)
}

/// Drops what has already been sold from a product's batches. Call this with the product
/// locked, before its stock goes up, so new stock isn't mistaken for an old batch.
pub async fn settle(product: &Product) -> laravel::Result<()> {
    let batches = ProductBatch::query()
        .filter(ProductBatch::product_id.eq(product.id) & ProductBatch::branch_id.eq(Branch::current_id()))
        .order_by(ProductBatch::expires_at.desc())
        .order_by(ProductBatch::id.desc())
        .get()
        .await?;
    let mut available = stock::here(product).await?.max(0);

    for batch in batches {
        let qty = batch.qty.min(available);
        available -= qty;

        if qty != batch.qty {
            set_qty(batch.id, qty).await?;
        }
    }

    Ok(())
}

pub async fn set_qty(batch_id: u64, qty: i64) -> laravel::Result<()> {
    let batch = ProductBatch::query().filter(ProductBatch::id.eq(batch_id));

    if qty > 0 {
        update!(batch { qty }).await?;
    } else {
        batch.delete().await?;
    }

    Ok(())
}

/// Moves the expiry dates of goods leaving for another branch. Undated stock goes first, then
/// the oldest dates, the same order sales are assumed to follow.
pub async fn hand_over(product: &Product, qty: i64, to_branch: u64) -> laravel::Result<()> {
    settle(product).await?;

    let batches = ProductBatch::query()
        .filter(ProductBatch::product_id.eq(product.id) & ProductBatch::branch_id.eq(Branch::current_id()))
        .order_by(ProductBatch::expires_at)
        .order_by(ProductBatch::id)
        .get()
        .await?;
    let dated: i64 = batches.iter().map(|batch| batch.qty).sum();
    let mut leaving = (qty - (stock::here(product).await? - dated)).max(0);

    for batch in batches {
        let moved = batch.qty.min(leaving);

        if moved == 0 {
            break;
        }

        leaving -= moved;
        set_qty(batch.id, batch.qty - moved).await?;
        create!(ProductBatch {
            branch_id: to_branch,
            product_id: product.id,
            purchase_id: batch.purchase_id,
            expires_at: batch.expires_at,
            qty: moved,
        })
        .await?;
    }

    Ok(())
}
