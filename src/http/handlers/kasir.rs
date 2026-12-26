use std::collections::HashSet;

use laravel::inertia::{self, Page, props};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::actions::open_bills as open_bill_actions;
use crate::actions::sales::{self, Payment, Sale, SaleLine};
use crate::actions::{drawer, expiry, kitchen, stock};
use crate::config::pos::Pos;
use crate::http::handlers::open_bills::bill_payload;
use crate::http::handlers::tables::active_tables;
use crate::http::handlers::transactions;
use crate::models::{
    Branch, Customer, Modifier, ModifierGroup, OpenBill, OrderType, PaymentMethod, Product, Setting, Transaction, User,
};
use crate::support::clock::StoreClock;

#[laravel::input]
#[validate(authenticated)]
pub struct NewSale {
    #[validate(required, min_items(1))]
    pub items: Vec<NewSaleItem>,
    #[validate(min_value(0), required_without(payments))]
    pub cash: Option<i64>,
    #[validate(min_items(1), required_without(cash))]
    pub payments: Option<Vec<NewSalePayment>>,
    #[validate(min_value(0))]
    pub discount: Option<i64>,
    #[validate(min_value(0), max_value(100))]
    pub tax_rate: Option<Decimal>,
    #[validate(one_of([PaymentMethod::Cash, PaymentMethod::Qris, PaymentMethod::Transfer, PaymentMethod::Card, PaymentMethod::Credit]))]
    pub payment_method: Option<PaymentMethod>,
    pub order_type: Option<OrderType>,
    #[validate(max_length(20))]
    pub table_number: Option<String>,
    #[validate(max_length(100))]
    pub customer_name: Option<String>,
    #[validate(max_length(255))]
    pub order_note: Option<String>,
    #[validate(exists(Customer::id))]
    pub customer_id: Option<u64>,
    #[validate(min_value(0), max_value(100_000_000))]
    pub redeem_points: Option<i64>,
    #[validate(max_length(32))]
    pub voucher_code: Option<String>,
    #[validate(exists(OpenBill::id))]
    pub open_bill_id: Option<u64>,
}

#[laravel::input]
pub struct NewSaleItem {
    #[validate(required, exists(Product::id))]
    pub product_id: u64,
    #[validate(required, min_value(1), max_value(999))]
    pub qty: i64,
    #[validate(min_value(0))]
    pub discount: Option<i64>,
    #[validate(max_length(255))]
    pub note: Option<String>,
    #[validate(max_items(20))]
    pub modifier_ids: Option<Vec<u64>>,
}

#[laravel::input]
pub struct NewSalePayment {
    #[validate(required, one_of([PaymentMethod::Cash, PaymentMethod::Qris, PaymentMethod::Transfer, PaymentMethod::Card, PaymentMethod::Credit]))]
    pub method: PaymentMethod,
    #[validate(required, min_value(1), max_value(1_000_000_000))]
    pub amount: i64,
}

impl NewSale {
    fn into_sale(self) -> Sale {
        let lines = self.items.into_iter().map(|item| SaleLine {
            product_id: item.product_id,
            qty: item.qty,
            discount: item.discount.unwrap_or(0),
            note: item.note,
            modifier_ids: item.modifier_ids.unwrap_or_default(),
            enforce_required_modifiers: true,
        });

        Sale {
            lines: sales::merge_lines(lines),
            cash: self.cash.unwrap_or(0),
            payment_method: self.payment_method.unwrap_or(PaymentMethod::Cash),
            discount: self.discount.unwrap_or(0),
            tax_rate: self.tax_rate.unwrap_or_default().round(2),
            payments: self.payments.map(|payments| {
                payments
                    .into_iter()
                    .map(|payment| Payment {
                        method: payment.method,
                        amount: payment.amount,
                    })
                    .collect()
            }),
            order_type: self.order_type.unwrap_or(OrderType::DineIn),
            table_number: self.table_number,
            customer_name: self.customer_name,
            order_note: self.order_note,
            customer_id: self.customer_id,
            redeem_points: self.redeem_points.unwrap_or(0),
            voucher_code: self.voucher_code,
            exchange_of_transaction_id: None,
        }
    }
}

#[derive(Serialize)]
struct KasirProduct {
    id: u64,
    sku: String,
    name: String,
    category: Option<String>,
    image: Option<String>,
    barcode: Option<String>,
    price: i64,
    wholesale_min_qty: Option<i64>,
    wholesale_price: Option<i64>,
    stock: i64,
    has_expired: bool,
    modifier_groups: Vec<ModifierGroupPayload>,
}

#[derive(Serialize)]
struct ModifierGroupPayload {
    id: u64,
    name: String,
    is_multiple: bool,
    is_required: bool,
    options: Vec<ModifierOptionPayload>,
}

#[derive(Serialize)]
struct ModifierOptionPayload {
    id: u64,
    name: String,
    price: i64,
}

#[derive(Serialize)]
struct OrderTypePayload {
    value: OrderType,
    label: &'static str,
}

#[laravel::query]
pub struct KasirFilters {
    table: Option<String>,
    customer: Option<String>,
}

#[laravel::auth::page(home)]
pub async fn index(
    Authenticated(cashier): Authenticated<User>,
    Query(filters): Query<KasirFilters>,
) -> laravel::Result<Page> {
    let today = StoreClock::load().await?.today();
    let expired: HashSet<u64> = expiry::remaining()
        .await?
        .iter()
        .filter(|(batch, _)| batch.expires_at < today)
        .map(|(batch, _)| batch.product_id)
        .collect();
    let levels = stock::levels().await?;
    let mut products: Vec<KasirProduct> = Vec::new();

    for product in Product::query()
        .filter(Product::active())
        .order_by(Product::name)
        .get()
        .await?
    {
        let modifier_groups = active_modifier_groups(&product).await?;
        let product = levels.apply(product);

        products.push(KasirProduct {
            id: product.id,
            sku: product.sku,
            name: product.name,
            category: product.category,
            image: product.image,
            barcode: product.barcode,
            price: product.price,
            wholesale_min_qty: product.wholesale_min_qty,
            wholesale_price: product.wholesale_price,
            stock: product.stock,
            has_expired: expired.contains(&product.id),
            modifier_groups,
        });
    }

    let configured_tax_rate = laravel::config().section::<Pos>().tax_rate.clone();
    let default_tax_rate = Setting::default_tax_rate().await.unwrap_or(configured_tax_rate);
    let order_types: Vec<OrderTypePayload> = OrderType::CHOICES
        .into_iter()
        .map(|order_type| OrderTypePayload {
            value: order_type,
            label: order_type.label(),
        })
        .collect();

    let clock = StoreClock::load().await?;
    let open_bills: Vec<serde_json::Value> = OpenBill::query()
        .filter(OpenBill::branch_id.eq(Branch::current_id()))
        .with(OpenBill::items)
        .order_by(OpenBill::updated_at.desc())
        .get()
        .await?
        .iter()
        .map(|bill| bill_payload(bill, &clock))
        .collect();

    let tables: Vec<serde_json::Value> = active_tables()
        .await?
        .into_iter()
        .map(|table| {
            serde_json::json!({
                "number": table.number,
                "capacity": table.capacity,
            })
        })
        .collect();

    let prefill_table = filters
        .table
        .as_deref()
        .filter(|number| tables.iter().any(|table| table["number"] == *number))
        .map(str::to_owned);
    let prefill_customer = filters
        .customer
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| name.chars().take(100).collect::<String>());

    Ok(inertia::render(
        "Kasir",
        props! {
            products,
            defaultTaxRate => default_tax_rate.to_f64().unwrap_or(0.0),
            orderTypes => order_types,
            openBills => open_bills,
            tables,
            needsShift => Setting::require_shift().await? && drawer::open_shift_of(cashier.id).await?.is_none(),
            prefill => serde_json::json!({
                "table_number": prefill_table,
                "customer_name": prefill_customer,
            }),
            loyalty => serde_json::json!({
                "earn_per": Setting::loyalty_earn_per().await?,
                "point_value": Setting::loyalty_point_value().await?,
            }),
        },
    ))
}

/// Active modifier groups with their active options, in the shape the cashier screen needs.
async fn active_modifier_groups(product: &Product) -> laravel::Result<Vec<ModifierGroupPayload>> {
    let groups: Vec<ModifierGroup> = product
        .modifier_groups()
        .query()
        .filter(ModifierGroup::is_active.eq(true))
        .order_by(ModifierGroup::id)
        .get()
        .await?;

    let group_ids: Vec<u64> = groups.iter().map(|group| group.id).collect();
    let modifiers: Vec<Modifier> = if group_ids.is_empty() {
        Vec::new()
    } else {
        Modifier::query()
            .filter(Modifier::modifier_group_id.is_in(&group_ids) & Modifier::is_active.eq(true))
            .order_by(Modifier::sort_order)
            .order_by(Modifier::id)
            .get()
            .await?
    };

    Ok(groups
        .into_iter()
        .map(|group| ModifierGroupPayload {
            options: modifiers
                .iter()
                .filter(|modifier| modifier.modifier_group_id == group.id)
                .map(|modifier| ModifierOptionPayload {
                    id: modifier.id,
                    name: modifier.name.clone(),
                    price: modifier.price,
                })
                .collect(),
            id: group.id,
            name: group.name,
            is_multiple: group.is_multiple,
            is_required: group.is_required,
        })
        .filter(|group| !group.options.is_empty())
        .collect())
}

pub async fn store(
    Authenticated(cashier): Authenticated<User>,
    Valid(input): Valid<NewSale>,
) -> laravel::Result<Json<SaleReceipt>> {
    if Setting::require_shift().await? && drawer::open_shift_of(cashier.id).await?.is_none() {
        invalid!(shift => "Buka shift dulu sebelum mencatat penjualan.");
    }

    let clock = StoreClock::load().await?;
    let table_number = open_bill_actions::ensure_table_number(input.table_number.as_deref(), false, "").await?;
    let open_bill_id = input.open_bill_id;
    let mut sale = input.into_sale();
    sale.table_number = table_number;

    let transaction = sales::create(&sale, &cashier).await?;

    // Pesanan terbuka yang dilunasi dihapus setelah penjualan tersimpan, dan tiketnya ditautkan ke transaksi.
    match open_bill_id {
        Some(id) => {
            let bill = OpenBill::query()
                .filter(OpenBill::id.eq(id) & OpenBill::branch_id.eq(Branch::current_id()))
                .with(OpenBill::items)
                .first()
                .await?;

            if let Some(bill) = bill {
                kitchen::link_open_bill_ticket(&bill, &transaction).await?;
                open_bill_actions::delete(&bill).await?;
            }
        }
        None => {
            kitchen::create_for_transaction(&transaction).await?;
        }
    }

    Ok(Json(SaleReceipt::new(&transaction, &clock)?))
}

/// The receipt summary the cashier screen shows once a sale is recorded.
#[derive(Serialize)]
pub struct SaleReceipt {
    id: u64,
    receipt_no: String,
    receipt_url: String,
    date: String,
    order_type: OrderType,
    order_label: String,
    table_number: Option<String>,
    customer_name: Option<String>,
    order_note: Option<String>,
    items: Vec<SaleReceiptItem>,
    subtotal: i64,
    discount: i64,
    tax_rate: f64,
    tax: i64,
    total: i64,
    cash: i64,
    change: i64,
    payment_method: PaymentMethod,
    payment_method_label: &'static str,
    customer: Option<CustomerPayload>,
    points_earned: i64,
    points_redeemed: i64,
    points_discount: i64,
    voucher_code: Option<String>,
    voucher_discount: i64,
    payments: Vec<SaleReceiptPayment>,
}

#[derive(Serialize)]
struct CustomerPayload {
    id: u64,
    name: String,
    phone: Option<String>,
    points: i64,
    debt: i64,
}

#[derive(Serialize)]
struct SaleReceiptItem {
    name: String,
    price: i64,
    qty: i64,
    subtotal: i64,
    discount: i64,
    note: Option<String>,
    modifiers: Option<String>,
    net_subtotal: i64,
}

#[derive(Serialize)]
struct SaleReceiptPayment {
    method: PaymentMethod,
    method_label: &'static str,
    amount: i64,
}

impl SaleReceipt {
    fn new(transaction: &Transaction, clock: &StoreClock) -> laravel::Result<Self> {
        Ok(Self {
            id: transaction.id,
            receipt_no: transaction.receipt_no.clone(),
            receipt_url: route!(transactions::receipt::show, transaction)?,
            date: clock.stamp(transaction.created_at),
            order_type: transaction.order_type,
            order_label: transaction.order_label(),
            table_number: transaction.table_number.clone(),
            customer_name: transaction.customer_name.clone(),
            order_note: transaction.order_note.clone(),
            items: transaction
                .items
                .iter()
                .map(|item| SaleReceiptItem {
                    name: item.product_name.clone(),
                    price: item.price,
                    qty: item.qty,
                    subtotal: item.subtotal,
                    discount: item.discount,
                    note: item.note.clone(),
                    modifiers: item.modifier_summary(),
                    net_subtotal: item.net_subtotal(),
                })
                .collect(),
            subtotal: transaction.subtotal,
            discount: transaction.discount,
            tax_rate: transaction.tax_rate.to_f64().unwrap_or(0.0),
            tax: transaction.tax,
            total: transaction.total,
            cash: transaction.cash,
            change: transaction.change,
            payment_method: transaction.payment_method,
            payment_method_label: transaction.payment_method.label(),
            customer: transaction.customer.as_ref().map(|customer| CustomerPayload {
                id: customer.id,
                name: customer.name.clone(),
                phone: customer.phone.clone(),
                points: customer.points,
                debt: customer.debt,
            }),
            points_earned: transaction.points_earned,
            points_redeemed: transaction.points_redeemed,
            points_discount: transaction.points_discount,
            voucher_code: transaction.voucher_code.clone(),
            voucher_discount: transaction.voucher_discount,
            payments: transaction
                .payments
                .iter()
                .map(|payment| SaleReceiptPayment {
                    method: payment.method,
                    method_label: payment.method.label(),
                    amount: payment.amount,
                })
                .collect(),
        })
    }
}
