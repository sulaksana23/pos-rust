use laravel::db::Condition;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::civil::DateTime;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

/// Minutes one reservation slot occupies a table; used for the conflict check.
pub const SLOT_MINUTES: i64 = 90;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ReservationStatus {
    Booked,
    Seated,
    Done,
    Cancelled,
}

impl ReservationStatus {
    pub const CHOICES: [ReservationStatus; 4] = [
        ReservationStatus::Booked,
        ReservationStatus::Seated,
        ReservationStatus::Done,
        ReservationStatus::Cancelled,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ReservationStatus::Booked => "Dipesan",
            ReservationStatus::Seated => "Duduk",
            ReservationStatus::Done => "Selesai",
            ReservationStatus::Cancelled => "Batal",
        }
    }
}

#[model]
pub struct TableReservation {
    pub id: u64,
    #[default]
    pub branch_id: u64,
    pub dining_table_id: Option<u64>,
    pub table_number: String,
    pub customer_name: String,
    pub customer_phone: Option<String>,
    #[default]
    pub party_size: i64,
    pub reserved_at: DateTime,
    pub note: Option<String>,
    #[default]
    pub status: ReservationStatus,
    pub seated_at: Option<Timestamp>,
    pub user_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl TableReservation {
    pub fn active() -> Condition {
        TableReservation::status.eq(ReservationStatus::Booked) | TableReservation::status.eq(ReservationStatus::Seated)
    }

    pub fn reserved_date(&self) -> String {
        format!(
            "{:04}-{:02}-{:02}",
            self.reserved_at.year(),
            self.reserved_at.month(),
            self.reserved_at.day()
        )
    }

    pub fn reserved_time(&self) -> String {
        format!("{:02}:{:02}", self.reserved_at.hour(), self.reserved_at.minute())
    }

    pub fn label(&self) -> String {
        format!("Meja {} · {}", self.table_number, self.customer_name)
    }

    /// Is there another active reservation for this table overlapping the 90 minute slot?
    pub async fn has_conflict(table_id: u64, reserved_at: DateTime, ignore_id: Option<u64>) -> laravel::Result<bool> {
        let start = reserved_at.checked_sub(SLOT_MINUTES.minutes())?;
        let end = reserved_at.checked_add(SLOT_MINUTES.minutes())?;

        let mut query = TableReservation::query().filter(
            TableReservation::dining_table_id.eq(table_id)
                & TableReservation::active()
                & TableReservation::reserved_at.gt(start)
                & TableReservation::reserved_at.lt(end),
        );

        if let Some(ignore_id) = ignore_id {
            query = query.filter(TableReservation::id.ne(ignore_id));
        }

        Ok(query.first().await?.is_some())
    }
}

#[factory(TableReservation)]
pub struct TableReservationFactory;

impl TableReservationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<TableReservation> {
        create!(TableReservation {
            table_number: "5",
            customer_name: fake.name(),
            reserved_at: laravel::now().datetime(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_span_is_ninety_minutes() {
        assert_eq!(SLOT_MINUTES, 90);
    }
}
