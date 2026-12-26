use laravel::db;
use laravel::model::create;
use laravel::validation::invalid;

use crate::actions::{expiry, stock};
use crate::models::{Branch, Product, StockAdjustment, StockAdjustmentReason, StockTransfer, StockTransferItem, User};

/// Moves goods from the current branch to another one, along with their expiry dates.
pub async fn send(
    destination: &Branch,
    lines: &[(u64, i64)],
    note: Option<&str>,
    user: &User,
) -> laravel::Result<StockTransfer> {
    let origin = Branch::current().await?;
    let mut lines = lines.to_vec();
    lines.sort_unstable();

    db::transaction(async |_| {
        let transfer = create!(StockTransfer {
            from_branch_id: origin.id,
            to_branch_id: destination.id,
            user_id: user.id,
            note,
        })
        .await?;

        for (product_id, qty) in &lines {
            let product = Product::query()
                .filter(Product::id.eq(*product_id))
                .lock_for_update()
                .first_or_fail()
                .await?;
            let here = stock::levels_at(origin.id).await?.of(&product);
            let there = stock::levels_at(destination.id).await?.of(&product);

            if *qty > here {
                invalid!(items => format!("Stok {} di {} hanya {here}.", product.name, origin.name));
            }

            expiry::hand_over(&product, *qty, destination.id).await?;
            stock::shift(origin.id, product.id, -qty).await?;
            stock::shift(destination.id, product.id, *qty).await?;

            create!(StockTransferItem {
                stock_transfer_id: transfer.id,
                product_id: Some(product.id),
                product_name: &product.name,
                qty: *qty,
            })
            .await?;

            for (branch_id, before, change, note) in [
                (origin.id, here, -qty, format!("Dikirim ke {}", destination.name)),
                (destination.id, there, *qty, format!("Dikirim dari {}", origin.name)),
            ] {
                create!(StockAdjustment {
                    branch_id,
                    product_id: product.id,
                    user_id: user.id,
                    qty_before: before,
                    qty_change: change,
                    qty_after: before + change,
                    reason: StockAdjustmentReason::Transfer,
                    note,
                })
                .await?;
            }
        }

        Ok(transfer)
    })
    .await
}
