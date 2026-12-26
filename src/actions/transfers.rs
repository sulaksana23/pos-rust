use std::collections::HashMap;

use laravel::db;
use laravel::model::{create, update};
use laravel::validation::invalid;

use crate::actions::{expiry, stock};
use crate::models::{
    Branch, Product, ProductBatch, StockAdjustment, StockAdjustmentReason, StockTransfer, StockTransferBatch,
    StockTransferItem, TransferStatus, User,
};

/// Takes goods out of the current branch and puts them on the way to another one.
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
            status: TransferStatus::Sent,
            note,
        })
        .await?;

        for (product_id, qty) in &lines {
            let product = lock(*product_id).await?;
            let here = stock::here(&product).await?;

            if *qty > here {
                invalid!(items => format!("Stok {} di {} hanya {here}.", product.name, origin.name));
            }

            let dated = expiry::take(&product, *qty).await?;
            let item = create!(StockTransferItem {
                stock_transfer_id: transfer.id,
                product_id: Some(product.id),
                product_name: &product.name,
                qty: *qty,
            })
            .await?;

            for (batch, taken) in dated {
                create!(StockTransferBatch {
                    stock_transfer_item_id: item.id,
                    purchase_id: batch.purchase_id,
                    expires_at: batch.expires_at,
                    qty: taken,
                })
                .await?;
            }

            adjust(&product, here, -qty, format!("Dikirim ke {}", destination.name), user).await?;
        }

        Ok(transfer)
    })
    .await
}

/// Puts what actually arrived, by transfer item, into the current branch's stock.
pub async fn receive(transfer: &StockTransfer, counted: &HashMap<u64, i64>, user: &User) -> laravel::Result<()> {
    db::transaction(async |_| {
        let transfer = lock_sent(transfer.id).await?;

        for item in items(transfer.id).await? {
            let qty = counted.get(&item.id).copied().unwrap_or(item.qty);

            if !(0..=item.qty).contains(&qty) {
                invalid!(received => format!("Jumlah {} harus antara 0 dan {}.", item.product_name, item.qty));
            }

            let mut note = format!("Diterima dari {}", transfer.from_branch.name);

            if qty < item.qty {
                note.push_str(&format!(", kurang {}", item.qty - qty));
            }

            unload(&item, qty, note, user).await?;
            update!(StockTransferItem::query().filter(StockTransferItem::id.eq(item.id)) { qty_received: Some(qty) })
                .await?;
        }

        finish(&transfer, TransferStatus::Received, user).await
    })
    .await
}

/// Brings goods that are still on the way back to the branch that sent them.
pub async fn cancel(transfer: &StockTransfer, user: &User) -> laravel::Result<()> {
    db::transaction(async |_| {
        let transfer = lock_sent(transfer.id).await?;

        for item in items(transfer.id).await? {
            let note = format!("Batal dikirim ke {}", transfer.to_branch.name);
            unload(&item, item.qty, note, user).await?;
        }

        finish(&transfer, TransferStatus::Cancelled, user).await
    })
    .await
}

async fn lock_sent(id: u64) -> laravel::Result<StockTransfer> {
    let transfer = StockTransfer::query()
        .filter(StockTransfer::id.eq(id))
        .lock_for_update()
        .with((StockTransfer::from_branch, StockTransfer::to_branch))
        .first_or_fail()
        .await?;

    if transfer.status != TransferStatus::Sent {
        invalid!(transfer => "Kiriman ini sudah diterima atau dibatalkan.");
    }

    Ok(transfer)
}

async fn items(transfer_id: u64) -> laravel::Result<Vec<StockTransferItem>> {
    StockTransferItem::query()
        .filter(StockTransferItem::stock_transfer_id.eq(transfer_id))
        .with(StockTransferItem::batches)
        .order_by(StockTransferItem::product_id)
        .get()
        .await
}

/// Adds goods to the current branch. When some are missing, the oldest dates are kept, so the
/// expiry warning comes early rather than late.
async fn unload(item: &StockTransferItem, qty: i64, note: String, user: &User) -> laravel::Result<()> {
    let Some(product_id) = item.product_id.filter(|_| qty > 0) else {
        return Ok(());
    };
    let product = lock(product_id).await?;
    let before = stock::here(&product).await?;
    let mut batches: Vec<_> = item.batches.iter().collect();
    let mut left = qty;

    batches.sort_by_key(|batch| batch.expires_at);
    expiry::settle(&product).await?;

    for batch in batches {
        let arrived = batch.qty.min(left);

        if arrived == 0 {
            break;
        }

        left -= arrived;
        create!(ProductBatch {
            branch_id: Branch::current_id(),
            product_id,
            purchase_id: batch.purchase_id,
            expires_at: batch.expires_at,
            qty: arrived,
        })
        .await?;
    }

    adjust(&product, before, qty, note, user).await
}

async fn adjust(product: &Product, before: i64, change: i64, note: String, user: &User) -> laravel::Result<()> {
    stock::change(product.id, change).await?;
    create!(StockAdjustment {
        branch_id: Branch::current_id(),
        product_id: product.id,
        user_id: user.id,
        qty_before: before,
        qty_change: change,
        qty_after: before + change,
        reason: StockAdjustmentReason::Transfer,
        note,
    })
    .await?;

    Ok(())
}

async fn finish(transfer: &StockTransfer, status: TransferStatus, user: &User) -> laravel::Result<()> {
    update!(StockTransfer::query().filter(StockTransfer::id.eq(transfer.id)) {
        status,
        received_by: Some(user.id),
        received_at: Some(laravel::now().timestamp()),
    })
    .await?;

    Ok(())
}

async fn lock(product_id: u64) -> laravel::Result<Product> {
    Product::query()
        .filter(Product::id.eq(product_id))
        .lock_for_update()
        .first_or_fail()
        .await
}
