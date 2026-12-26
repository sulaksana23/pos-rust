use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::self_order::{self, SelfOrderLine};
use crate::actions::{modifiers, stock};
use crate::models::{Branch, DiningTable, Modifier, ModifierGroup, Product};

async fn resolve_table(token: &str) -> laravel::Result<DiningTable> {
    let table = DiningTable::query()
        .filter(DiningTable::public_token.eq(token))
        .first()
        .await?;

    match table {
        Some(table) if table.is_active => {
            Branch::enter(table.branch_id);

            Ok(table)
        }
        _ => Err(laravel::abort(404)),
    }
}

struct ModifierGroupPayload {
    id: u64,
    name: String,
    is_multiple: bool,
    is_required: bool,
    options: Vec<ModifierOptionPayload>,
}

struct ModifierOptionPayload {
    id: u64,
    name: String,
    price: i64,
}

pub async fn show(Params(token): Params<String>) -> laravel::Result<Page> {
    let table = resolve_table(&token).await?;
    let token = table.public_token.clone().unwrap_or_default();

    let levels = stock::levels().await?;
    let mut products = Vec::new();

    for product in Product::query()
        .filter(Product::active())
        .order_by(Product::name)
        .get()
        .await?
    {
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

        let modifier_groups: Vec<ModifierGroupPayload> = groups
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
            .collect();

        products.push(json!({
            "id": product.id,
            "name": product.name,
            "category": product.category,
            "image": product.image,
            "price": levels.price(&product),
            "stock": levels.of(&product),
            "modifier_groups": modifier_groups.iter().map(|group| json!({
                "id": group.id,
                "name": group.name,
                "is_multiple": group.is_multiple,
                "is_required": group.is_required,
                "options": group.options.iter().map(|option| json!({
                    "id": option.id,
                    "name": option.name,
                    "price": option.price,
                })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        }));
    }

    let existing_bill = match self_order::latest_qr_bill(&table).await? {
        Some(bill) => Some(self_order::self_order_payload(&bill).await?),
        None => None,
    };

    Ok(inertia::render(
        "SelfOrder/Show",
        props! {
            table => json!({
                "id": table.id,
                "number": table.number,
                "label": table.label(),
            }),
            storeUrl => format!("/order/{token}"),
            statusUrl => format!("/order/{token}/status"),
            cancelUrl => format!("/order/{token}/cancel"),
            products,
            existingBill => existing_bill,
        },
    ))
}

pub async fn status(Params(token): Params<String>) -> laravel::Result<Json<Value>> {
    let table = resolve_table(&token).await?;

    Ok(Json(self_order::status_payload(&table).await?))
}

#[laravel::input]
#[validate(anyone)]
pub struct SelfOrderForm {
    #[validate(max_length(100))]
    pub customer_name: Option<String>,
    #[validate(max_length(255))]
    pub note: Option<String>,
    #[validate(required, min_items(1), max_items(50))]
    pub items: Vec<SelfOrderItemForm>,
}

#[laravel::input]
pub struct SelfOrderItemForm {
    #[validate(required, exists(Product::id))]
    pub product_id: u64,
    #[validate(required, min_value(1), max_value(99))]
    pub qty: i64,
    #[validate(max_length(255))]
    pub note: Option<String>,
    #[validate(max_items(20))]
    pub modifier_ids: Option<Vec<u64>>,
}

pub async fn store(Params(token): Params<String>, Valid(form): Valid<SelfOrderForm>) -> laravel::Result<Json<Value>> {
    let table = resolve_table(&token).await?;

    let lines: Vec<SelfOrderLine> = form
        .items
        .into_iter()
        .map(|item| SelfOrderLine {
            product_id: item.product_id,
            qty: item.qty,
            note: item.note,
            modifier_ids: item.modifier_ids.unwrap_or_default(),
        })
        .collect();

    let bill = self_order::place(&table, form.customer_name.as_deref(), form.note.as_deref(), &lines).await?;

    Ok(Json(json!({
        "open_bill": self_order::self_order_payload(&bill).await?,
        "message": "Pesanan terkirim ke dapur. Pantau statusnya di halaman ini.",
    })))
}

pub async fn cancel(Params(token): Params<String>) -> laravel::Result<Json<Value>> {
    let table = resolve_table(&token).await?;

    match self_order::cancel(&table).await? {
        Some(error) => invalid!(items => error),
        None => Ok(Json(json!({
            "open_bill": null,
            "message": "Pesanan berhasil dibatalkan.",
        }))),
    }
}

/// Keeps the modifiers module import used if the payload shape changes.
#[allow(dead_code)]
fn _normalize(_: &[u64]) -> Vec<u64> {
    modifiers::normalize(&[])
}
