use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::civil::{Date, Time};
use laravel::validation::invalid;
use serde_json::json;

use crate::http::handlers::tables::active_tables;
use crate::models::{Branch, DiningTable, ReservationStatus, TableReservation, User};
use crate::support::clock::StoreClock;

#[laravel::query]
pub struct ReservationFilters {
    date: Option<String>,
    status: Option<ReservationStatus>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ReservationForm {
    #[validate(required)]
    pub dining_table_id: u64,
    #[validate(required, max_length(100))]
    pub customer_name: String,
    #[validate(max_length(30))]
    pub customer_phone: Option<String>,
    #[validate(required, min_value(1), max_value(100))]
    pub party_size: i64,
    #[validate(required)]
    pub reserved_date: String,
    #[validate(required)]
    pub reserved_time: String,
    #[validate(max_length(255))]
    pub note: Option<String>,
}

impl ReservationForm {
    /// Builds the validated reservation attributes, checking the table is active and the slot free.
    async fn into_data(self, ignore_id: Option<u64>) -> laravel::Result<ReservationData> {
        let table = DiningTable::query()
            .filter(
                DiningTable::id.eq(self.dining_table_id)
                    & DiningTable::branch_id.eq(Branch::current_id())
                    & DiningTable::active(),
            )
            .first()
            .await?;

        let Some(table) = table else {
            invalid!(dining_table_id => "Meja yang dipilih tidak ditemukan atau sudah tidak aktif.");
        };

        let date = self
            .reserved_date
            .trim()
            .parse::<Date>()
            .map_err(|_| ())
            .map_err(|_| ());
        let date = match date {
            Ok(date) => date,
            Err(()) => invalid!(reserved_date => "Tanggal reservasi tidak valid."),
        };

        let time = parse_time(self.reserved_time.trim()).ok_or(()).map_err(|_| ());
        let time = match time {
            Ok(time) => time,
            Err(()) => invalid!(reserved_time => "Jam reservasi tidak valid (format HH:MM)."),
        };

        let reserved_at = date.at(time.hour(), time.minute(), 0, 0);

        if TableReservation::has_conflict(table.id, reserved_at, ignore_id).await? {
            invalid!(reserved_time => format!(
                "Meja {} sudah punya reservasi aktif dalam {} menit di sekitar jam tersebut.",
                table.number,
                crate::models::SLOT_MINUTES,
            ));
        }

        let customer_phone = self
            .customer_phone
            .map(|phone| phone.trim().to_owned())
            .filter(|phone| !phone.is_empty());
        let note = self
            .note
            .map(|note| note.trim().to_owned())
            .filter(|note| !note.is_empty());

        Ok(ReservationData {
            dining_table_id: table.id,
            table_number: table.number,
            customer_name: self.customer_name.trim().to_owned(),
            customer_phone,
            party_size: self.party_size,
            reserved_at,
            note,
        })
    }
}

struct ReservationData {
    dining_table_id: u64,
    table_number: String,
    customer_name: String,
    customer_phone: Option<String>,
    party_size: i64,
    reserved_at: laravel::time::civil::DateTime,
    note: Option<String>,
}

fn parse_time(value: &str) -> Option<Time> {
    let mut parts = value.split(':');
    let hour: i8 = parts.next()?.parse().ok()?;
    let minute: i8 = parts.next()?.parse().ok()?;

    if parts.next().is_some() || value.len() != 5 {
        return None;
    }

    Time::new(hour, minute, 0, 0).ok()
}

fn index_url(date: &str) -> String {
    format!("/reservations?date={date}")
}

pub async fn index(Query(filters): Query<ReservationFilters>) -> laravel::Result<Page> {
    let clock = StoreClock::load().await?;
    let date = match filters.date.as_deref().and_then(|value| value.parse::<Date>().ok()) {
        Some(date) => date,
        None => clock.today(),
    };

    let date_string = date.to_string();
    let start = date.at(0, 0, 0, 0);
    let end = start.checked_add(1.day())?;

    let day_reservations: Vec<TableReservation> = TableReservation::query()
        .filter(
            TableReservation::branch_id.eq(Branch::current_id())
                & TableReservation::reserved_at.ge(start)
                & TableReservation::reserved_at.lt(end),
        )
        .order_by(TableReservation::reserved_at)
        .order_by(TableReservation::id)
        .get()
        .await?;

    let reservations: Vec<&TableReservation> = day_reservations
        .iter()
        .filter(|reservation| filters.status.is_none_or(|status| reservation.status == status))
        .collect();

    let count = |status: ReservationStatus| day_reservations.iter().filter(|r| r.status == status).count();
    let summary = json!({
        "total": day_reservations.len(),
        "booked": count(ReservationStatus::Booked),
        "seated": count(ReservationStatus::Seated),
        "done": count(ReservationStatus::Done),
        "cancelled": count(ReservationStatus::Cancelled),
        "guests": day_reservations
            .iter()
            .filter(|r| r.status != ReservationStatus::Cancelled)
            .map(|r| r.party_size)
            .sum::<i64>(),
    });

    let tables: Vec<serde_json::Value> = active_tables()
        .await?
        .into_iter()
        .map(|table| {
            json!({
                "id": table.id,
                "number": table.number,
                "capacity": table.capacity,
                "label": table.label(),
            })
        })
        .collect();

    let statuses: Vec<serde_json::Value> = ReservationStatus::CHOICES
        .into_iter()
        .map(|status| json!({ "value": status, "label": status.label() }))
        .collect();

    let reservations: Vec<serde_json::Value> = reservations
        .iter()
        .map(|reservation| {
            json!({
                "id": reservation.id,
                "dining_table_id": reservation.dining_table_id,
                "table_number": reservation.table_number,
                "customer_name": reservation.customer_name,
                "customer_phone": reservation.customer_phone,
                "party_size": reservation.party_size,
                "reserved_date": reservation.reserved_date(),
                "reserved_time": reservation.reserved_time(),
                "note": reservation.note,
                "status": reservation.status,
                "status_label": reservation.status.label(),
            })
        })
        .collect();

    Ok(inertia::render(
        "Reservations/Index",
        props! {
            date => date_string,
            status => filters.status,
            statuses,
            reservations,
            summary,
            tables,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<ReservationForm>,
) -> laravel::Result<Redirect> {
    let data = form.into_data(None).await?;
    let date = data.reserved_at.date().to_string();
    let message = format!(
        "Reservasi {} untuk Meja {} dicatat.",
        data.customer_name, data.table_number
    );

    create!(TableReservation {
        branch_id: Branch::current_id(),
        dining_table_id: Some(data.dining_table_id),
        table_number: &data.table_number,
        customer_name: &data.customer_name,
        customer_phone: data.customer_phone,
        party_size: data.party_size,
        reserved_at: data.reserved_at,
        note: data.note,
        status: ReservationStatus::Booked,
        user_id: Some(user.id),
    })
    .await?;

    inertia::flash("success", message)?;

    Ok(Redirect::to(index_url(&date)))
}

pub async fn update(reservation: TableReservation, Valid(form): Valid<ReservationForm>) -> laravel::Result<Redirect> {
    let current_date = reservation.reserved_date();

    if reservation.status != ReservationStatus::Booked {
        inertia::flash("error", "Hanya reservasi berstatus Dipesan yang bisa diubah.")?;

        return Ok(Redirect::to(index_url(&current_date)));
    }

    let data = form.into_data(Some(reservation.id)).await?;
    let new_date = data.reserved_at.date().to_string();

    update!(TableReservation::query().filter(TableReservation::id.eq(reservation.id)) {
        dining_table_id: Some(data.dining_table_id),
        table_number: &data.table_number,
        customer_name: &data.customer_name,
        customer_phone: data.customer_phone,
        party_size: data.party_size,
        reserved_at: data.reserved_at,
        note: data.note,
    })
    .await?;

    inertia::flash("success", "Reservasi berhasil diperbarui.")?;

    Ok(Redirect::to(index_url(&new_date)))
}

pub async fn seat(reservation: TableReservation) -> laravel::Result<Redirect> {
    let date = reservation.reserved_date();

    if reservation.status != ReservationStatus::Booked {
        inertia::flash("error", "Reservasi ini tidak bisa didudukkan.")?;

        return Ok(Redirect::to(index_url(&date)));
    }

    let table = match reservation.dining_table_id {
        Some(id) => DiningTable::query().filter(DiningTable::id.eq(id)).first().await?,
        None => None,
    };

    if !table.as_ref().is_some_and(|table| table.is_active) {
        inertia::flash(
            "error",
            format!(
                "Meja {} sudah tidak aktif. Pindahkan reservasi ke meja lain dulu.",
                reservation.table_number,
            ),
        )?;

        return Ok(Redirect::to(index_url(&date)));
    }

    update!(TableReservation::query().filter(TableReservation::id.eq(reservation.id)) {
        status: ReservationStatus::Seated,
        seated_at: Some(laravel::now().timestamp()),
    })
    .await?;

    inertia::flash(
        "success",
        format!(
            "Reservasi {} didudukkan di Meja {}. Buat pesanannya di layar kasir.",
            reservation.customer_name, reservation.table_number,
        ),
    )?;

    Ok(Redirect::to(format!(
        "/kasir?table={}&customer={}",
        encode_query(&reservation.table_number),
        encode_query(&reservation.customer_name),
    )))
}

pub async fn complete(reservation: TableReservation) -> laravel::Result<Redirect> {
    let date = reservation.reserved_date();

    if reservation.status != ReservationStatus::Seated {
        inertia::flash("error", "Hanya reservasi yang sudah duduk yang bisa diselesaikan.")?;

        return Ok(Redirect::to(index_url(&date)));
    }

    update!(TableReservation::query().filter(TableReservation::id.eq(reservation.id)) {
        status: ReservationStatus::Done,
    })
    .await?;

    inertia::flash("success", "Reservasi selesai.")?;

    Ok(Redirect::to(index_url(&date)))
}

pub async fn cancel(reservation: TableReservation) -> laravel::Result<Redirect> {
    let date = reservation.reserved_date();

    if reservation.status != ReservationStatus::Booked {
        inertia::flash("error", "Hanya reservasi berstatus Dipesan yang bisa dibatalkan.")?;

        return Ok(Redirect::to(index_url(&date)));
    }

    update!(TableReservation::query().filter(TableReservation::id.eq(reservation.id)) {
        status: ReservationStatus::Cancelled,
    })
    .await?;

    inertia::flash("success", "Reservasi dibatalkan.")?;

    Ok(Redirect::to(index_url(&date)))
}

fn encode_query(value: &str) -> String {
    let mut encoded = String::new();

    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => encoded.push(byte as char),
            other => encoded.push_str(&format!("%{other:02X}")),
        }
    }

    encoded
}
