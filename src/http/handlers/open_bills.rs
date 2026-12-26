use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::open_bills::{self, OpenBillDraft, OpenBillLine};
use crate::models::{ActivityLog, OpenBill, OpenBillItem, OrderType, User};
use crate::support::clock::StoreClock;

fn payload(bill: &OpenBill, clock: &StoreClock) -> Value {
    json!({
        "id": bill.id,
        "code": bill.code,
        "order_type": bill.order_type,
        "table_number": bill.table_number,
        "customer_name": bill.customer_name,
        "note": bill.note,
        "label": bill.label(),
        "source": bill.source,
        "total": bill.total(),
        "items_count": bill.items_count(),
        "updated_at": clock.short_stamp(bill.updated_at),
        "items": bill.items.iter().map(|item| json!({
            "id": item.id,
            "product_id": item.product_id,
            "name": item.product_name,
            "price": item.price,
            "qty": item.qty,
            "discount": item.discount,
            "note": item.note,
            "modifier_ids": item.modifier_ids(),
            "modifiers": item.modifier_summary(),
        })).collect::<Vec<_>>(),
    })
}

#[laravel::input]
#[validate(authenticated)]
pub struct OpenBillForm {
    pub open_bill_id: Option<u64>,
    #[validate(required)]
    pub order_type: Option<OrderType>,
    pub table_number: Option<String>,
    #[validate(max_length(100))]
    pub customer_name: Option<String>,
    #[validate(max_length(255))]
    pub note: Option<String>,
    #[validate(required, min_items(1))]
    pub items: Vec<OpenBillItemForm>,
}

#[laravel::input]
pub struct OpenBillItemForm {
    #[validate(required, exists(crate::models::Product::id))]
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
#[validate(authenticated)]
pub struct MoveForm {
    #[validate(required, max_length(20))]
    pub table_number: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct MergeForm {
    #[validate(required)]
    pub source_bill_id: u64,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SplitForm {
    #[validate(required, min_items(1))]
    pub items: Vec<SplitItemForm>,
}

#[laravel::input]
pub struct SplitItemForm {
    #[validate(required)]
    pub open_bill_item_id: u64,
    #[validate(required, min_value(1))]
    pub qty: i64,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<OpenBillForm>,
) -> laravel::Result<Json<Value>> {
    let order_type = form.order_type.unwrap_or(OrderType::DineIn);

    let draft = OpenBillDraft {
        open_bill_id: form.open_bill_id,
        order_type,
        table_number: form.table_number,
        customer_name: form.customer_name,
        note: form.note,
        items: form
            .items
            .into_iter()
            .map(|item| OpenBillLine {
                product_id: item.product_id,
                qty: item.qty,
                discount: item.discount.unwrap_or(0),
                note: item.note,
                modifier_ids: item.modifier_ids.unwrap_or_default(),
            })
            .collect(),
    };

    let clock = StoreClock::load().await?;
    let bill = open_bills::save(&draft, &user).await?;

    Ok(Json(json!({ "open_bill": payload(&bill, &clock) })))
}

pub async fn move_bill(open_bill: OpenBill, Valid(form): Valid<MoveForm>) -> laravel::Result<Json<Value>> {
    let table_number = open_bills::ensure_table_number(Some(&form.table_number), true, "Nomor meja wajib diisi.")
        .await?
        .unwrap_or_default();

    let clock = StoreClock::load().await?;
    let bill = open_bills::move_to(&open_bill, &table_number).await?;

    Ok(Json(json!({ "open_bill": payload(&bill, &clock) })))
}

pub async fn merge(open_bill: OpenBill, Valid(form): Valid<MergeForm>) -> laravel::Result<Json<Value>> {
    let clock = StoreClock::load().await?;
    let bill = open_bills::merge(&open_bill, form.source_bill_id).await?;

    Ok(Json(json!({
        "open_bill": payload(&bill, &clock),
        "removed_bill_id": form.source_bill_id,
    })))
}

pub async fn split(open_bill: OpenBill, Valid(form): Valid<SplitForm>) -> laravel::Result<Json<Value>> {
    let moves: Vec<(u64, i64)> = form
        .items
        .into_iter()
        .map(|item| (item.open_bill_item_id, item.qty))
        .collect();

    let clock = StoreClock::load().await?;
    let (original, split_bill) = open_bills::split(&open_bill, &moves).await?;

    Ok(Json(json!({
        "open_bill": payload(&original, &clock),
        "split_bill": payload(&split_bill, &clock),
    })))
}

pub async fn destroy(
    open_bill: OpenBill,
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let items: Vec<OpenBillItem> = OpenBillItem::query()
        .filter(OpenBillItem::open_bill_id.eq(open_bill.id))
        .get()
        .await?;

    let ip = request.ip().to_string();
    ActivityLog::record(
        Some(user.id),
        Some(&ip),
        "open_bill.delete",
        format!("Hapus pesanan terbuka {}", open_bill.code),
        None,
        Some(json!({
            "code": open_bill.code,
            "table_number": open_bill.table_number,
            "items": items.iter().map(|item| json!({
                "product_name": item.product_name,
                "qty": item.qty,
                "price": item.price,
            })).collect::<Vec<_>>(),
        })),
    )
    .await?;

    open_bills::delete(&open_bill).await?;

    Ok(Json(json!({ "deleted": true })))
}

/// Shared payload helper for the kasir screen.
pub fn bill_payload(bill: &OpenBill, clock: &StoreClock) -> Value {
    payload(bill, clock)
}
