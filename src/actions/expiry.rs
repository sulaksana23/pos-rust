use std::collections::HashMap;

use laravel::model::update;

use crate::models::{Product, ProductBatch};

/// How far ahead the dashboard warns about stock that will expire.
pub const WARNING_DAYS: i32 = 30;

/// Every batch that should still have stock, with the quantity left.
///
/// Sales don't say which batch was sold, so this assumes the oldest date sells first and
/// spreads the current stock over the batches from the latest date back.
pub async fn remaining() -> laravel::Result<Vec<(ProductBatch, i64)>> {
    let batches = ProductBatch::query()
        .with(ProductBatch::product)
        .order_by(ProductBatch::expires_at.desc())
        .order_by(ProductBatch::id.desc())
        .get()
        .await?;
    let mut stock: HashMap<u64, i64> = HashMap::new();
    let mut left = Vec::new();

    for batch in batches {
        let available = stock.entry(batch.product_id).or_insert(batch.product.stock);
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
        .filter(ProductBatch::product_id.eq(product.id))
        .order_by(ProductBatch::expires_at.desc())
        .order_by(ProductBatch::id.desc())
        .get()
        .await?;
    let mut available = product.stock.max(0);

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
