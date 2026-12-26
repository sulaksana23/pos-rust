pub mod receipt;

use std::collections::HashMap;

use laravel::db::{self, Builder};
use laravel::http::StatusCode;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::{ValidRequest, invalid};
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::debts;
use crate::actions::returns;
use crate::actions::sales::{self, Sale, SaleLine};
use crate::models::{
    ActivityLog, Customer, KitchenStatus, KitchenTicket, PaymentMethod, Product, Setting, Transaction, TransactionItem,
    TransactionPolicy, TransactionReturn, TransactionStatus, User, Voucher,
};
use crate::support::clock::StoreClock;

#[laravel::query]
#[derive(Serialize)]
pub struct TransactionFilters {
    #[validate(max_length(64))]
    pub q: Option<String>,
    pub from: Option<Date>,
    pub to: Option<Date>,
}

#[derive(Serialize)]
struct TransactionRow {
    id: u64,
    receipt_no: String,
    created_at: String,
    cashier: String,
    items_count: u64,
    items_qty: i64,
    total: i64,
    payment_method_label: &'static str,
    order_label: String,
    status: TransactionStatus,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<TransactionFilters>,
) -> laravel::Result<Page> {
    let clock = StoreClock::load().await?;
    let (from, to) = date_range(filters.from, filters.to);

    let transactions = matching(&clock, &user, &filters, from, to)?
        .with(Transaction::user)
        .with_count(Transaction::items)
        .with_sum(Transaction::items, TransactionItem::qty)
        .latest(Transaction::created_at)
        .order_by(Transaction::id.desc())
        .paginate(15)
        .await?
        .with_query_string()
        .map(|transaction| TransactionRow {
            id: transaction.id,
            receipt_no: transaction.receipt_no.clone(),
            created_at: clock.stamp(transaction.created_at),
            cashier: transaction.user.name.clone(),
            items_count: transaction.items.count(),
            items_qty: transaction.items.sum(TransactionItem::qty),
            total: transaction.total,
            payment_method_label: transaction.payment_method.label(),
            order_label: transaction.order_label(),
            status: transaction.status,
        });

    let completed = || -> laravel::Result<Builder<Transaction>> {
        Ok(matching(&clock, &user, &filters, from, to)?.filter(Transaction::status.eq(TransactionStatus::Completed)))
    };

    let summary = json!({
        "count": matching(&clock, &user, &filters, from, to)?.count().await?,
        "total": completed()?.sum(Transaction::total).await?.unwrap_or(0),
        "items": TransactionItem::query()
            .filter(TransactionItem::transaction_id.is_in(completed()?.select_column(Transaction::id)))
            .sum(TransactionItem::qty)
            .await?
            .unwrap_or(0),
    });

    Ok(inertia::render(
        "Transactions/Index",
        props! {
            transactions,
            summary,
            filters => json!({
                "q": filters.q,
                "from": from.map(|date| date.to_string()),
                "to": to.map(|date| date.to_string()),
            }),
        },
    ))
}

pub async fn show(Authenticated(user): Authenticated<User>, transaction: Transaction) -> laravel::Result<Page> {
    let clock = StoreClock::load().await?;
    user.authorize(TransactionPolicy::view, &transaction).await?;

    let mut transaction = transaction;
    transaction
        .load((
            Transaction::user,
            Transaction::items,
            Transaction::payments,
            Transaction::customer,
        ))
        .await?;

    let returns: Vec<TransactionReturn> = TransactionReturn::query()
        .filter(TransactionReturn::transaction_id.eq(transaction.id))
        .with((TransactionReturn::user, TransactionReturn::items))
        .order_by(TransactionReturn::id)
        .get()
        .await?;

    let mut returned_qty: HashMap<u64, i64> = HashMap::new();
    let mut returned_total = 0;
    let mut returned_qty_total = 0;

    for transaction_return in &returns {
        returned_total += transaction_return.refund_total;

        for item in &transaction_return.items {
            *returned_qty.entry(item.transaction_item_id).or_default() += item.qty;
            returned_qty_total += item.qty;
        }
    }

    let original_qty_total: i64 = transaction.items.iter().map(|item| item.qty).sum();
    let is_fully_returned = original_qty_total > 0 && returned_qty_total >= original_qty_total;
    let is_voided = transaction.is_voided();
    let can_void = !is_voided && returns.is_empty();

    let payments: Vec<_> = transaction
        .payments
        .iter()
        .map(|payment| json!({ "method_label": payment.method.label(), "amount": payment.amount }))
        .collect();

    let exchange_of = match transaction.exchange_of_transaction_id {
        Some(id) => Transaction::query().filter(Transaction::id.eq(id)).first().await?,
        None => None,
    };
    let exchanges: Vec<Value> = Transaction::query()
        .filter(Transaction::exchange_of_transaction_id.eq(transaction.id))
        .order_by(Transaction::id)
        .get()
        .await?
        .iter()
        .map(|exchange| json!({ "id": exchange.id, "receipt_no": exchange.receipt_no }))
        .collect();

    let exchange_products: Vec<Value> = if user.is_admin() {
        Product::query()
            .filter(Product::active() & Product::stock.gt(0))
            .order_by(Product::name)
            .get()
            .await?
            .iter()
            .map(|product| {
                json!({
                    "id": product.id,
                    "sku": product.sku,
                    "name": product.name,
                    "price": product.price,
                    "stock": product.stock,
                })
            })
            .collect()
    } else {
        Vec::new()
    };

    let returns_payload: Vec<Value> = returns
        .iter()
        .map(|transaction_return| {
            json!({
                "id": transaction_return.id,
                "reason": transaction_return.reason,
                "cashier": transaction_return.user.name,
                "created_at": clock.stamp(transaction_return.created_at),
                "gross_amount": transaction_return.gross_amount,
                "discount_share": transaction_return.discount_share,
                "tax_share": transaction_return.tax_share,
                "refund_total": transaction_return.refund_total,
                "debt_reduction": transaction_return.debt_reduction,
                "cost_total": transaction_return.cost_total,
                "items": transaction_return.items.iter().map(|item| json!({
                    "transaction_item_id": item.transaction_item_id,
                    "product_name": item.product_name,
                    "qty": item.qty,
                    "price": item.price,
                    "subtotal": item.subtotal,
                    "discount_share": item.discount_share,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();

    let items_payload: Vec<Value> = transaction
        .items
        .iter()
        .map(|item| {
            let returned = *returned_qty.get(&item.id).unwrap_or(&0);

            json!({
                "id": item.id,
                "product_id": item.product_id,
                "product_name": item.product_name,
                "product_category": item.product_category,
                "price": item.price,
                "qty": item.qty,
                "subtotal": item.subtotal,
                "discount": item.discount,
                "note": item.note,
                "modifiers": item.modifier_summary(),
                "net_subtotal": item.net_subtotal(),
                "returned_qty": returned,
                "remaining_qty": (item.qty - returned).max(0),
            })
        })
        .collect();

    Ok(inertia::render(
        "Transactions/Show",
        props! {
            transaction => json!({
                "id": transaction.id,
                "receipt_no": transaction.receipt_no,
                "created_at": clock.stamp(transaction.created_at),
                "cashier": transaction.user.name,
                "subtotal": transaction.subtotal,
                "discount": transaction.discount,
                "tax_rate": transaction.tax_rate.to_f64().unwrap_or(0.0),
                "tax": transaction.tax,
                "total": transaction.total,
                "cash": transaction.cash,
                "change": transaction.change,
                "payment_method": transaction.payment_method,
                "payment_method_label": transaction.payment_method.label(),
                "order_type": transaction.order_type,
                "order_label": transaction.order_label(),
                "table_number": transaction.table_number,
                "customer_name": transaction.customer_name,
                "customer_phone": transaction.customer.as_ref().and_then(|customer| customer.phone.clone()),
                "order_note": transaction.order_note,
                "points_earned": transaction.points_earned,
                "points_redeemed": transaction.points_redeemed,
                "points_discount": transaction.points_discount,
                "voucher_code": transaction.voucher_code,
                "voucher_discount": transaction.voucher_discount,
                "receipt_url": route!(receipt::show, &transaction)?,
                "status": transaction.status,
                "voided_at": transaction.voided_at.map(|at| clock.stamp(at)),
                "void_reason": transaction.void_reason,
                "exchange_of": exchange_of.map(|original| json!({ "id": original.id, "receipt_no": original.receipt_no })),
                "exchanges": exchanges,
                "can_void": can_void,
                "can_return": !is_voided && !is_fully_returned,
                "returned_total": returned_total,
                "is_fully_returned": is_fully_returned,
                "items": items_payload,
                "payments": payments,
                "returns": returns_payload,
            }),
            exchangeProducts => exchange_products,
            printerEnabled => Setting::printer_enabled().await?,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct VoidForm {
    #[validate(required, max_length(255))]
    pub reason: String,
}

/// Admin void: restores stock, voucher quota and customer points, closes the kitchen ticket.
pub async fn void(
    Authenticated(user): Authenticated<User>,
    transaction: Transaction,
    input: ValidRequest<VoidForm>,
) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();
    let ip = request.ip().to_string();

    enum Outcome {
        Voided,
        HasReturns,
        DebtPaid,
        Done,
    }

    let outcome = db::transaction(async |_| {
        let Some(locked) = Transaction::query()
            .filter(Transaction::id.eq(transaction.id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(Outcome::Voided);
        };

        if locked.is_voided() {
            return Ok(Outcome::Voided);
        }

        if TransactionReturn::query()
            .filter(TransactionReturn::transaction_id.eq(locked.id))
            .exists()
            .await?
        {
            return Ok(Outcome::HasReturns);
        }

        if !debts::cancel(&locked).await? {
            return Ok(Outcome::DebtPaid);
        }

        let items: Vec<TransactionItem> = TransactionItem::query()
            .filter(TransactionItem::transaction_id.eq(locked.id))
            .get()
            .await?;

        for item in &items {
            restore_stock(item.product_id, item.qty).await?;
        }

        if let Some(voucher_id) = locked.voucher_id
            && let Some(voucher) = Voucher::query()
                .filter(Voucher::id.eq(voucher_id) & Voucher::used_count.gt(0))
                .lock_for_update()
                .first()
                .await?
        {
            update!(Voucher::query().filter(Voucher::id.eq(voucher.id)) {
                used_count: voucher.used_count - 1,
            })
            .await?;
        }

        if let Some(customer_id) = locked.customer_id
            && (locked.points_earned > 0 || locked.points_redeemed > 0)
            && let Some(customer) = Customer::query()
                .filter(Customer::id.eq(customer_id))
                .lock_for_update()
                .first()
                .await?
        {
            update!(Customer::query().filter(Customer::id.eq(customer.id)) {
                points: (customer.points + locked.points_redeemed - locked.points_earned).max(0),
            })
            .await?;
        }

        let now = laravel::now().timestamp();

        update!(Transaction::query().filter(Transaction::id.eq(locked.id)) {
            status: TransactionStatus::Voided,
            voided_at: Some(now),
            void_reason: form.reason.trim(),
            voided_by: Some(user.id),
        })
        .await?;

        update!(KitchenTicket::query().filter(KitchenTicket::transaction_id.eq(locked.id) & KitchenTicket::status.ne(KitchenStatus::Completed)) {
            status: KitchenStatus::Completed,
            completed_at: Some(now),
        })
        .await?;

        crate::events::KitchenTicketsChanged::notify("updated", vec![], locked.table_number.as_deref()).await;

        ActivityLog::record(
            Some(user.id),
            Some(&ip),
            "transaction.void",
            format!("Void transaksi {}", locked.receipt_no),
            Some(("transactions", locked.id)),
            Some(json!({ "reason": form.reason.trim(), "total": locked.total })),
        )
        .await?;

        Ok(Outcome::Done)
    })
    .await?;

    match outcome {
        Outcome::Voided => {
            inertia::flash("error", "Transaksi ini sudah dibatalkan sebelumnya.")?;
        }
        Outcome::HasReturns => {
            inertia::flash(
                "error",
                "Transaksi yang sudah punya retur tidak dapat dibatalkan. Retur sisa barangnya saja.",
            )?;
        }
        Outcome::DebtPaid => {
            inertia::flash(
                "error",
                "Kasbon transaksi ini sudah dibayar, jadi tidak bisa dibatalkan. Pakai retur agar uangnya tercatat.",
            )?;
        }
        Outcome::Done => {
            inertia::flash("success", "Transaksi dibatalkan dan stok produk sudah dikembalikan.")?;
        }
    }

    Ok(Redirect::to(format!("/transactions/{}", transaction.id)))
}

#[laravel::input]
#[validate(authenticated)]
pub struct ReturnForm {
    #[validate(required, max_length(255))]
    pub reason: String,
    pub items: HashMap<u64, i64>,
}

/// Admin partial return: records returned items, restores stock, shares discount and tax.
pub async fn store_return(
    Authenticated(user): Authenticated<User>,
    transaction: Transaction,
    input: ValidRequest<ReturnForm>,
) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();
    let ip = request.ip().to_string();
    let requested: Vec<(u64, i64)> = form
        .items
        .iter()
        .filter(|(_, qty)| **qty > 0)
        .map(|(item_id, qty)| (*item_id, *qty))
        .collect();

    if requested.is_empty() {
        invalid!(items => "Pilih minimal satu barang dengan jumlah retur lebih dari 0.");
    }

    let error = db::transaction(async |_| {
        let Some(locked) = Transaction::query()
            .filter(Transaction::id.eq(transaction.id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(Some("Transaksi yang sudah dibatalkan tidak dapat diretur."));
        };

        if locked.is_voided() {
            return Ok(Some("Transaksi yang sudah dibatalkan tidak dapat diretur."));
        }

        let transaction_return = returns::record(&locked, &requested, form.reason.trim(), user.id).await?;

        ActivityLog::record(
            Some(user.id),
            Some(&ip),
            "transaction.return",
            format!("Retur barang dari transaksi {}", locked.receipt_no),
            Some(("transactions", locked.id)),
            Some(json!({
                "reason": form.reason.trim(),
                "return_id": transaction_return.id,
                "items": requested,
            })),
        )
        .await?;

        Ok(None)
    })
    .await?;

    if let Some(message) = error {
        inertia::flash("error", message)?;
    } else {
        inertia::flash("success", "Retur berhasil dicatat dan stok produk sudah dikembalikan.")?;
    }

    Ok(Redirect::to(format!("/transactions/{}", transaction.id)))
}

#[laravel::input]
#[validate(authenticated)]
pub struct ExchangeForm {
    #[validate(required, max_length(255))]
    pub reason: String,
    pub items: HashMap<u64, i64>,
    #[validate(required, min_items(1))]
    pub replacement: Vec<ExchangeLineForm>,
    #[validate(required, one_of([PaymentMethod::Cash, PaymentMethod::Qris, PaymentMethod::Transfer, PaymentMethod::Card]))]
    pub payment_method: Option<PaymentMethod>,
    #[validate(min_value(0))]
    pub cash: Option<i64>,
}

#[laravel::input]
pub struct ExchangeLineForm {
    #[validate(required, exists(Product::id))]
    pub product_id: u64,
    #[validate(required, min_value(1), max_value(999))]
    pub qty: i64,
}

/// Admin exchange: returns the old items and creates the replacement sale in one transaction.
pub async fn exchange(
    Authenticated(user): Authenticated<User>,
    transaction: Transaction,
    input: ValidRequest<ExchangeForm>,
) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();
    let ip = request.ip().to_string();
    let requested: Vec<(u64, i64)> = form
        .items
        .iter()
        .filter(|(_, qty)| **qty > 0)
        .map(|(item_id, qty)| (*item_id, *qty))
        .collect();

    if requested.is_empty() {
        invalid!(items => "Pilih minimal satu barang dengan jumlah tukar lebih dari 0.");
    }

    let method = form.payment_method.unwrap_or(PaymentMethod::Cash);

    if method == PaymentMethod::Cash && form.cash.is_none() {
        invalid!(cash => "Jumlah uang tunai wajib diisi untuk pembayaran tunai.");
    }

    let mut merged: HashMap<u64, i64> = HashMap::new();

    for line in &form.replacement {
        *merged.entry(line.product_id).or_default() += line.qty;
    }

    let lines: Vec<SaleLine> = merged
        .into_iter()
        .map(|(product_id, qty)| SaleLine {
            product_id,
            qty,
            discount: 0,
            note: None,
            modifier_ids: Vec::new(),
            enforce_required_modifiers: false,
        })
        .collect();

    let outcome = db::transaction(async |_| {
        let Some(locked) = Transaction::query()
            .filter(Transaction::id.eq(transaction.id))
            .lock_for_update()
            .first()
            .await?
        else {
            invalid!(items => "Transaksi yang sudah dibatalkan tidak dapat ditukar.");
        };

        if locked.is_voided() {
            invalid!(items => "Transaksi yang sudah dibatalkan tidak dapat ditukar.");
        }

        returns::record(&locked, &requested, form.reason.trim(), user.id).await?;

        let mut sale = Sale::new(lines.clone(), form.cash.unwrap_or(0), method);
        sale.exchange_of_transaction_id = Some(locked.id);

        match sales::create(&sale, &user).await {
            Ok(new_transaction) => {
                ActivityLog::record(
                    Some(user.id),
                    Some(&ip),
                    "transaction.exchange",
                    format!("Tukar barang {} → {}", locked.receipt_no, new_transaction.receipt_no),
                    Some(("transactions", locked.id)),
                    Some(json!({
                        "reason": form.reason.trim(),
                        "new_transaction_id": new_transaction.id,
                    })),
                )
                .await?;

                Ok(new_transaction)
            }
            Err(error) => {
                invalid!(exchange => error.to_string());
            }
        }
    })
    .await?;

    inertia::flash(
        "success",
        format!(
            "Tukar barang tercatat: barang dari {} diretur dan transaksi pengganti {} dibuat.",
            transaction.receipt_no, outcome.receipt_no,
        ),
    )?;

    Ok(Redirect::to(format!("/transactions/{}", outcome.id)))
}

async fn restore_stock(product_id: u64, qty: i64) -> laravel::Result<()> {
    if let Some(product) = Product::query().filter(Product::id.eq(product_id)).first().await? {
        update!(Product::query().filter(Product::id.eq(product.id)) {
            stock: product.stock + qty,
        })
        .await?;
    }

    Ok(())
}

/// Transactions the user may see that match the filters: cashiers see only their own sales.
fn matching(
    clock: &StoreClock,
    user: &User,
    filters: &TransactionFilters,
    from: Option<Date>,
    to: Option<Date>,
) -> laravel::Result<Builder<Transaction>> {
    let mut query = Transaction::query().filter(Transaction::receipt_no.contains_if_some(filters.q.clone()));

    if !user.is_admin() {
        query = query.filter(Transaction::user_id.eq(user.id));
    }

    if let Some(from) = from {
        query = query.filter(Transaction::created_at.ge(clock.start_of(from)?));
    }

    if let Some(to) = to {
        query = query.filter(Transaction::created_at.lt(clock.start_of(to.tomorrow()?)?));
    }

    Ok(query)
}

/// Swaps a reversed range so that "from" is never after "to".
fn date_range(from: Option<Date>, to: Option<Date>) -> (Option<Date>, Option<Date>) {
    match (from, to) {
        (Some(from), Some(to)) if from > to => (Some(to), Some(from)),
        range => range,
    }
}

/// Sends a receipt straight to the configured thermal printer over the network.
pub async fn print_thermal(
    Authenticated(user): Authenticated<User>,
    transaction: Transaction,
    request: Request,
) -> laravel::Result<Response> {
    if !user.is_admin() && transaction.user_id != user.id {
        laravel::abort!(403);
    }

    match crate::support::thermal::print_receipt(transaction.id).await {
        Ok(()) => {
            if request.wants_json() {
                return Ok(Json(json!({ "printed": true })).into_response());
            }

            inertia::flash("success", "Struk berhasil dikirim ke printer.")?;

            Ok(Redirect::back().into_response())
        }
        Err(message) => {
            if request.wants_json() {
                return Ok((StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "message": message }))).into_response());
            }

            inertia::flash("error", message)?;

            Ok(Redirect::back().into_response())
        }
    }
}
