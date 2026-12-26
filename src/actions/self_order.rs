use std::collections::HashMap;

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::kitchen;
use crate::actions::{modifiers, stock};
use crate::events::KitchenTicketsChanged;
use crate::models::{
    Branch, DiningTable, KitchenStatus, KitchenTicket, OpenBill, OpenBillItem, OpenBillSource, OrderType, Product,
};
use crate::support::clock::StoreClock;

#[derive(Clone, Debug)]
pub struct SelfOrderLine {
    pub product_id: u64,
    pub qty: i64,
    pub note: Option<String>,
    pub modifier_ids: Vec<u64>,
}

/// Customer self-order: merged into the table's latest QR open bill (or a new one),
/// then the kitchen ticket is queued.
pub async fn place(
    table: &DiningTable,
    customer_name: Option<&str>,
    note: Option<&str>,
    lines: &[SelfOrderLine],
) -> laravel::Result<OpenBill> {
    let product_ids: Vec<u64> = lines.iter().map(|line| line.product_id).collect();
    let levels = stock::levels().await?;
    let products: HashMap<u64, Product> = Product::query()
        .filter(Product::id.is_in(&product_ids))
        .get()
        .await?
        .into_iter()
        .map(|product| (product.id, levels.apply(product)))
        .collect();

    let mut prepared: Vec<PreparedLine> = Vec::with_capacity(lines.len());

    for line in lines {
        let Some(product) = products.get(&line.product_id) else {
            invalid!(items => "Ada produk yang sudah tidak tersedia. Muat ulang halaman lalu coba lagi.");
        };

        if !product.is_active {
            invalid!(items => "Ada produk yang sudah tidak tersedia. Muat ulang halaman lalu coba lagi.");
        }

        if product.stock < line.qty {
            invalid!(items => format!("Stok {} tidak cukup (tersisa {}).", product.name, product.stock));
        }

        let resolved = modifiers::resolve(product, &line.modifier_ids, true).await?;
        let item_note = line
            .note
            .clone()
            .map(|note| note.trim().to_owned())
            .filter(|note| !note.is_empty());

        prepared.push(PreparedLine {
            product_id: product.id,
            product_name: product.name.clone(),
            product_category: product.category.clone(),
            price: product.price + resolved.extra,
            qty: line.qty,
            note: item_note,
            modifier_ids: modifiers::normalize(&line.modifier_ids),
            modifiers: resolved.snapshot,
            stock: product.stock,
        });
    }

    let customer_name = customer_name.map(str::trim).filter(|name| !name.is_empty());
    let note = note.map(str::trim).filter(|note| !note.is_empty());

    let bill = db::transaction(async |_| {
        let existing = OpenBill::query()
            .filter(
                OpenBill::branch_id.eq(table.branch_id)
                    & OpenBill::table_number.eq(&table.number)
                    & OpenBill::source.eq(OpenBillSource::Qr),
            )
            .order_by(OpenBill::id.desc())
            .lock_for_update()
            .first()
            .await?;

        let bill = match existing {
            Some(mut bill) => {
                if customer_name.is_some() || note.is_some() {
                    let next_customer = customer_name.map(str::to_owned).or_else(|| bill.customer_name.clone());
                    let next_note = note.map(str::to_owned).or_else(|| bill.note.clone());

                    update!(OpenBill::query().filter(OpenBill::id.eq(bill.id)) {
                        customer_name: next_customer.clone(),
                        note: next_note.clone(),
                    })
                    .await?;

                    bill.customer_name = next_customer;
                    bill.note = next_note;
                }

                bill
            }
            None => {
                create!(OpenBill {
                    branch_id: Branch::current_id(),
                    code: OpenBill::next_code().await?,
                    order_type: OrderType::DineIn,
                    table_number: Some(table.number.clone()),
                    customer_name: customer_name.map(str::to_owned),
                    note: note.map(str::to_owned),
                    source: OpenBillSource::Qr,
                    user_id: None,
                })
                .await?
            }
        };

        let items: Vec<OpenBillItem> = OpenBillItem::query()
            .filter(OpenBillItem::open_bill_id.eq(bill.id))
            .order_by(OpenBillItem::id)
            .get()
            .await?;

        for line in &prepared {
            let existing_item = items.iter().find(|item| {
                item.product_id == line.product_id
                    && item.discount == 0
                    && item.note.clone().unwrap_or_default() == line.note.clone().unwrap_or_default()
                    && item.modifier_ids() == line.modifier_ids
            });

            let qty_in_bill = existing_item.map(|item| item.qty).unwrap_or(0);

            if qty_in_bill + line.qty > line.stock {
                invalid!(items => format!("Stok {} tidak cukup (tersisa {}).", line.product_name, line.stock));
            }

            match existing_item {
                Some(item) => {
                    update!(OpenBillItem::query().filter(OpenBillItem::id.eq(item.id)) {
                        qty: item.qty + line.qty,
                    })
                    .await?;
                }
                None => {
                    create!(OpenBillItem {
                        open_bill_id: bill.id,
                        product_id: line.product_id,
                        product_name: &line.product_name,
                        product_category: line.product_category.clone(),
                        price: line.price,
                        qty: line.qty,
                        discount: 0,
                        note: line.note.clone(),
                        modifiers: line.modifiers.clone(),
                    })
                    .await?;
                }
            }
        }

        Ok(bill)
    })
    .await?;

    kitchen::sync_for_open_bill(&bill).await?;

    load_with_items(bill.id).await
}

/// Whether the customer may still cancel (only while the ticket is waiting in the queue).
pub async fn cancel(table: &DiningTable) -> laravel::Result<Option<String>> {
    let Some(bill) = latest_qr_bill(table).await? else {
        return Ok(Some("Tidak ada pesanan aktif untuk dibatalkan.".into()));
    };

    db::transaction(async |_| {
        let Some(locked) = OpenBill::query()
            .filter(OpenBill::id.eq(bill.id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(Some("Tidak ada pesanan aktif untuk dibatalkan.".into()));
        };

        let ticket = KitchenTicket::query()
            .filter(KitchenTicket::open_bill_id.eq(locked.id))
            .order_by(KitchenTicket::id.desc())
            .first()
            .await?;

        if let Some(ticket) = &ticket
            && ticket.status != KitchenStatus::Pending
        {
            return Ok(Some(
                "Pesanan sedang disiapkan dapur dan tidak bisa dibatalkan. Silakan hubungi kasir.".into(),
            ));
        }

        KitchenTicket::query()
            .filter(KitchenTicket::open_bill_id.eq(locked.id))
            .delete()
            .await?;
        OpenBill::query().filter(OpenBill::id.eq(locked.id)).delete().await?;

        KitchenTicketsChanged::notify("deleted", vec![], locked.table_number.as_deref()).await;

        Ok(None)
    })
    .await
}

pub async fn latest_qr_bill(table: &DiningTable) -> laravel::Result<Option<OpenBill>> {
    let bill = OpenBill::query()
        .filter(
            OpenBill::branch_id.eq(table.branch_id)
                & OpenBill::table_number.eq(&table.number)
                & OpenBill::source.eq(OpenBillSource::Qr),
        )
        .order_by(OpenBill::id.desc())
        .with(OpenBill::items)
        .first()
        .await?;

    Ok(bill)
}

/// Polling payload for the customer page: the current bill plus whether it was just paid.
pub async fn status_payload(table: &DiningTable) -> laravel::Result<Value> {
    let bill = latest_qr_bill(table).await?;

    let paid = if bill.is_none() {
        let since = laravel::now().timestamp().minus(1.hours());

        KitchenTicket::query()
            .filter(
                KitchenTicket::branch_id.eq(table.branch_id)
                    & KitchenTicket::table_number.eq(&table.number)
                    & KitchenTicket::transaction_id.is_not_null()
                    & KitchenTicket::updated_at.ge(since),
            )
            .exists()
            .await?
    } else {
        false
    };

    let open_bill = match bill {
        Some(bill) => Some(self_order_payload(&bill).await?),
        None => None,
    };

    Ok(json!({ "open_bill": open_bill, "paid": paid }))
}

/// Bill payload for the customer page, with kitchen status translated into customer language.
pub async fn self_order_payload(bill: &OpenBill) -> laravel::Result<Value> {
    let clock = StoreClock::load().await?;
    let ticket = KitchenTicket::query()
        .filter(KitchenTicket::open_bill_id.eq(bill.id))
        .order_by(KitchenTicket::id.desc())
        .first()
        .await?;

    let started = ticket.as_ref().is_some_and(|ticket| {
        matches!(
            ticket.status,
            KitchenStatus::Cooking | KitchenStatus::Ready | KitchenStatus::Completed
        )
    });
    let ready = ticket
        .as_ref()
        .is_some_and(|ticket| matches!(ticket.status, KitchenStatus::Ready | KitchenStatus::Completed));
    let served = ticket
        .as_ref()
        .is_some_and(|ticket| ticket.status == KitchenStatus::Completed);

    let queue_ahead = match &ticket {
        Some(ticket) if ticket.status == KitchenStatus::Pending => {
            KitchenTicket::query()
                .filter(
                    KitchenTicket::branch_id.eq(bill.branch_id)
                        & KitchenTicket::status.eq(KitchenStatus::Pending)
                        & KitchenTicket::id.lt(ticket.id),
                )
                .count()
                .await?
        }
        _ => 0,
    };

    let (status_key, status_label, status_hint, status_step) = match ticket.as_ref().map(|ticket| ticket.status) {
        Some(KitchenStatus::Cooking) => (
            "cooking",
            "Sedang disiapkan",
            "Dapur sedang menyiapkan pesananmu. Mohon tunggu sebentar.",
            2,
        ),
        Some(KitchenStatus::Ready) => (
            "ready",
            "Siap disajikan",
            "Pesanan sudah matang dan segera diantar ke meja.",
            3,
        ),
        Some(KitchenStatus::Completed) => (
            "completed",
            "Sudah disajikan",
            "Pesanan sudah disajikan. Selamat menikmati!",
            3,
        ),
        _ => (
            "pending",
            "Menunggu diproses",
            "Pesanan sudah diterima dan menunggu antrian dapur.",
            1,
        ),
    };
    let status_time = ticket.as_ref().map(|ticket| clock.time(ticket.updated_at));

    let timeline = json!([
        {
            "key": "accepted",
            "label": "Diterima",
            "description": "Pesanan masuk ke dapur",
            "at": clock.time(bill.created_at),
            "done": true,
        },
        {
            "key": "preparing",
            "label": "Disiapkan",
            "description": "Dapur mulai menyiapkan pesanan",
            "at": if started { ticket.as_ref().and_then(|ticket| ticket.started_at).map(|at| clock.time(at)) } else { None },
            "done": started,
        },
        {
            "key": "ready",
            "label": "Siap",
            "description": "Siap diantar ke meja",
            "at": if ready { ticket.as_ref().and_then(|ticket| ticket.ready_at).map(|at| clock.time(at)) } else { None },
            "done": ready,
        },
        {
            "key": "served",
            "label": "Disajikan",
            "description": "Sudah disajikan di meja",
            "at": if served { ticket.as_ref().and_then(|ticket| ticket.completed_at).map(|at| clock.time(at)) } else { None },
            "done": served,
        },
    ]);

    let items: Vec<Value> = bill
        .items
        .iter()
        .map(|item| {
            json!({
                "id": item.id,
                "product_id": item.product_id,
                "name": item.product_name,
                "price": item.price,
                "qty": item.qty,
                "discount": item.discount,
                "note": item.note,
                "modifier_ids": item.modifier_ids(),
                "modifiers": item.modifier_summary(),
            })
        })
        .collect();

    Ok(json!({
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
        "items": items,
        "status_key": status_key,
        "status_label": status_label,
        "status_hint": status_hint,
        "status_step": status_step,
        "status_time": status_time,
        "queue_ahead": queue_ahead,
        "timeline": timeline,
    }))
}

async fn load_with_items(id: u64) -> laravel::Result<OpenBill> {
    OpenBill::query()
        .filter(OpenBill::id.eq(id))
        .with(OpenBill::items)
        .first_or_fail()
        .await
}

struct PreparedLine {
    product_id: u64,
    product_name: String,
    product_category: Option<String>,
    price: i64,
    qty: i64,
    note: Option<String>,
    modifier_ids: Vec<u64>,
    modifiers: Option<Vec<crate::models::ModifierSnapshot>>,
    stock: i64,
}
