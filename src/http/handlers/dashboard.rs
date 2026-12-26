use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde_json::json;

use crate::actions::{expiry, stock};
use crate::models::{
    Branch, Product, Role, Setting, StockTransfer, Transaction, TransactionReturn, TransactionStatus, User,
};
use crate::support::clock::StoreClock;
use crate::support::money;

fn day_label(date: Date) -> &'static str {
    match date.weekday().to_monday_zero_offset() {
        0 => "Sen",
        1 => "Sel",
        2 => "Rab",
        3 => "Kam",
        4 => "Jum",
        5 => "Sab",
        _ => "Min",
    }
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let clock = StoreClock::load().await?;
    let today = clock.today();
    let yesterday = today.yesterday()?;
    let week_start = today.minus(6.days());

    let (range_start, range_end) = clock.days(week_start, today)?;

    let transactions: Vec<Transaction> = Transaction::query()
        .filter(Transaction::branch_id.eq(Branch::current_id()))
        .filter(
            Transaction::status.eq(TransactionStatus::Completed)
                & Transaction::created_at.ge(range_start)
                & Transaction::created_at.lt(range_end),
        )
        .with(Transaction::items)
        .get()
        .await?;

    let returns: Vec<TransactionReturn> = TransactionReturn::query()
        .filter(TransactionReturn::branch_id.eq(Branch::current_id()))
        .filter(TransactionReturn::created_at.ge(range_start) & TransactionReturn::created_at.lt(range_end))
        .with(TransactionReturn::items)
        .get()
        .await?;

    let sales_on = |date: Date| -> i64 {
        let sold: i64 = transactions
            .iter()
            .filter(|transaction| clock.date_of(transaction.created_at) == date)
            .map(|transaction| transaction.total)
            .sum();
        let refunded: i64 = returns
            .iter()
            .filter(|transaction_return| clock.date_of(transaction_return.created_at) == date)
            .map(|transaction_return| transaction_return.refund_total)
            .sum();

        sold - refunded
    };

    let sales_today = sales_on(today);
    let sales_yesterday = sales_on(yesterday);

    let trx_today = transactions
        .iter()
        .filter(|transaction| clock.date_of(transaction.created_at) == today)
        .count() as i64;

    let returned_items_today: i64 = returns
        .iter()
        .filter(|transaction_return| clock.date_of(transaction_return.created_at) == today)
        .flat_map(|transaction_return| transaction_return.items.iter())
        .map(|item| item.qty)
        .sum();
    let items_sold_today = (transactions
        .iter()
        .filter(|transaction| clock.date_of(transaction.created_at) == today)
        .flat_map(|transaction| transaction.items.iter())
        .map(|item| item.qty)
        .sum::<i64>()
        - returned_items_today)
        .max(0);

    let levels = stock::levels().await?;
    let active_products: Vec<Product> = Product::query()
        .filter(Product::active())
        .get()
        .await?
        .into_iter()
        .map(|product| levels.apply(product))
        .collect();
    let low_stock = active_products
        .iter()
        .filter(|product| product.stock <= product.stock_alert)
        .count();

    let sales_trend_label = if sales_yesterday > 0 {
        let trend = ((sales_today - sales_yesterday) as f64 / sales_yesterday as f64 * 100.0).round() as i64;
        format!("{}{}% dari kemarin", if trend >= 0 { "+" } else { "" }, trend)
    } else if sales_today > 0 {
        "mulai dari nol".to_owned()
    } else {
        "belum ada penjualan".to_owned()
    };

    let stats = json!([
        {
            "label": "Penjualan hari ini",
            "value": money::rupiah(sales_today),
            "change": sales_trend_label,
            "up": sales_today >= sales_yesterday,
            "icon": "wallet",
        },
        {
            "label": "Transaksi hari ini",
            "value": money::number(trx_today),
            "change": if trx_today > 0 { format!("{trx_today} struk tercetak") } else { "belum ada transaksi".to_owned() },
            "up": trx_today > 0,
            "icon": "receipt",
        },
        {
            "label": "Produk terjual",
            "value": money::number(items_sold_today),
            "change": if items_sold_today > 0 { "item terjual hari ini" } else { "belum ada penjualan" },
            "up": items_sold_today > 0,
            "icon": "box",
        },
        {
            "label": "Stok menipis",
            "value": format!("{low_stock} produk"),
            "change": if low_stock > 0 { "perlu restock" } else { "semua aman" },
            "up": low_stock == 0,
            "icon": "alert",
        },
    ]);

    // Weekly totals (7 days ending today) net of returns.
    let mut daily_totals: HashMap<Date, i64> = HashMap::new();
    let mut daily_returns: HashMap<Date, i64> = HashMap::new();

    for transaction in &transactions {
        *daily_totals.entry(clock.date_of(transaction.created_at)).or_default() += transaction.total;
    }

    for transaction_return in &returns {
        *daily_returns
            .entry(clock.date_of(transaction_return.created_at))
            .or_default() += transaction_return.refund_total;
    }

    let mut weekly = Vec::new();
    let mut cursor = week_start;

    while cursor <= today {
        let total = daily_totals.get(&cursor).copied().unwrap_or(0) - daily_returns.get(&cursor).copied().unwrap_or(0);

        weekly.push(json!({
            "day": day_label(cursor),
            "total": total.max(0),
            "is_today": cursor == today,
        }));

        cursor = cursor.tomorrow()?;
    }

    let weekly_total: i64 = weekly.iter().map(|row| row["total"].as_i64().unwrap_or(0)).sum();

    // Best sellers in the last 7 days.
    let mut product_aggs: HashMap<String, (i64, i64)> = HashMap::new();

    for item in transactions.iter().flat_map(|transaction| transaction.items.iter()) {
        let entry = product_aggs.entry(item.product_name.clone()).or_default();
        entry.0 += item.qty;
        entry.1 += item.subtotal - item.discount;
    }

    let mut top_products: Vec<(String, i64, i64)> = product_aggs
        .into_iter()
        .map(|(name, (qty, revenue))| (name, qty, revenue))
        .collect();
    top_products.sort_by_key(|item| std::cmp::Reverse(item.1));
    top_products.truncate(4);

    let top_products: Vec<serde_json::Value> = top_products
        .into_iter()
        .map(|(name, qty, revenue)| json!({ "product_name": name, "qty_sum": qty, "revenue": revenue }))
        .collect();

    let latest_transactions: Vec<serde_json::Value> = Transaction::query()
        .filter(Transaction::branch_id.eq(Branch::current_id()))
        .with_count(Transaction::items)
        .latest(Transaction::created_at)
        .limit(5)
        .get()
        .await?
        .iter()
        .map(|transaction| {
            json!({
                "id": transaction.id,
                "receipt_no": transaction.receipt_no,
                "created_at": clock.stamp(transaction.created_at),
                "total": transaction.total,
                "items_count": transaction.items.count(),
                "status": transaction.status,
                "payment_method_label": transaction.payment_method.label(),
            })
        })
        .collect();

    let mut low_products: Vec<&Product> = active_products
        .iter()
        .filter(|product| product.stock <= product.stock_alert)
        .collect();
    low_products.sort_by_key(|product| product.stock);
    low_products.truncate(5);

    let low_stock_products: Vec<serde_json::Value> = low_products
        .iter()
        .map(|product| {
            json!({
                "id": product.id,
                "name": product.name,
                "sku": product.sku,
                "stock": product.stock,
                "stock_alert": product.stock_alert,
            })
        })
        .collect();

    let expiry = if user.is_admin() {
        let left = expiry::remaining().await?;
        let count = |matches: fn(i32) -> bool| {
            left.iter()
                .filter(|(batch, _)| matches((batch.expires_at - today).get_days()))
                .count()
        };

        Some(json!({
            "expired": count(|days| days < 0),
            "soon": count(|days| (0..=expiry::WARNING_DAYS).contains(&days)),
            "days": expiry::WARNING_DAYS,
        }))
    } else {
        None
    };

    let setup = if user.is_admin() { setup_steps().await? } else { None };

    Ok(inertia::render(
        "Dashboard",
        props! {
            setup,
            stats,
            expiry,
            incoming => StockTransfer::query()
                .filter(StockTransfer::on_the_way() & StockTransfer::to_branch_id.eq(Branch::current_id()))
                .count()
                .await?,
            weekly,
            weeklyTotal => weekly_total,
            topProducts => top_products,
            latestTransactions => latest_transactions,
            lowStockProducts => low_stock_products,
        },
    ))
}

/// What a new shop still has to fill in. Gone for good after the first sale.
async fn setup_steps() -> laravel::Result<Option<serde_json::Value>> {
    if Transaction::query().exists().await? {
        return Ok(None);
    }

    let store_named = Setting::get("store_name")
        .await?
        .is_some_and(|name| !name.trim().is_empty());

    Ok(Some(json!({
        "store": store_named,
        "products": Product::query().exists().await?,
        "cashier": User::query().filter(User::role.eq(Role::Kasir) & User::active.eq(true)).exists().await?,
    })))
}
