use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};

use laravel::time::civil::Date;
use serde_json::{Value, json};

use crate::models::{
    Branch, DebtPayment, Expense, PaymentMethod, Product, Transaction, TransactionReturn, TransactionStatus,
};
use crate::support::clock::StoreClock;

struct Dataset {
    transactions: Vec<Transaction>,
    returns: Vec<TransactionReturn>,
    expenses: Vec<Expense>,
    debt_payments: Vec<DebtPayment>,
    return_methods: HashMap<u64, PaymentMethod>,
    product_categories: HashMap<u64, Option<String>>,
}

async fn load(from: Date, to: Date) -> laravel::Result<Dataset> {
    let clock = StoreClock::load().await?;
    let (start, end) = clock.days(from, to)?;

    let transactions: Vec<Transaction> = Transaction::query()
        .filter(
            Transaction::branch_id.eq(Branch::current_id())
                & Transaction::status.eq(TransactionStatus::Completed)
                & Transaction::created_at.ge(start)
                & Transaction::created_at.lt(end),
        )
        .with((Transaction::user, Transaction::items, Transaction::payments))
        .order_by(Transaction::created_at)
        .order_by(Transaction::id)
        .get()
        .await?;

    let returns: Vec<TransactionReturn> = TransactionReturn::query()
        .filter(
            TransactionReturn::branch_id.eq(Branch::current_id())
                & TransactionReturn::created_at.ge(start)
                & TransactionReturn::created_at.lt(end),
        )
        .with(TransactionReturn::items)
        .order_by(TransactionReturn::id)
        .get()
        .await?;

    let return_tx_ids: Vec<u64> = returns
        .iter()
        .map(|transaction_return| transaction_return.transaction_id)
        .collect();
    let return_methods: HashMap<u64, PaymentMethod> = if return_tx_ids.is_empty() {
        HashMap::new()
    } else {
        Transaction::query()
            .filter(Transaction::id.is_in(&return_tx_ids))
            .get()
            .await?
            .into_iter()
            .map(|transaction| (transaction.id, transaction.payment_method))
            .collect()
    };

    let expenses: Vec<Expense> = Expense::query()
        .filter(Expense::branch_id.eq(Branch::current_id()) & Expense::date.ge(from) & Expense::date.le(to))
        .get()
        .await?;

    let debt_payments: Vec<DebtPayment> = DebtPayment::query()
        .filter(
            DebtPayment::branch_id.eq(Branch::current_id())
                & DebtPayment::created_at.ge(start)
                & DebtPayment::created_at.lt(end),
        )
        .get()
        .await?;

    let mut product_ids: Vec<u64> = Vec::new();

    for transaction in &transactions {
        for item in &transaction.items {
            if item.product_category.as_deref().is_none_or(str::is_empty) {
                product_ids.push(item.product_id);
            }
        }
    }

    let product_categories: HashMap<u64, Option<String>> = if product_ids.is_empty() {
        HashMap::new()
    } else {
        Product::query()
            .filter(Product::id.is_in(&product_ids))
            .get()
            .await?
            .into_iter()
            .map(|product| (product.id, product.category))
            .collect()
    };

    Ok(Dataset {
        transactions,
        returns,
        expenses,
        debt_payments,
        return_methods,
        product_categories,
    })
}

struct ReturnTotals {
    gross: i64,
    discount: i64,
    tax: i64,
    refund: i64,
    cost: i64,
    qty: i64,
}

fn return_totals(returns: &[TransactionReturn]) -> ReturnTotals {
    let mut totals = ReturnTotals {
        gross: 0,
        discount: 0,
        tax: 0,
        refund: 0,
        cost: 0,
        qty: 0,
    };

    for transaction_return in returns {
        totals.gross += transaction_return.gross_amount;
        totals.discount += transaction_return.discount_share;
        totals.tax += transaction_return.tax_share;
        totals.refund += transaction_return.refund_total;
        totals.cost += transaction_return.cost_total;

        for item in &transaction_return.items {
            totals.qty += item.qty;
        }
    }

    totals
}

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

/// Sales & gross profit report matching SalesReportService::build.
pub async fn sales_report(from: Date, to: Date) -> laravel::Result<Value> {
    let clock = StoreClock::load().await?;
    let data = load(from, to).await?;
    let returns = return_totals(&data.returns);

    let revenue = data.transactions.iter().map(|t| t.total).sum::<i64>() - returns.refund;
    let gross = data.transactions.iter().map(|t| t.subtotal).sum::<i64>() - returns.gross;
    let discount = data.transactions.iter().map(|t| t.discount).sum::<i64>() - returns.discount;
    let tax = data.transactions.iter().map(|t| t.tax).sum::<i64>() - returns.tax;
    let count = data.transactions.len() as i64;
    let items_sold = data
        .transactions
        .iter()
        .flat_map(|t| t.items.iter())
        .map(|item| item.qty)
        .sum::<i64>()
        - returns.qty;
    let cost = data
        .transactions
        .iter()
        .flat_map(|t| t.items.iter())
        .map(|item| item.cost * item.qty)
        .sum::<i64>()
        - returns.cost;
    let net_sales = gross - discount;
    let profit = net_sales - cost;
    let expenses_total: i64 = data.expenses.iter().map(|expense| expense.amount).sum();

    let margin = if net_sales > 0 {
        (profit as f64 / net_sales as f64 * 1000.0).round() / 10.0
    } else {
        0.0
    };

    let summary = json!({
        "revenue": revenue,
        "gross": gross,
        "discount": discount,
        "tax": tax,
        "returns": returns.refund,
        "returns_count": data.returns.len(),
        "count": count,
        "items_sold": items_sold,
        "cost": cost,
        "profit": profit,
        "expenses": expenses_total,
        "net_profit": profit - expenses_total,
        "average": if count > 0 { (revenue as f64 / count as f64).round() as i64 } else { 0 },
        "margin": margin,
    });

    // Daily series.
    let mut daily_totals: BTreeMap<Date, (i64, i64)> = BTreeMap::new(); // date -> (sum total, count)
    for transaction in &data.transactions {
        let entry = daily_totals.entry(clock.date_of(transaction.created_at)).or_default();
        entry.0 += transaction.total;
        entry.1 += 1;
    }

    let mut daily_returns: BTreeMap<Date, i64> = BTreeMap::new();
    for transaction_return in &data.returns {
        *daily_returns
            .entry(clock.date_of(transaction_return.created_at))
            .or_default() += transaction_return.refund_total;
    }

    let mut daily_expenses: BTreeMap<Date, i64> = BTreeMap::new();
    for expense in &data.expenses {
        *daily_expenses.entry(expense.date).or_default() += expense.amount;
    }

    let mut daily: Vec<Value> = Vec::new();
    let mut cursor = from;

    while cursor <= to {
        let (total, day_count) = daily_totals.get(&cursor).copied().unwrap_or((0, 0));

        daily.push(json!({
            "date": cursor.to_string(),
            "total": total - daily_returns.get(&cursor).copied().unwrap_or(0),
            "expenses": daily_expenses.get(&cursor).copied().unwrap_or(0),
            "count": day_count,
        }));

        cursor = cursor.tomorrow()?;
    }

    let daily_total: i64 = daily.iter().map(|row| row["total"].as_i64().unwrap_or(0)).sum();
    let chart_days: Vec<Value> = daily.iter().rev().take(31).rev().cloned().collect();

    // Returned quantities/revenue grouped by product name and by category.
    struct ReturnAgg {
        qty: i64,
        revenue: i64,
        cost: i64,
    }

    let mut returned_by_product: HashMap<String, ReturnAgg> = HashMap::new();
    let mut returned_by_category: HashMap<String, ReturnAgg> = HashMap::new();
    let mut item_returns: HashMap<u64, (i64, i64, i64)> = HashMap::new(); // transaction_item_id -> (qty, subtotal, discount)
    let mut category_by_item: HashMap<u64, String> = HashMap::new();

    for transaction in &data.transactions {
        for item in &transaction.items {
            let category = item_category(&data, item);
            category_by_item.insert(item.id, category);
        }
    }

    for transaction_return in &data.returns {
        for item in &transaction_return.items {
            let entry = returned_by_product
                .entry(item.product_name.clone())
                .or_insert(ReturnAgg {
                    qty: 0,
                    revenue: 0,
                    cost: 0,
                });
            entry.qty += item.qty;
            entry.revenue += item.subtotal - item.discount_share;
            entry.cost += item.cost * item.qty;

            let category = category_by_item
                .get(&item.transaction_item_id)
                .cloned()
                .unwrap_or_else(|| "Tanpa kategori".into());
            let entry = returned_by_category.entry(category).or_insert(ReturnAgg {
                qty: 0,
                revenue: 0,
                cost: 0,
            });
            entry.qty += item.qty;
            entry.revenue += item.subtotal - item.discount_share;
            entry.cost += item.cost * item.qty;

            let item_entry = item_returns.entry(item.transaction_item_id).or_default();
            item_entry.0 += item.qty;
            item_entry.1 += item.subtotal;
            item_entry.2 += item.discount_share;
        }
    }

    // Top products.
    struct ProductAgg {
        qty: i64,
        revenue: i64,
        profit: i64,
    }

    let mut product_aggs: HashMap<String, ProductAgg> = HashMap::new();
    let mut category_aggs: HashMap<String, ProductAgg> = HashMap::new();
    let mut cashier_aggs: HashMap<String, (i64, i64)> = HashMap::new();
    let mut order_type_aggs: HashMap<String, (i64, i64)> = HashMap::new();
    let mut payment_aggs: HashMap<String, (Vec<u64>, i64)> = HashMap::new();

    for transaction in &data.transactions {
        for item in &transaction.items {
            let net = item.subtotal - item.discount;
            let item_profit = net - item.cost * item.qty;

            let entry = product_aggs.entry(item.product_name.clone()).or_insert(ProductAgg {
                qty: 0,
                revenue: 0,
                profit: 0,
            });
            entry.qty += item.qty;
            entry.revenue += net;
            entry.profit += item_profit;

            let category = item_category(&data, item);
            let entry = category_aggs.entry(category).or_insert(ProductAgg {
                qty: 0,
                revenue: 0,
                profit: 0,
            });
            entry.qty += item.qty;
            entry.revenue += net;
            entry.profit += item_profit;
        }

        let cashier = cashier_aggs.entry(transaction.user.name.clone()).or_default();
        cashier.0 += 1;
        cashier.1 += transaction.total;

        let order_type = order_type_aggs
            .entry(transaction.order_type.label().to_owned())
            .or_default();
        order_type.0 += 1;
        order_type.1 += transaction.total;

        for payment in &transaction.payments {
            let entry = payment_aggs
                .entry(payment.method.label().to_owned())
                .or_insert((Vec::new(), 0));
            if !entry.0.contains(&transaction.id) {
                entry.0.push(transaction.id);
            }
            entry.1 += payment.amount;
        }
    }

    let mut top_products = product_aggs
        .into_iter()
        .map(|(name, agg)| {
            let returned = returned_by_product.get(&name);
            let qty = agg.qty - returned.map(|r| r.qty).unwrap_or(0);
            let revenue = agg.revenue - returned.map(|r| r.revenue).unwrap_or(0);
            let profit = agg.profit - (returned.map(|r| r.revenue - r.cost).unwrap_or(0));
            (name, qty, revenue, profit)
        })
        .filter(|(_, qty, _, _)| *qty > 0)
        .collect::<Vec<_>>();
    top_products.sort_by_key(|item| Reverse(item.1));
    top_products.truncate(8);

    let top_products: Vec<Value> = top_products
        .into_iter()
        .map(|(name, qty, revenue, profit)| {
            json!({
                "product_name": name,
                "qty_sum": qty,
                "revenue": revenue,
                "profit": profit,
            })
        })
        .collect();

    let mut by_category: Vec<(String, ProductAgg)> = category_aggs
        .into_iter()
        .map(|(category, agg)| {
            let returned = returned_by_category.get(&category);
            (
                category,
                ProductAgg {
                    qty: agg.qty - returned.map(|r| r.qty).unwrap_or(0),
                    revenue: agg.revenue - returned.map(|r| r.revenue).unwrap_or(0),
                    profit: agg.profit - (returned.map(|r| r.revenue - r.cost).unwrap_or(0)),
                },
            )
        })
        .filter(|(_, agg)| agg.qty > 0)
        .collect();
    by_category.sort_by_key(|item| Reverse(item.1.revenue));

    let category_revenue_total = by_category.iter().map(|(_, agg)| agg.revenue).sum::<i64>().max(1);

    let by_category: Vec<Value> = by_category
        .into_iter()
        .map(|(category, agg)| {
            let share = (agg.revenue as f64 / category_revenue_total as f64 * 1000.0).round() / 10.0;

            json!({
                "category": category,
                "qty_sum": agg.qty,
                "revenue": agg.revenue,
                "profit": agg.profit,
                "share": share,
            })
        })
        .collect();

    let mut by_cashier: Vec<(String, i64, i64)> = cashier_aggs
        .into_iter()
        .map(|(name, (count, total))| (name, count, total))
        .collect();
    by_cashier.sort_by_key(|item| Reverse(item.2));
    let by_cashier: Vec<Value> = by_cashier
        .into_iter()
        .map(|(cashier, trx_count, total)| json!({ "cashier": cashier, "trx_count": trx_count, "total": total }))
        .collect();

    let mut by_order_type: Vec<(String, i64, i64)> = order_type_aggs
        .into_iter()
        .map(|(label, (count, total))| (label, count, total))
        .collect();
    by_order_type.sort_by_key(|item| Reverse(item.2));
    let by_order_type: Vec<Value> = by_order_type
        .into_iter()
        .map(|(label, trx_count, total)| json!({ "order_type": label, "trx_count": trx_count, "total": total }))
        .collect();

    // Payment methods net of returns and cash change.
    let mut returns_by_method: HashMap<String, i64> = HashMap::new();
    for transaction_return in &data.returns {
        let Some(method) = data.return_methods.get(&transaction_return.transaction_id) else {
            continue;
        };
        let cash = transaction_return.cash_refund(*method);
        let debt = transaction_return.debt_reduction;

        for (label, amount) in [
            (PaymentMethod::Cash.label(), cash),
            (PaymentMethod::Credit.label(), debt),
            (method.label(), transaction_return.refund_total - cash - debt),
        ] {
            *returns_by_method.entry(label.to_owned()).or_default() += amount;
        }
    }

    let cash_change: i64 = data.transactions.iter().map(|transaction| transaction.change).sum();

    let mut by_payment_method: Vec<(String, i64, i64)> = payment_aggs
        .into_iter()
        .map(|(label, (tx_ids, total))| {
            let mut deduction = returns_by_method.get(&label).copied().unwrap_or(0);
            if label == "Tunai" {
                deduction += cash_change;
            }
            (label, tx_ids.len() as i64, total - deduction)
        })
        .collect();
    by_payment_method.sort_by_key(|item| Reverse(item.2));
    let by_payment_method: Vec<Value> = by_payment_method
        .into_iter()
        .map(|(label, trx_count, total)| json!({ "payment_method": label, "trx_count": trx_count, "total": total }))
        .collect();

    let mut expense_by_category: HashMap<String, i64> = HashMap::new();
    for expense in &data.expenses {
        *expense_by_category
            .entry(expense.category_label().to_owned())
            .or_default() += expense.amount;
    }
    let mut expenses_by_category: Vec<(String, i64)> = expense_by_category.into_iter().collect();
    expenses_by_category.sort_by_key(|item| Reverse(item.1));
    let expenses_by_category: Vec<Value> = expenses_by_category
        .into_iter()
        .map(|(category, total)| json!({ "category": category, "total": total }))
        .collect();

    Ok(json!({
        "summary": summary,
        "daily": daily,
        "chartDays": chart_days,
        "dailyTotal": daily_total,
        "topProducts": top_products,
        "byCategory": by_category,
        "byOrderType": by_order_type,
        "byCashier": by_cashier,
        "byPaymentMethod": by_payment_method,
        "expensesByCategory": expenses_by_category,
    }))
}

fn item_category(data: &Dataset, item: &crate::models::TransactionItem) -> String {
    if let Some(category) = item.product_category.as_deref().filter(|category| !category.is_empty()) {
        return category.to_owned();
    }

    if let Some(category) = data
        .product_categories
        .get(&item.product_id)
        .and_then(|category| category.clone())
        .filter(|category| !category.is_empty())
    {
        return category;
    }

    "Tanpa kategori".to_owned()
}

/// Every active branch side by side, each counted by its own clock. Empty with a single branch.
pub async fn by_branch(from: Date, to: Date) -> laravel::Result<Vec<Value>> {
    if !Branch::has_several().await? {
        return Ok(Vec::new());
    }

    let mut rows = Vec::new();

    for branch in Branch::query()
        .filter(Branch::active())
        .order_by(Branch::id)
        .get()
        .await?
    {
        let (start, end) = StoreClock::at(&branch).await?.days(from, to)?;
        let sales = || {
            Transaction::query().filter(
                Transaction::branch_id.eq(branch.id)
                    & Transaction::status.eq(TransactionStatus::Completed)
                    & Transaction::created_at.ge(start)
                    & Transaction::created_at.lt(end),
            )
        };
        let sold = sales().sum(Transaction::total).await?.unwrap_or(0);
        let refunded = TransactionReturn::query()
            .filter(
                TransactionReturn::branch_id.eq(branch.id)
                    & TransactionReturn::created_at.ge(start)
                    & TransactionReturn::created_at.lt(end),
            )
            .sum(TransactionReturn::refund_total)
            .await?
            .unwrap_or(0);
        let expenses = Expense::query()
            .filter(Expense::branch_id.eq(branch.id) & Expense::date.ge(from) & Expense::date.le(to))
            .sum(Expense::amount)
            .await?
            .unwrap_or(0);

        rows.push(json!({
            "id": branch.id,
            "name": branch.name,
            "count": sales().count().await?,
            "revenue": sold - refunded,
            "expenses": expenses,
        }));
    }

    Ok(rows)
}

/// Rows for the CSV export, already net of returns. Fully returned items are skipped.
pub async fn export_rows(from: Date, to: Date) -> laravel::Result<Vec<Vec<String>>> {
    let clock = StoreClock::load().await?;
    let (start, end) = clock.days(from, to)?;

    let transactions: Vec<Transaction> = Transaction::query()
        .filter(
            Transaction::branch_id.eq(Branch::current_id())
                & Transaction::status.eq(TransactionStatus::Completed)
                & Transaction::created_at.ge(start)
                & Transaction::created_at.lt(end),
        )
        .with((Transaction::user, Transaction::items))
        .order_by(Transaction::created_at)
        .order_by(Transaction::id)
        .get()
        .await?;

    let returns: Vec<TransactionReturn> = TransactionReturn::query()
        .filter(
            TransactionReturn::branch_id.eq(Branch::current_id())
                & TransactionReturn::created_at.ge(start)
                & TransactionReturn::created_at.lt(end),
        )
        .with(TransactionReturn::items)
        .get()
        .await?;

    let mut returned: HashMap<u64, (i64, i64, i64)> = HashMap::new();

    for transaction_return in &returns {
        for item in &transaction_return.items {
            let entry = returned.entry(item.transaction_item_id).or_default();
            entry.0 += item.qty;
            entry.1 += item.subtotal;
            entry.2 += item.discount_share;
        }
    }

    let mut rows: Vec<Vec<String>> = Vec::new();

    for transaction in &transactions {
        for item in &transaction.items {
            let (returned_qty, returned_subtotal, returned_discount) =
                returned.get(&item.id).copied().unwrap_or((0, 0, 0));
            let qty_net = item.qty - returned_qty;

            if qty_net <= 0 {
                continue;
            }

            let subtotal_net = item.subtotal - returned_subtotal;
            let discount_net = item.discount - returned_discount;
            let profit = subtotal_net - discount_net - item.cost * qty_net;

            rows.push(vec![
                transaction.receipt_no.clone(),
                format!(
                    "{} {}",
                    clock.date_of(transaction.created_at),
                    clock.time(transaction.created_at)
                ),
                transaction.user.name.clone(),
                transaction.payment_method.label().to_owned(),
                item.product_name.clone(),
                item.product_category.clone().unwrap_or_default(),
                item.price.to_string(),
                item.cost.to_string(),
                qty_net.to_string(),
                discount_net.to_string(),
                subtotal_net.to_string(),
                profit.to_string(),
            ]);
        }
    }

    Ok(rows)
}

pub fn csv_field(value: &str) -> String {
    let needs_quotes = value
        .chars()
        .any(|character| matches!(character, ',' | ';' | '"' | '\n' | '\r' | '\t' | ' '));

    if needs_quotes {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

pub fn csv_line(fields: &[String]) -> String {
    fields
        .iter()
        .map(|field| csv_field(field))
        .collect::<Vec<_>>()
        .join(",")
}

pub const EXPORT_HEADERS: [&str; 12] = [
    "No. Struk",
    "Tanggal",
    "Kasir",
    "Metode",
    "Produk",
    "Kategori",
    "Harga",
    "Modal",
    "Qty",
    "Diskon Item",
    "Subtotal",
    "Laba",
];

/// Daily cash flow report matching CashFlowReportService::build.
pub async fn cash_flow(from: Date, to: Date) -> laravel::Result<Value> {
    let clock = StoreClock::load().await?;
    let data = load(from, to).await?;

    let expenses_total: i64 = data.expenses.iter().map(|expense| expense.amount).sum();
    let cash_expenses_total: i64 = data
        .expenses
        .iter()
        .filter(|expense| expense.is_cash())
        .map(|expense| expense.amount)
        .sum();

    let mut summary = json!({
        "cash_in": 0,
        "non_cash_in": 0,
        "credit_sales": 0,
        "debt_paid": 0,
        "cash_refund": 0,
        "non_cash_refund": 0,
        "expenses": expenses_total,
        "cash_expenses": cash_expenses_total,
        "non_cash_expenses": expenses_total - cash_expenses_total,
        "net": 0,
        "net_after_expenses": 0,
        "sales_count": data.transactions.len() as i64,
    });

    let mut by_method: HashMap<String, i64> = HashMap::new();
    let mut daily: Vec<Value> = Vec::new();

    let mut cursor = from;
    while cursor <= to {
        let mut cash_in = 0;
        let mut non_cash_in = 0;
        let mut cash_change = 0;
        let mut credit_sales = 0;
        let mut debt_paid = 0;

        for transaction in data
            .transactions
            .iter()
            .filter(|t| clock.date_of(t.created_at) == cursor)
        {
            cash_change += transaction.change;

            for payment in &transaction.payments {
                if payment.method == PaymentMethod::Credit {
                    credit_sales += payment.amount;
                    continue;
                }

                if payment.method == PaymentMethod::Cash {
                    cash_in += payment.amount;
                } else {
                    non_cash_in += payment.amount;
                }

                *by_method.entry(payment.method.label().to_owned()).or_default() += payment.amount;
            }
        }

        cash_in = (cash_in - cash_change).max(0);

        for payment in data
            .debt_payments
            .iter()
            .filter(|payment| clock.date_of(payment.created_at) == cursor)
        {
            if payment.method == PaymentMethod::Cash {
                cash_in += payment.amount;
            } else {
                non_cash_in += payment.amount;
            }

            debt_paid += payment.amount;
            *by_method.entry(payment.method.label().to_owned()).or_default() += payment.amount;
        }

        let mut cash_refund = 0;
        let mut non_cash_refund = 0;

        for transaction_return in data.returns.iter().filter(|r| clock.date_of(r.created_at) == cursor) {
            let cash = data
                .return_methods
                .get(&transaction_return.transaction_id)
                .map(|method| transaction_return.cash_refund(*method))
                .unwrap_or(0);

            cash_refund += cash;
            non_cash_refund += transaction_return.refund_total - transaction_return.debt_reduction - cash;
        }

        let day_expense_rows: Vec<&Expense> = data.expenses.iter().filter(|e| e.date == cursor).collect();
        let day_expenses: i64 = day_expense_rows.iter().map(|expense| expense.amount).sum();
        let day_cash_expenses: i64 = day_expense_rows
            .iter()
            .filter(|expense| expense.is_cash())
            .map(|expense| expense.amount)
            .sum();
        let net = (cash_in - cash_refund) + (non_cash_in - non_cash_refund);

        for (key, value) in [
            ("cash_in", cash_in),
            ("non_cash_in", non_cash_in),
            ("credit_sales", credit_sales),
            ("debt_paid", debt_paid),
            ("cash_refund", cash_refund),
            ("non_cash_refund", non_cash_refund),
            ("net", net),
            ("net_after_expenses", net - day_expenses),
        ] {
            let current = summary[key].as_i64().unwrap_or(0);
            summary[key] = json!(current + value);
        }

        daily.push(json!({
            "date": cursor.to_string(),
            "label": day_label(cursor),
            "cash_in": cash_in,
            "non_cash_in": non_cash_in,
            "cash_refund": cash_refund,
            "non_cash_refund": non_cash_refund,
            "expenses": day_expenses,
            "cash_expenses": day_cash_expenses,
            "non_cash_expenses": day_expenses - day_cash_expenses,
            "net": net,
            "net_after_expenses": net - day_expenses,
        }));

        cursor = cursor.tomorrow()?;
    }

    let mut method_rows: Vec<(String, i64)> = by_method.into_iter().collect();
    method_rows.sort_by_key(|item| Reverse(item.1));
    let by_method: Vec<Value> = method_rows
        .into_iter()
        .map(|(method, total)| json!({ "method": method, "total": total }))
        .collect();

    let mut category_totals: HashMap<String, i64> = HashMap::new();
    for expense in &data.expenses {
        *category_totals.entry(expense.category_label().to_owned()).or_default() += expense.amount;
    }
    let mut category_rows: Vec<(String, i64)> = category_totals.into_iter().collect();
    category_rows.sort_by_key(|item| Reverse(item.1));
    let by_category: Vec<Value> = category_rows
        .into_iter()
        .map(|(category, total)| json!({ "category": category, "total": total }))
        .collect();

    Ok(json!({
        "summary": summary,
        "daily": daily,
        "byMethod": by_method,
        "byCategory": by_category,
    }))
}
