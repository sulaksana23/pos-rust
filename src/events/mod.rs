use laravel::event::Event;

use crate::models::{Branch, DiningTable};

/// The kitchen board changed: a ticket was created, refreshed, removed, or moved.
#[derive(Event)]
pub struct KitchenTicketsChanged {
    pub action: String,
    pub ticket_ids: Vec<u64>,
    pub table_number: Option<String>,
}

/// A table's QR order status changed; the customer page refetches its bill.
#[derive(Event)]
pub struct SelfOrderStatusChanged {
    pub token: String,
}

impl KitchenTicketsChanged {
    /// Notifies the kitchen board and, when the order belongs to a table, its QR page.
    pub async fn notify(action: &str, ticket_ids: Vec<u64>, table_number: Option<&str>) {
        let token = match table_number {
            Some(number) => DiningTable::query()
                .filter(DiningTable::branch_id.eq(Branch::current_id()) & DiningTable::number.eq(number))
                .first()
                .await
                .ok()
                .flatten()
                .and_then(|table| table.public_token),
            None => None,
        };

        let event = KitchenTicketsChanged {
            action: action.to_owned(),
            ticket_ids,
            table_number: table_number.map(str::to_owned),
        };

        if event.dispatch().await.is_err() {
            tracing::warn!(action, "Gagal mengirim event perubahan tiket dapur");
        }

        if let Some(token) = token
            && (SelfOrderStatusChanged { token }).dispatch().await.is_err()
        {
            tracing::warn!("Gagal mengirim event status pesanan mandiri");
        }
    }
}
