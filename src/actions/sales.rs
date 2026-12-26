use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use laravel::db;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::{modifiers, stock};
use crate::models::{
    Branch, Customer, ModifierSnapshot, OrderType, PaymentMethod, Product, Setting, Transaction, TransactionPayment,
    User, Voucher,
};
use crate::support::clock::StoreClock;

const RECEIPT_ATTEMPTS: u32 = 5;

/// One cart line as the cashier sent it, after duplicate lines have been merged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaleLine {
    pub product_id: u64,
    pub qty: i64,
    pub discount: i64,
    pub note: Option<String>,
    pub modifier_ids: Vec<u64>,
    /// Required modifier groups are enforced unless a line opts out (exchange replacements).
    pub enforce_required_modifiers: bool,
}

impl Default for SaleLine {
    fn default() -> Self {
        Self::new(0, 0, 0)
    }
}

impl SaleLine {
    pub fn new(product_id: u64, qty: i64, discount: i64) -> Self {
        Self {
            product_id,
            qty,
            discount,
            note: None,
            modifier_ids: Vec::new(),
            enforce_required_modifiers: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Payment {
    pub method: PaymentMethod,
    pub amount: i64,
}

/// A checkout from the cashier screen.
#[derive(Clone, Debug)]
pub struct Sale {
    pub lines: Vec<SaleLine>,
    pub cash: i64,
    pub payment_method: PaymentMethod,
    pub discount: i64,
    pub tax_rate: Decimal,
    pub payments: Option<Vec<Payment>>,
    pub order_type: OrderType,
    pub table_number: Option<String>,
    pub customer_name: Option<String>,
    pub order_note: Option<String>,
    pub customer_id: Option<u64>,
    pub redeem_points: i64,
    pub voucher_code: Option<String>,
    pub exchange_of_transaction_id: Option<u64>,
}

impl Sale {
    pub fn new(lines: Vec<SaleLine>, cash: i64, payment_method: PaymentMethod) -> Self {
        Self {
            lines,
            cash,
            payment_method,
            discount: 0,
            tax_rate: Decimal::from(0),
            payments: None,
            order_type: OrderType::DineIn,
            table_number: None,
            customer_name: None,
            order_note: None,
            customer_id: None,
            redeem_points: 0,
            voucher_code: None,
            exchange_of_transaction_id: None,
        }
    }
}

/// Records a sale and takes its items out of stock in a fresh database transaction, retrying
/// when a concurrent sale claims the same receipt number first.
pub async fn create(sale: &Sale, cashier: &User) -> laravel::Result<Transaction> {
    let mut attempt = 1;

    loop {
        match db::transaction(async |_| record(sale, cashier).await).await {
            Err(error) if db::is_unique_violation(&error) && attempt < RECEIPT_ATTEMPTS => {
                tokio::time::sleep(Duration::from_millis(10 * u64::from(attempt))).await;
                attempt += 1;
            }
            result => return result,
        }
    }
}

/// Merges cart lines that share a product, note, and modifier selection.
pub fn merge_lines(lines: impl IntoIterator<Item = SaleLine>) -> Vec<SaleLine> {
    let mut merged: Vec<SaleLine> = Vec::new();

    for mut line in lines {
        line.note = line
            .note
            .map(|note| note.trim().to_owned())
            .filter(|note| !note.is_empty());
        line.modifier_ids = modifiers::normalize(&line.modifier_ids);

        match merged.iter_mut().find(|existing| {
            existing.product_id == line.product_id
                && existing.note == line.note
                && existing.modifier_ids == line.modifier_ids
        }) {
            Some(existing) => {
                existing.qty += line.qty;
                existing.discount += line.discount;
            }
            None => merged.push(line),
        }
    }

    merged
}

struct ItemRow {
    product: Product,
    price: i64,
    modifiers: Option<Vec<ModifierSnapshot>>,
    qty: i64,
    subtotal: i64,
    discount: i64,
    note: Option<String>,
}

/// Records the sale; callers run it inside a database transaction.
async fn record(sale: &Sale, cashier: &User) -> laravel::Result<Transaction> {
    let products = lock_products(&sale.lines).await?;
    let requested = requested_quantities(&sale.lines);

    let mut subtotal = 0;
    let mut item_discount = 0;
    let mut rows: Vec<ItemRow> = Vec::new();

    for line in &sale.lines {
        let product = &products[&line.product_id];
        let resolved = modifiers::resolve(product, &line.modifier_ids, line.enforce_required_modifiers).await?;
        let unit_price = product.price_for(requested[&product.id]) + resolved.extra;
        let line_subtotal = unit_price * line.qty;

        if line.discount > line_subtotal {
            invalid!(items => format!("Diskon item {} melebihi subtotal baris.", product.name));
        }

        subtotal += line_subtotal;
        item_discount += line.discount;
        rows.push(ItemRow {
            product: product.clone(),
            price: unit_price,
            modifiers: resolved.snapshot,
            qty: line.qty,
            subtotal: line_subtotal,
            discount: line.discount,
            note: line.note.clone().filter(|note| !note.trim().is_empty()),
        });
    }

    if sale.discount > subtotal - item_discount {
        invalid!(discount => "Diskon transaksi tidak boleh melebihi subtotal setelah diskon item.");
    }

    // A promo voucher is priced on the spend left after item and transaction discounts.
    let voucher_base = subtotal - item_discount - sale.discount;
    let voucher = match sale
        .voucher_code
        .as_deref()
        .map(str::trim)
        .filter(|code| !code.is_empty())
    {
        Some(code) => {
            let voucher = Voucher::query()
                .filter(Voucher::code.eq(Voucher::normalize_code(code)))
                .lock_for_update()
                .first()
                .await?;

            let Some(voucher) = voucher else {
                invalid!(voucher_code => "Kode voucher tidak ditemukan.");
            };

            if let Some(reason) = voucher.unavailable_reason(voucher_base, StoreClock::load().await?.today()) {
                invalid!(voucher_code => reason);
            }

            Some(voucher)
        }
        None => None,
    };
    let voucher_discount = voucher
        .as_ref()
        .map(|voucher| voucher.discount_for(voucher_base))
        .unwrap_or(0);

    let customer = match sale.customer_id {
        Some(customer_id) => {
            let customer = Customer::query()
                .filter(Customer::id.eq(customer_id))
                .lock_for_update()
                .first()
                .await?;

            let Some(customer) = customer else {
                invalid!(customer_id => "Pelanggan tidak ditemukan.");
            };

            Some(customer)
        }
        None => None,
    };

    // Redeeming loyalty points turns them into a rupiah discount.
    let points_redeemed = sale.redeem_points.max(0);
    let mut points_discount = 0;

    if points_redeemed > 0 {
        let point_value = Setting::loyalty_point_value().await?;

        let Some(customer) = &customer else {
            invalid!(redeem_points => "Pilih pelanggan untuk menukar poin.");
        };

        if point_value == 0 {
            invalid!(redeem_points => "Penukaran poin sedang tidak aktif.");
        }

        if points_redeemed > customer.points {
            invalid!(redeem_points => format!("Poin {} tidak cukup (tersisa {}).", customer.name, customer.points));
        }

        points_discount = points_redeemed * point_value;

        if points_discount > voucher_base - voucher_discount {
            invalid!(redeem_points => "Potongan poin melebihi sisa belanja. Kurangi jumlah poin yang ditukar.");
        }
    }

    // The discount column keeps every discount so that total = subtotal - discount + tax holds.
    let discount = item_discount + sale.discount + voucher_discount + points_discount;
    let tax = tax_for(subtotal - discount, &sale.tax_rate);
    let total = subtotal - discount + tax;
    let settlement = settle(sale, total)?;
    let credit: i64 = settlement
        .payments
        .iter()
        .filter(|payment| payment.method == PaymentMethod::Credit)
        .map(|payment| payment.amount)
        .sum();

    if credit > 0 && customer.is_none() {
        invalid!(customer_id => "Pilih pelanggan dulu untuk mencatat kasbon.");
    }

    let points_earned = points_earned(customer.as_ref(), total - tax).await?;

    let mut transaction = create!(Transaction {
        branch_id: Branch::current_id(),
        receipt_no: next_receipt_no().await?,
        user: cashier,
        subtotal,
        discount,
        tax_rate: &sale.tax_rate,
        tax,
        total,
        cash: settlement.cash,
        change: settlement.change,
        payment_method: settlement.method,
        exchange_of_transaction_id: sale.exchange_of_transaction_id,
        order_type: sale.order_type,
        table_number: some_trimmed(&sale.table_number),
        customer_name: some_trimmed(&sale.customer_name)
            .or_else(|| customer.as_ref().map(|customer| customer.name.clone())),
        order_note: some_trimmed(&sale.order_note),
        customer_id: customer.as_ref().map(|customer| customer.id),
        voucher_id: voucher.as_ref().map(|voucher| voucher.id),
        voucher_code: voucher.as_ref().map(|voucher| voucher.code.clone()),
        voucher_discount,
        points_earned,
        points_redeemed,
        points_discount,
    })
    .await?;
    transaction.customer_id = customer.as_ref().map(|customer| customer.id);
    transaction.voucher_id = voucher.as_ref().map(|voucher| voucher.id);

    if let Some(customer) = customer
        && (points_earned > 0 || points_redeemed > 0 || credit > 0)
    {
        update!(Customer::query().filter(Customer::id.eq(customer.id)) {
            points: customer.points - points_redeemed + points_earned,
            debt: customer.debt + credit,
        })
        .await?;
    }

    if let Some(voucher) = voucher {
        update!(Voucher::query().filter(Voucher::id.eq(voucher.id)) {
            used_count += 1,
        })
        .await?;
    }

    for payment in &settlement.payments {
        create!(TransactionPayment {
            transaction_id: transaction.id,
            method: payment.method,
            amount: payment.amount,
        })
        .await?;
    }

    for row in &rows {
        create!(transaction.items() {
            product_id: row.product.id,
            product_name: &row.product.name,
            product_category: row.product.category.clone(),
            price: row.price,
            cost: row.product.cost,
            qty: row.qty,
            subtotal: row.subtotal,
            discount: row.discount,
            note: row.note.clone(),
            modifiers: row.modifiers.clone(),
        })
        .await?;

        stock::change(row.product.id, -row.qty).await?;
    }

    Transaction::query()
        .with((
            Transaction::user,
            Transaction::items,
            Transaction::payments,
            Transaction::customer,
        ))
        .find_or_fail(transaction.id)
        .await
}

/// Units per product across every line, so different options still add up to a wholesale price.
fn requested_quantities(lines: &[SaleLine]) -> BTreeMap<u64, i64> {
    let mut requested: BTreeMap<u64, i64> = BTreeMap::new();

    for line in lines {
        *requested.entry(line.product_id).or_default() += line.qty;
    }

    requested
}

/// Locks the sale's product rows so concurrent sales can't oversell, and checks each product
/// can cover the total quantity the sale asks for.
async fn lock_products(lines: &[SaleLine]) -> laravel::Result<HashMap<u64, Product>> {
    let requested = requested_quantities(lines);
    let ids: Vec<u64> = requested.keys().copied().collect();

    let locked = Product::query()
        .filter(Product::id.is_in(&ids))
        .order_by(Product::id)
        .lock_for_update()
        .get()
        .await?;
    let levels = stock::levels().await?;
    let products: HashMap<u64, Product> = locked
        .into_iter()
        .map(|product| (product.id, levels.apply(product)))
        .collect();

    for (product_id, qty) in &requested {
        let Some(product) = products.get(product_id) else {
            invalid!(items => "Produk tidak ditemukan.");
        };

        if !product.is_active {
            invalid!(items => format!("Produk {} tidak aktif.", product.name));
        }

        if product.stock < *qty {
            invalid!(items => format!("Stok {} tidak cukup (tersisa {}).", product.name, product.stock));
        }
    }

    Ok(products)
}

/// The tax on an amount, rounded half away from zero to whole rupiah.
pub fn tax_for(amount: i64, rate: &Decimal) -> i64 {
    (Decimal::from(amount) * rate / Decimal::from(100))
        .round(0)
        .to_i64()
        .unwrap_or_default()
}

struct Settlement {
    method: PaymentMethod,
    cash: i64,
    change: i64,
    payments: Vec<Payment>,
}

/// Applies the payment rules: non-cash payments are always exact, and in a split payment only
/// cash can give change.
fn settle(sale: &Sale, total: i64) -> laravel::Result<Settlement> {
    if let Some(payments) = &sale.payments {
        let paid: i64 = payments.iter().map(|payment| payment.amount).sum();
        let non_cash: i64 = payments
            .iter()
            .filter(|payment| payment.method != PaymentMethod::Cash)
            .map(|payment| payment.amount)
            .sum();

        if non_cash > total {
            invalid!(payments => "Pembayaran non-tunai melebihi total belanja.");
        }

        if paid < total {
            invalid!(payments => "Total pembayaran kurang dari total belanja.");
        }

        let first = payments[0].method;
        let method = if payments.iter().all(|payment| payment.method == first) {
            first
        } else {
            PaymentMethod::Mixed
        };

        return Ok(Settlement {
            method,
            cash: paid,
            change: paid - total,
            payments: payments.clone(),
        });
    }

    if sale.payment_method != PaymentMethod::Cash {
        return Ok(Settlement {
            method: sale.payment_method,
            cash: total,
            change: 0,
            payments: vec![Payment {
                method: sale.payment_method,
                amount: total,
            }],
        });
    }

    if sale.cash < total {
        invalid!(cash => "Jumlah tunai kurang dari total belanja.");
    }

    Ok(Settlement {
        method: PaymentMethod::Cash,
        cash: sale.cash,
        change: sale.cash - total,
        payments: vec![Payment {
            method: PaymentMethod::Cash,
            amount: sale.cash,
        }],
    })
}

/// Points earned on net spend (after discounts, before tax).
async fn points_earned(customer: Option<&Customer>, net_spend: i64) -> laravel::Result<i64> {
    let earn_per = Setting::loyalty_earn_per().await?;

    if customer.is_none() || earn_per == 0 || net_spend <= 0 {
        return Ok(0);
    }

    Ok(net_spend / earn_per)
}

fn some_trimmed(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// The next receipt number for today, like `TRX-20261224-0001`.
async fn next_receipt_no() -> laravel::Result<String> {
    let clock = StoreClock::load().await?;
    let prefix = format!("TRX-{}-", clock.now().format("%Y%m%d"));

    let last = Transaction::query()
        .filter(Transaction::receipt_no.starts_with(&prefix))
        .pluck(Transaction::receipt_no)
        .await?
        .iter()
        .filter_map(|receipt_no| receipt_no[prefix.len()..].parse::<u32>().ok())
        .max()
        .unwrap_or(0);

    Ok(format!("{prefix}{:04}", last + 1))
}
