use laravel::db::{Condition, Json};
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{ModifierSnapshot, OrderType};
use crate::support::clock::StoreClock;
use crate::support::money;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum KitchenStatus {
    Pending,
    Cooking,
    Ready,
    Completed,
}

impl KitchenStatus {
    pub fn label(self) -> &'static str {
        match self {
            KitchenStatus::Pending => "Antri",
            KitchenStatus::Cooking => "Dimasak",
            KitchenStatus::Ready => "Siap",
            KitchenStatus::Completed => "Selesai",
        }
    }

    /// Allowed moves: forward one step, or back one step to undo a misclick. Completed is final.
    pub fn allows(self, target: KitchenStatus) -> bool {
        matches!(
            (self, target),
            (KitchenStatus::Pending, KitchenStatus::Cooking)
                | (KitchenStatus::Cooking, KitchenStatus::Ready | KitchenStatus::Pending)
                | (KitchenStatus::Ready, KitchenStatus::Completed | KitchenStatus::Cooking)
        )
    }
}

#[model]
pub struct KitchenTicket {
    pub id: u64,
    #[default]
    pub branch_id: u64,
    pub ticket_no: String,
    pub open_bill_id: Option<u64>,
    pub transaction_id: Option<u64>,
    #[default]
    pub order_type: OrderType,
    pub table_number: Option<String>,
    pub customer_name: Option<String>,
    pub note: Option<String>,
    #[default]
    pub status: KitchenStatus,
    pub user_id: Option<u64>,
    pub started_at: Option<Timestamp>,
    pub ready_at: Option<Timestamp>,
    pub completed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub items: HasMany<KitchenTicketItem>,
}

impl KitchenTicket {
    pub fn active() -> Condition {
        KitchenTicket::status.ne(KitchenStatus::Completed)
    }

    pub async fn next_ticket_no() -> laravel::Result<String> {
        let clock = StoreClock::load().await?;
        let prefix = format!("KT-{}-", clock.now().format("%Y%m%d"));

        let last = KitchenTicket::query()
            .filter(KitchenTicket::ticket_no.starts_with(&prefix))
            .pluck(KitchenTicket::ticket_no)
            .await?
            .iter()
            .filter_map(|ticket_no| ticket_no[prefix.len()..].parse::<u32>().ok())
            .max()
            .unwrap_or(0);

        Ok(format!("{prefix}{:04}", last + 1))
    }

    pub fn order_label(&self) -> String {
        let mut parts = vec![self.order_type.label().to_owned()];

        if self.order_type == OrderType::DineIn
            && let Some(table) = self.table_number.as_deref().filter(|table| !table.is_empty())
        {
            parts.push(format!("Meja {table}"));
        }

        if let Some(name) = self.customer_name.as_deref().filter(|name| !name.is_empty()) {
            parts.push(name.to_owned());
        }

        parts.join(" · ")
    }

    pub fn can_transition_to(&self, target: KitchenStatus) -> bool {
        self.status.allows(target)
    }

    /// Moves the ticket to a new status and records the matching timestamps.
    pub async fn transition_to(&mut self, target: KitchenStatus) -> laravel::Result<bool> {
        if !self.can_transition_to(target) {
            return Ok(false);
        }

        let now = laravel::now().timestamp();
        let (started_at, ready_at) = match target {
            KitchenStatus::Pending => (None, None),
            KitchenStatus::Cooking => (self.started_at.or(Some(now)), None),
            KitchenStatus::Ready => (self.started_at.or(Some(now)), Some(now)),
            KitchenStatus::Completed => (self.started_at, self.ready_at),
        };
        let completed_at = if target == KitchenStatus::Completed {
            Some(now)
        } else {
            self.completed_at
        };

        update!(KitchenTicket::query().filter(KitchenTicket::id.eq(self.id)) {
            status: target,
            started_at,
            ready_at,
            completed_at,
        })
        .await?;

        self.status = target;
        self.started_at = started_at;
        self.ready_at = ready_at;
        self.completed_at = completed_at;

        Ok(true)
    }
}

#[model]
pub struct KitchenTicketItem {
    pub id: u64,
    pub kitchen_ticket_id: u64,
    pub product_id: Option<u64>,
    pub product_name: String,
    pub product_category: Option<String>,
    pub qty: i64,
    pub note: Option<String>,
    pub modifiers: Option<Json<Vec<ModifierSnapshot>>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl KitchenTicketItem {
    pub fn modifier_summary(&self) -> Option<String> {
        let modifiers = self.modifiers.as_ref()?;

        if modifiers.is_empty() {
            return None;
        }

        Some(
            modifiers
                .iter()
                .map(|modifier| {
                    if modifier.price > 0 {
                        format!("{} (+{})", modifier.name, money::rupiah(modifier.price))
                    } else {
                        modifier.name.clone()
                    }
                })
                .collect::<Vec<_>>()
                .join(", "),
        )
    }
}

#[factory(KitchenTicket)]
pub struct KitchenTicketFactory;

impl KitchenTicketFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<KitchenTicket> {
        create!(KitchenTicket {
            ticket_no: format!("KT-{}", fake.unique().alphanumeric(10).to_uppercase())
        })
    }
}
