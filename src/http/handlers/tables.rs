use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules};
use serde_json::json;

use crate::models::{Branch, DiningTable, KitchenStatus, KitchenTicket, OpenBill, Setting, TableReservation};
use crate::support::clock::StoreClock;
use crate::support::qr;

#[laravel::input]
#[validate(authenticated, rules = Self::rules)]
pub struct TableForm {
    #[validate(required, max_length(20))]
    pub number: String,
    #[validate(min_value(1), max_value(100))]
    pub capacity: Option<i64>,
    pub is_active: Option<bool>,
}

impl TableForm {
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let existing: Option<DiningTable> = match request.route("dining_table") {
            Some(_) => Some(request.bound().await?),
            None => None,
        };

        let number = match &existing {
            Some(table) => Rule::unique(DiningTable::number)
                .filter(DiningTable::branch_id.eq(Branch::current_id()))
                .ignore(table.id),
            None => Rule::unique(DiningTable::number).filter(DiningTable::branch_id.eq(Branch::current_id())),
        };

        Ok(rules.field("number", [number]))
    }
}

/// Active tables sorted naturally by number ("2" before "10").
pub async fn active_tables() -> laravel::Result<Vec<DiningTable>> {
    let mut tables: Vec<DiningTable> = DiningTable::query()
        .filter(DiningTable::branch_id.eq(Branch::current_id()) & DiningTable::active())
        .get()
        .await?;

    sort_tables(&mut tables);

    Ok(tables)
}

pub fn sort_tables(tables: &mut [DiningTable]) {
    tables.sort_by(|left, right| (left.number.len(), &left.number).cmp(&(right.number.len(), &right.number)));
}

pub async fn index() -> laravel::Result<Page> {
    let clock = StoreClock::load().await?;
    let mut tables: Vec<DiningTable> = DiningTable::query()
        .filter(DiningTable::branch_id.eq(Branch::current_id()))
        .get()
        .await?;
    sort_tables(&mut tables);

    let open_bills: Vec<OpenBill> = OpenBill::query()
        .filter(
            OpenBill::branch_id.eq(Branch::current_id())
                & OpenBill::order_type.eq(crate::models::OrderType::DineIn)
                & OpenBill::table_number.is_not_null(),
        )
        .with(OpenBill::items)
        .order_by(OpenBill::id.desc())
        .get()
        .await?;

    let mut bills_by_table: HashMap<String, OpenBill> = HashMap::new();

    for bill in open_bills {
        if let Some(number) = bill.table_number.clone() {
            bills_by_table.entry(number).or_insert(bill);
        }
    }

    let today = clock.today();
    let start = today.at(0, 0, 0, 0);
    let end = start.checked_add(1.day())?;

    let reservations: Vec<TableReservation> = TableReservation::query()
        .filter(
            TableReservation::branch_id.eq(Branch::current_id())
                & TableReservation::active()
                & TableReservation::reserved_at.ge(start)
                & TableReservation::reserved_at.lt(end),
        )
        .order_by(TableReservation::reserved_at)
        .get()
        .await?;

    let mut reserved_by_table: HashMap<String, Vec<TableReservation>> = HashMap::new();

    for reservation in reservations {
        reserved_by_table
            .entry(reservation.table_number.clone())
            .or_default()
            .push(reservation);
    }

    let payload: Vec<serde_json::Value> = tables
        .iter()
        .map(|table| {
            let bill = bills_by_table.get(&table.number);
            let table_reservations = reserved_by_table.get(&table.number).cloned().unwrap_or_default();

            json!({
                "id": table.id,
                "number": table.number,
                "label": table.label(),
                "capacity": table.capacity,
                "is_active": table.is_active,
                "order_url": table.order_path(),
                "occupied": bill.is_some(),
                "open_bill": bill.map(|bill| json!({
                    "id": bill.id,
                    "code": bill.code,
                    "label": bill.label(),
                    "total": bill.total(),
                    "items_count": bill.items_count(),
                    "updated_at": clock.short_stamp(bill.updated_at),
                })),
                "reservations": table_reservations.iter().map(|reservation| json!({
                    "id": reservation.id,
                    "customer_name": reservation.customer_name,
                    "reserved_time": reservation.reserved_time(),
                    "party_size": reservation.party_size,
                    "status": reservation.status,
                    "status_label": reservation.status.label(),
                })).collect::<Vec<_>>(),
            })
        })
        .collect();

    let active = tables.iter().filter(|table| table.is_active).count();
    let occupied = tables
        .iter()
        .filter(|table| bills_by_table.contains_key(&table.number))
        .count();
    let reserved = tables
        .iter()
        .filter(|table| {
            table.is_active
                && !bills_by_table.contains_key(&table.number)
                && reserved_by_table.contains_key(&table.number)
        })
        .count();
    let reservation_count: usize = tables
        .iter()
        .filter(|table| table.is_active)
        .map(|table| reserved_by_table.get(&table.number).map(Vec::len).unwrap_or(0))
        .sum();

    let summary = json!({
        "total": tables.len(),
        "active": active,
        "occupied": occupied,
        "reserved": reserved,
        "reservations": reservation_count,
    });

    Ok(inertia::render("Tables/Index", props! { tables => payload, summary }))
}

pub async fn store(Valid(form): Valid<TableForm>) -> laravel::Result<Redirect> {
    create!(DiningTable {
        branch_id: Branch::current_id(),
        number: form.number.trim(),
        public_token: Some(DiningTable::new_token()),
        capacity: form.capacity,
        is_active: form.is_active.unwrap_or(true),
    })
    .await?;

    inertia::flash("success", "Meja berhasil ditambahkan.")?;

    Ok(Redirect::to("/tables"))
}

pub async fn update(table: DiningTable, Valid(form): Valid<TableForm>) -> laravel::Result<Redirect> {
    let new_number = form.number.trim().to_owned();
    let old_number = table.number.clone();

    if new_number != old_number {
        let has_bills = OpenBill::query()
            .filter(OpenBill::branch_id.eq(Branch::current_id()) & OpenBill::table_number.eq(&old_number))
            .exists()
            .await?;

        if has_bills {
            inertia::flash(
                "error",
                format!(
                    "Meja {old_number} masih punya pesanan terbuka. Pindahkan dulu pesanannya sebelum mengganti nomor meja."
                ),
            )?;

            return Ok(Redirect::to("/tables"));
        }

        let has_reservations = TableReservation::query()
            .filter(TableReservation::dining_table_id.eq(table.id) & TableReservation::active())
            .exists()
            .await?;

        if has_reservations {
            inertia::flash(
                "error",
                format!(
                    "Meja {old_number} masih punya reservasi aktif. Selesaikan atau batalkan reservasinya sebelum mengganti nomor meja."
                ),
            )?;

            return Ok(Redirect::to("/tables"));
        }

        update!(KitchenTicket::query().filter(KitchenTicket::branch_id.eq(Branch::current_id()) & KitchenTicket::table_number.eq(&old_number) & KitchenTicket::status.ne(KitchenStatus::Completed)) {
            table_number: &new_number,
        })
        .await?;
    }

    update!(DiningTable::query().filter(DiningTable::id.eq(table.id)) {
        number: &new_number,
        capacity: form.capacity,
        is_active: form.is_active.unwrap_or(false),
    })
    .await?;

    inertia::flash("success", "Meja berhasil diperbarui.")?;

    Ok(Redirect::to("/tables"))
}

pub async fn destroy(table: DiningTable) -> laravel::Result<Redirect> {
    let has_bills = OpenBill::query()
        .filter(OpenBill::branch_id.eq(Branch::current_id()) & OpenBill::table_number.eq(&table.number))
        .exists()
        .await?;

    if has_bills {
        inertia::flash(
            "error",
            format!(
                "Meja {} masih punya pesanan terbuka. Selesaikan atau pindahkan pesanannya dulu.",
                table.number
            ),
        )?;

        return Ok(Redirect::to("/tables"));
    }

    let has_reservations = TableReservation::query()
        .filter(TableReservation::dining_table_id.eq(table.id) & TableReservation::active())
        .exists()
        .await?;

    if has_reservations {
        inertia::flash(
            "error",
            format!(
                "Meja {} masih punya reservasi aktif. Batalkan atau pindahkan reservasinya dulu.",
                table.number
            ),
        )?;

        return Ok(Redirect::to("/tables"));
    }

    DiningTable::query()
        .filter(DiningTable::id.eq(table.id))
        .delete()
        .await?;

    inertia::flash("success", "Meja berhasil dihapus.")?;

    Ok(Redirect::to("/tables"))
}

/// Printable page with the customer self-order QR code for a table.
pub async fn qr_page(table: DiningTable, request: Request) -> laravel::Result<Page> {
    Branch::enter(table.branch_id);

    let origin = origin_of(&request.full_url());
    let order_url = format!("{origin}{}", table.order_path());
    let svg = qr::svg(&order_url, 8, 4)?;

    let store_name = Setting::store_name().await.unwrap_or_else(|_| "POS".into());
    let store_address = Branch::current_address().await?;
    let store_phone = Branch::current_phone().await?;

    Ok(inertia::render(
        "Tables/Qr",
        props! {
            table => json!({
                "id": table.id,
                "number": table.number,
                "label": table.label(),
                "is_active": table.is_active,
            }),
            orderUrl => order_url,
            qrSvg => svg,
            storeName => store_name,
            storeAddress => store_address,
            storePhone => store_phone,
        },
    ))
}

fn origin_of(url: &str) -> String {
    let Some(scheme_end) = url.find("://") else {
        return String::new();
    };

    match url[scheme_end + 3..].find('/') {
        Some(path_start) => url[..scheme_end + 3 + path_start].to_owned(),
        None => url.to_owned(),
    }
}
