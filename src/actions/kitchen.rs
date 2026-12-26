use laravel::model::{create, update};

use crate::events::KitchenTicketsChanged;
use crate::models::{
    Branch, KitchenStatus, KitchenTicket, KitchenTicketItem, ModifierSnapshot, OpenBill, OpenBillItem, OrderType,
    Transaction, TransactionItem,
};

#[derive(Clone)]
struct TicketRow {
    product_id: Option<u64>,
    product_name: String,
    product_category: Option<String>,
    qty: i64,
    note: Option<String>,
    modifiers: Option<Vec<ModifierSnapshot>>,
}

impl TicketRow {
    fn identity(&self) -> String {
        format!(
            "{}|{}|{}|{}",
            self.product_id.unwrap_or_default(),
            self.qty,
            self.note.clone().unwrap_or_default(),
            serde_json::to_string(&self.modifiers).unwrap_or_default(),
        )
    }
}

/// Creates or refreshes the kitchen ticket for an open bill. When the items change the
/// ticket goes back to the queue (pending).
pub async fn sync_for_open_bill(bill: &OpenBill) -> laravel::Result<Option<KitchenTicket>> {
    let items: Vec<OpenBillItem> = OpenBillItem::query()
        .filter(OpenBillItem::open_bill_id.eq(bill.id))
        .order_by(OpenBillItem::id)
        .get()
        .await?;

    if items.is_empty() || bill.skip_kitchen_ticket {
        return Ok(None);
    }

    let rows: Vec<TicketRow> = items
        .iter()
        .map(|item| TicketRow {
            product_id: Some(item.product_id),
            product_name: item.product_name.clone(),
            product_category: item.product_category.clone(),
            qty: item.qty,
            note: item.note.clone(),
            modifiers: item.modifiers.as_ref().map(|modifiers| modifiers.to_vec()),
        })
        .collect();

    let existing = KitchenTicket::query()
        .filter(KitchenTicket::open_bill_id.eq(bill.id) & KitchenTicket::active())
        .order_by(KitchenTicket::id.desc())
        .first()
        .await?;

    let Some(mut existing) = existing else {
        return Ok(Some(create_ticket(bill, None, &rows).await?));
    };

    let existing_items: Vec<KitchenTicketItem> = KitchenTicketItem::query()
        .filter(KitchenTicketItem::kitchen_ticket_id.eq(existing.id))
        .order_by(KitchenTicketItem::id)
        .get()
        .await?;

    let mut existing_keys: Vec<String> = existing_items
        .iter()
        .map(|item| {
            TicketRow {
                product_id: item.product_id,
                product_name: item.product_name.clone(),
                product_category: item.product_category.clone(),
                qty: item.qty,
                note: item.note.clone(),
                modifiers: item.modifiers.as_ref().map(|modifiers| modifiers.to_vec()),
            }
            .identity()
        })
        .collect();
    let mut new_keys: Vec<String> = rows.iter().map(TicketRow::identity).collect();
    existing_keys.sort();
    new_keys.sort();

    let header_changed = existing.order_type != bill.order_type
        || existing.table_number != bill.table_number
        || existing.customer_name != bill.customer_name
        || existing.note != bill.note;

    if existing_keys == new_keys {
        if header_changed {
            update!(KitchenTicket::query().filter(KitchenTicket::id.eq(existing.id)) {
                order_type: bill.order_type,
                table_number: bill.table_number.clone(),
                customer_name: bill.customer_name.clone(),
                note: bill.note.clone(),
            })
            .await?;

            KitchenTicketsChanged::notify("updated", vec![existing.id], bill.table_number.as_deref()).await;
        }

        return Ok(Some(existing));
    }

    KitchenTicketItem::query()
        .filter(KitchenTicketItem::kitchen_ticket_id.eq(existing.id))
        .delete()
        .await?;

    for row in &rows {
        create!(existing.items() {
            product_id: row.product_id,
            product_name: &row.product_name,
            product_category: row.product_category.clone(),
            qty: row.qty,
            note: row.note.clone(),
            modifiers: row.modifiers.clone(),
        })
        .await?;
    }

    update!(KitchenTicket::query().filter(KitchenTicket::id.eq(existing.id)) {
        order_type: bill.order_type,
        table_number: bill.table_number.clone(),
        customer_name: bill.customer_name.clone(),
        note: bill.note.clone(),
        status: KitchenStatus::Pending,
        started_at: None::<laravel::time::Timestamp>,
        ready_at: None::<laravel::time::Timestamp>,
    })
    .await?;

    existing.status = KitchenStatus::Pending;

    KitchenTicketsChanged::notify("updated", vec![existing.id], bill.table_number.as_deref()).await;

    Ok(Some(existing))
}

/// Creates the kitchen ticket for a direct sale.
pub async fn create_for_transaction(transaction: &Transaction) -> laravel::Result<Option<KitchenTicket>> {
    let items: Vec<TransactionItem> = TransactionItem::query()
        .filter(TransactionItem::transaction_id.eq(transaction.id))
        .order_by(TransactionItem::id)
        .get()
        .await?;

    if items.is_empty() {
        return Ok(None);
    }

    let rows: Vec<TicketRow> = items
        .iter()
        .map(|item| TicketRow {
            product_id: Some(item.product_id),
            product_name: item.product_name.clone(),
            product_category: item.product_category.clone(),
            qty: item.qty,
            note: item.note.clone(),
            modifiers: item.modifiers.as_ref().map(|modifiers| modifiers.to_vec()),
        })
        .collect();

    let ticket = create_with(
        None,
        Some(transaction.id),
        transaction.order_type,
        transaction.table_number.clone(),
        transaction.customer_name.clone(),
        transaction.order_note.clone(),
        Some(transaction.user_id),
        &rows,
    )
    .await?;

    Ok(Some(ticket))
}

/// Links an open bill's ticket to the sale that paid it, so the kitchen keeps tracking it.
pub async fn link_open_bill_ticket(
    bill: &OpenBill,
    transaction: &Transaction,
) -> laravel::Result<Option<KitchenTicket>> {
    let ticket = KitchenTicket::query()
        .filter(KitchenTicket::open_bill_id.eq(bill.id) & KitchenTicket::active())
        .order_by(KitchenTicket::id.desc())
        .first()
        .await?;

    let Some(ticket) = ticket else {
        if bill.skip_kitchen_ticket {
            return Ok(None);
        }

        let items: Vec<TransactionItem> = TransactionItem::query()
            .filter(TransactionItem::transaction_id.eq(transaction.id))
            .order_by(TransactionItem::id)
            .get()
            .await?;

        if items.is_empty() {
            return Ok(None);
        }

        let rows: Vec<TicketRow> = items
            .iter()
            .map(|item| TicketRow {
                product_id: Some(item.product_id),
                product_name: item.product_name.clone(),
                product_category: item.product_category.clone(),
                qty: item.qty,
                note: item.note.clone(),
                modifiers: item.modifiers.as_ref().map(|modifiers| modifiers.to_vec()),
            })
            .collect();

        let ticket = create_with(
            None,
            Some(transaction.id),
            transaction.order_type,
            transaction.table_number.clone().or_else(|| bill.table_number.clone()),
            transaction.customer_name.clone().or_else(|| bill.customer_name.clone()),
            transaction.order_note.clone().or_else(|| bill.note.clone()),
            Some(transaction.user_id),
            &rows,
        )
        .await?;

        return Ok(Some(ticket));
    };

    update!(KitchenTicket::query().filter(KitchenTicket::id.eq(ticket.id)) {
        transaction_id: transaction.id,
        open_bill_id: None::<u64>,
    })
    .await?;

    KitchenTicketsChanged::notify("updated", vec![ticket.id], bill.table_number.as_deref()).await;

    Ok(Some(ticket))
}

async fn create_ticket(
    bill: &OpenBill,
    transaction_id: Option<u64>,
    rows: &[TicketRow],
) -> laravel::Result<KitchenTicket> {
    create_with(
        Some(bill.id),
        transaction_id,
        bill.order_type,
        bill.table_number.clone(),
        bill.customer_name.clone(),
        bill.note.clone(),
        bill.user_id,
        rows,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn create_with(
    open_bill_id: Option<u64>,
    transaction_id: Option<u64>,
    order_type: OrderType,
    table_number: Option<String>,
    customer_name: Option<String>,
    note: Option<String>,
    user_id: Option<u64>,
    rows: &[TicketRow],
) -> laravel::Result<KitchenTicket> {
    let ticket = create!(KitchenTicket {
        branch_id: Branch::current_id(),
        ticket_no: KitchenTicket::next_ticket_no().await?,
        open_bill_id,
        transaction_id,
        order_type,
        table_number,
        customer_name,
        note,
        user_id,
    })
    .await?;

    for row in rows {
        create!(ticket.items() {
            product_id: row.product_id,
            product_name: &row.product_name,
            product_category: row.product_category.clone(),
            qty: row.qty,
            note: row.note.clone(),
            modifiers: row.modifiers.clone(),
        })
        .await?;
    }

    KitchenTicketsChanged::notify("created", vec![ticket.id], ticket.table_number.as_deref()).await;

    Ok(ticket)
}
