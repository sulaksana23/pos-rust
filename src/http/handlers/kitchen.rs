use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use laravel::http::StatusCode;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{Branch, KitchenStatus, KitchenTicket, Setting};
use crate::support::clock::StoreClock;

fn ticket_payload(ticket: &KitchenTicket, clock: &StoreClock) -> Value {
    json!({
        "id": ticket.id,
        "ticket_no": ticket.ticket_no,
        "status": ticket.status,
        "status_label": ticket.status.label(),
        "label": ticket.order_label(),
        "order_type": ticket.order_type,
        "table_number": ticket.table_number,
        "customer_name": ticket.customer_name,
        "note": ticket.note,
        "paid": ticket.transaction_id.is_some(),
        "created_at": clock.time(ticket.created_at),
        "age_minutes": ticket.created_at.diff_in_minutes(&laravel::now().timestamp()).max(0),
        "items": ticket.items.iter().map(|item| json!({
            "id": item.id,
            "product_name": item.product_name,
            "product_category": item.product_category,
            "qty": item.qty,
            "note": item.note,
            "modifiers": item.modifier_summary(),
        })).collect::<Vec<_>>(),
    })
}

fn signature(tickets: &[KitchenTicket]) -> String {
    let mut hasher = DefaultHasher::new();

    for ticket in tickets {
        ticket.id.hash(&mut hasher);
        ticket.status.label().hash(&mut hasher);
        ticket.updated_at.hash(&mut hasher);
        ticket.items.len().hash(&mut hasher);
        ticket.order_label().hash(&mut hasher);
    }

    format!("{:x}", hasher.finish())
}

pub async fn index() -> laravel::Result<Page> {
    let clock = StoreClock::load().await?;
    let tickets: Vec<KitchenTicket> = KitchenTicket::query()
        .filter(KitchenTicket::branch_id.eq(Branch::current_id()) & KitchenTicket::active())
        .with(KitchenTicket::items)
        .order_by(KitchenTicket::created_at)
        .order_by(KitchenTicket::id)
        .get()
        .await?;

    let columns = |status: KitchenStatus| -> Vec<Value> {
        tickets
            .iter()
            .filter(|ticket| ticket.status == status)
            .map(|ticket| ticket_payload(ticket, &clock))
            .collect()
    };

    let pending = columns(KitchenStatus::Pending);
    let cooking = columns(KitchenStatus::Cooking);
    let ready = columns(KitchenStatus::Ready);

    let today = clock.today();
    let (start, end) = clock.days(today, today)?;

    let completed_today = KitchenTicket::query()
        .filter(
            KitchenTicket::branch_id.eq(Branch::current_id())
                & KitchenTicket::status.eq(KitchenStatus::Completed)
                & KitchenTicket::completed_at.ge(start)
                & KitchenTicket::completed_at.lt(end),
        )
        .count()
        .await?;

    let stats = json!({
        "pending": pending.len(),
        "cooking": cooking.len(),
        "ready": ready.len(),
        "completed_today": completed_today,
    });

    let signature = signature(&tickets);

    Ok(inertia::render(
        "Kitchen/Index",
        props! {
            columns => json!({ "pending": pending, "cooking": cooking, "ready": ready }),
            stats,
            signature,
        },
    ))
}

pub async fn feed() -> laravel::Result<Json<Value>> {
    let tickets: Vec<KitchenTicket> = KitchenTicket::query()
        .filter(KitchenTicket::branch_id.eq(Branch::current_id()) & KitchenTicket::active())
        .with(KitchenTicket::items)
        .order_by(KitchenTicket::created_at)
        .order_by(KitchenTicket::id)
        .get()
        .await?;

    let count = |status: KitchenStatus| tickets.iter().filter(|ticket| ticket.status == status).count();

    Ok(Json(json!({
        "signature": signature(&tickets),
        "counts": {
            "pending": count(KitchenStatus::Pending),
            "cooking": count(KitchenStatus::Cooking),
            "ready": count(KitchenStatus::Ready),
        },
        "tickets": tickets.iter().map(|ticket| json!({
            "id": ticket.id,
            "ticket_no": ticket.ticket_no,
            "status": ticket.status,
            "label": ticket.order_label(),
            "items_count": ticket.items.iter().map(|item| item.qty).sum::<i64>(),
        })).collect::<Vec<_>>(),
    })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct StatusForm {
    #[validate(required)]
    pub status: Option<KitchenStatus>,
}

pub async fn update_status(mut ticket: KitchenTicket, Valid(form): Valid<StatusForm>) -> laravel::Result<Json<Value>> {
    let target = form.status.unwrap_or(KitchenStatus::Pending);

    if !ticket.can_transition_to(target) {
        laravel::validation::invalid!(status => format!(
            "Status tiket {} tidak bisa diubah dari {} ke {}.",
            ticket.ticket_no,
            ticket.status.label(),
            target.label(),
        ));
    }

    ticket.transition_to(target).await?;

    crate::events::KitchenTicketsChanged::notify("status", vec![ticket.id], ticket.table_number.as_deref()).await;

    let ticket = KitchenTicket::query()
        .filter(KitchenTicket::id.eq(ticket.id))
        .with(KitchenTicket::items)
        .first_or_fail()
        .await?;

    let clock = StoreClock::load().await?;

    Ok(Json(json!({ "ticket": ticket_payload(&ticket, &clock) })))
}

pub async fn print_ticket(ticket: KitchenTicket) -> laravel::Result<Page> {
    let clock = StoreClock::load().await?;
    let store_name = Setting::store_name().await.unwrap_or_else(|_| "POS".into());
    let ticket = KitchenTicket::query()
        .filter(KitchenTicket::id.eq(ticket.id))
        .with(KitchenTicket::items)
        .first_or_fail()
        .await?;

    Ok(inertia::render(
        "Kitchen/Ticket",
        props! {
            ticket => ticket_payload(&ticket, &clock),
            storeName => store_name,
            printerEnabled => Setting::printer_enabled().await?,
        },
    ))
}

/// Sends a kitchen ticket straight to the configured thermal printer.
pub async fn print_thermal(ticket: KitchenTicket, request: Request) -> laravel::Result<Response> {
    match crate::support::thermal::print_kitchen_ticket(ticket.id).await {
        Ok(()) => {
            if request.wants_json() {
                return Ok(Json(json!({ "printed": true })).into_response());
            }

            inertia::flash("success", "Tiket dapur berhasil dikirim ke printer.")?;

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
