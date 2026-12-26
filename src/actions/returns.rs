use std::collections::HashMap;

use laravel::model::{create, update};
use laravel::validation::invalid;

use crate::actions::debts;
use crate::models::{Product, Transaction, TransactionItem, TransactionReturn, TransactionReturnItem};

struct ReturnLine {
    transaction_item_id: u64,
    product_id: u64,
    product_name: String,
    price: i64,
    cost: i64,
    qty: i64,
    subtotal: i64,
    discount_share: i64,
}

/// Records returned quantities on a locked transaction and puts the stock back.
/// Discounts and tax are shared proportionally; the last return consumes the exact remainder.
pub async fn record(
    locked: &Transaction,
    requested: &[(u64, i64)],
    reason: &str,
    user_id: u64,
) -> laravel::Result<TransactionReturn> {
    let items: Vec<TransactionItem> = TransactionItem::query()
        .filter(TransactionItem::transaction_id.eq(locked.id))
        .order_by(TransactionItem::id)
        .get()
        .await?;

    let existing: Vec<TransactionReturn> = TransactionReturn::query()
        .filter(TransactionReturn::transaction_id.eq(locked.id))
        .with(TransactionReturn::items)
        .get()
        .await?;

    let mut returned_qty: HashMap<u64, i64> = HashMap::new();
    let mut returned_qty_total = 0;
    let mut returned_item_discount_by_item: HashMap<u64, i64> = HashMap::new();
    let mut returned_gross = 0;
    let mut returned_discount = 0;
    let mut returned_tax = 0;
    let mut returned_refund = 0;
    let mut returned_item_discount = 0;

    for existing_return in &existing {
        for return_item in &existing_return.items {
            *returned_qty.entry(return_item.transaction_item_id).or_default() += return_item.qty;
            returned_qty_total += return_item.qty;
            *returned_item_discount_by_item
                .entry(return_item.transaction_item_id)
                .or_default() += return_item.discount_share;
            returned_item_discount += return_item.discount_share;
        }

        returned_gross += existing_return.gross_amount;
        returned_discount += existing_return.discount_share;
        returned_tax += existing_return.tax_share;
        returned_refund += existing_return.refund_total;
    }

    let item_discount_total: i64 = items.iter().map(|item| item.discount).sum();
    let order_discount = (locked.discount - item_discount_total).max(0);

    let mut gross_return = 0;
    let mut cost_return = 0;
    let mut qty_return_sum = 0;
    let mut item_discount_return = 0;
    let mut rows: Vec<ReturnLine> = Vec::new();

    for (item_id, qty) in requested {
        let Some(item) = items.iter().find(|item| item.id == *item_id) else {
            invalid!(items => "Ada barang yang tidak ditemukan pada transaksi ini.");
        };

        let returned_before = *returned_qty.get(item_id).unwrap_or(&0);
        let remaining = item.qty - returned_before;

        if *qty > remaining {
            invalid!(items => format!(
                "Jumlah retur {} melebihi sisa yang bisa diretur ({}).",
                item.product_name, remaining,
            ));
        }

        let already_shared = *returned_item_discount_by_item.get(item_id).unwrap_or(&0);
        let remaining_item_discount = (item.discount - already_shared).max(0);
        let returned_after = returned_before + qty;

        let line_discount_share = if returned_after >= item.qty {
            remaining_item_discount
        } else {
            let proportional = (item.discount as f64 * returned_after as f64 / item.qty as f64).round() as i64;
            (proportional - already_shared).clamp(0, remaining_item_discount)
        };

        gross_return += item.price * qty;
        cost_return += item.cost * qty;
        qty_return_sum += qty;
        item_discount_return += line_discount_share;

        rows.push(ReturnLine {
            transaction_item_id: item.id,
            product_id: item.product_id,
            product_name: item.product_name.clone(),
            price: item.price,
            cost: item.cost,
            qty: *qty,
            subtotal: item.price * qty,
            discount_share: line_discount_share,
        });
    }

    let original_qty_total: i64 = items.iter().map(|item| item.qty).sum();
    let remaining_gross = (locked.subtotal - returned_gross).max(0);
    let remaining_discount = (locked.discount - returned_discount).max(0);
    let remaining_tax = (locked.tax - returned_tax).max(0);
    let remaining_refund = (locked.total - returned_refund).max(0);

    let is_full_return = (returned_qty_total + qty_return_sum) >= original_qty_total;

    let (discount_share, tax_share, refund_total) = if is_full_return {
        gross_return = remaining_gross;

        (remaining_discount, remaining_tax, remaining_refund)
    } else {
        let returned_order_discount = (returned_discount - returned_item_discount).max(0);
        let remaining_order_discount = (order_discount - returned_order_discount).max(0);

        let order_discount_share = if locked.subtotal > 0 {
            let cumulative_gross = returned_gross + gross_return;
            let cumulative_order_discount =
                (order_discount as f64 * cumulative_gross as f64 / locked.subtotal as f64).round() as i64;

            (cumulative_order_discount - returned_order_discount).clamp(0, remaining_order_discount)
        } else {
            0
        };

        let discount_share = item_discount_return + order_discount_share;
        let net_sales = locked.subtotal - locked.discount;
        let tax_share = if net_sales > 0 && locked.tax > 0 {
            let cumulative_net = (returned_gross + gross_return) - (returned_discount + discount_share);
            let cumulative_tax = (locked.tax as f64 * cumulative_net as f64 / net_sales as f64).round() as i64;

            (cumulative_tax - returned_tax).clamp(0, remaining_tax)
        } else {
            0
        };

        let refund_total = ((gross_return - discount_share + tax_share).max(0)).min(remaining_refund);

        (discount_share, tax_share, refund_total)
    };

    let debt_reduction = debts::reduce_for_return(locked, refund_total).await?;

    let transaction_return = create!(TransactionReturn {
        transaction_id: locked.id,
        user_id,
        reason,
        gross_amount: gross_return,
        discount_share,
        tax_share,
        refund_total,
        debt_reduction,
        cost_total: cost_return,
    })
    .await?;

    for row in &rows {
        create!(TransactionReturnItem {
            transaction_return_id: transaction_return.id,
            transaction_item_id: row.transaction_item_id,
            product_id: row.product_id,
            product_name: &row.product_name,
            price: row.price,
            cost: row.cost,
            qty: row.qty,
            subtotal: row.subtotal,
            discount_share: row.discount_share,
        })
        .await?;

        if let Some(product) = Product::query().filter(Product::id.eq(row.product_id)).first().await? {
            update!(Product::query().filter(Product::id.eq(product.id)) {
                stock: product.stock + row.qty,
            })
            .await?;
        }
    }

    let transaction_return = TransactionReturn::query()
        .filter(TransactionReturn::id.eq(transaction_return.id))
        .with(TransactionReturn::items)
        .first_or_fail()
        .await?;

    Ok(transaction_return)
}
