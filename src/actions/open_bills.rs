use std::collections::HashMap;

use laravel::db;
use laravel::model::{create, update};
use laravel::validation::invalid;

use crate::actions::{kitchen, modifiers, stock};
use crate::events::KitchenTicketsChanged;
use crate::models::{
    Branch, KitchenStatus, KitchenTicket, ModifierSnapshot, OpenBill, OpenBillItem, OpenBillSource, OrderType, Product,
    User,
};

#[derive(Clone, Debug)]
pub struct OpenBillLine {
    pub product_id: u64,
    pub qty: i64,
    pub discount: i64,
    pub note: Option<String>,
    pub modifier_ids: Vec<u64>,
}

#[derive(Clone, Debug)]
pub struct OpenBillDraft {
    pub open_bill_id: Option<u64>,
    pub order_type: OrderType,
    pub table_number: Option<String>,
    pub customer_name: Option<String>,
    pub note: Option<String>,
    pub items: Vec<OpenBillLine>,
}

/// Is `table_number` a valid table number given the configured tables (if any)?
pub async fn ensure_table_number(
    table_number: Option<&str>,
    required: bool,
    required_message: &str,
) -> laravel::Result<Option<String>> {
    let trimmed = table_number.map(str::trim).filter(|number| !number.is_empty());
    let configured = crate::models::DiningTable::query()
        .filter(crate::models::DiningTable::branch_id.eq(Branch::current_id()))
        .exists()
        .await?;

    if !configured {
        if required && trimmed.is_none() {
            invalid!(table_number => required_message);
        }

        return Ok(trimmed.map(str::to_owned));
    }

    let Some(number) = trimmed else {
        if required {
            invalid!(table_number => required_message);
        }

        return Ok(None);
    };

    let exists = crate::models::DiningTable::query()
        .filter(
            crate::models::DiningTable::branch_id.eq(Branch::current_id())
                & crate::models::DiningTable::number.eq(number)
                & crate::models::DiningTable::active(),
        )
        .exists()
        .await?;

    if !exists {
        invalid!(table_number => "Meja yang dipilih tidak ditemukan atau sudah tidak aktif.");
    }

    Ok(Some(number.to_owned()))
}

pub fn required_table_message(order_type: OrderType) -> &'static str {
    if order_type == OrderType::DineIn {
        "Nomor meja wajib diisi untuk pesanan dine-in."
    } else {
        "Nomor meja tidak valid."
    }
}

/// Persists the open bill draft, replacing its item list, and refreshes its kitchen ticket.
pub async fn save(draft: &OpenBillDraft, user: &User) -> laravel::Result<OpenBill> {
    let product_ids: Vec<u64> = draft.items.iter().map(|line| line.product_id).collect();
    let levels = stock::levels().await?;
    let products: HashMap<u64, Product> = Product::query()
        .filter(Product::id.is_in(&product_ids))
        .get()
        .await?
        .into_iter()
        .map(|product| (product.id, levels.apply(product)))
        .collect();

    let mut prepared: Vec<PreparedLine> = Vec::with_capacity(draft.items.len());

    for line in &draft.items {
        let ordered_qty: i64 = draft
            .items
            .iter()
            .filter(|other| other.product_id == line.product_id)
            .map(|other| other.qty)
            .sum();

        let Some(product) = products.get(&line.product_id) else {
            invalid!(items => "Produk tidak ditemukan.");
        };

        let resolved = modifiers::resolve(product, &line.modifier_ids, true).await?;
        let unit_price = product.price_for(ordered_qty) + resolved.extra;
        let note = line
            .note
            .clone()
            .map(|note| note.trim().to_owned())
            .filter(|note| !note.is_empty());

        if line.discount > unit_price * line.qty {
            invalid!(items => format!("Diskon item {} melebihi subtotal baris.", product.name));
        }

        prepared.push(PreparedLine {
            product_id: product.id,
            product_name: product.name.clone(),
            product_category: product.category.clone(),
            price: unit_price,
            qty: line.qty,
            discount: line.discount,
            note,
            modifiers: resolved.snapshot,
        });
    }

    let table_number = ensure_table_number(
        draft.table_number.as_deref(),
        draft.order_type == OrderType::DineIn,
        required_table_message(draft.order_type),
    )
    .await?;

    let customer_name = draft
        .customer_name
        .clone()
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty());
    let note = draft
        .note
        .clone()
        .map(|note| note.trim().to_owned())
        .filter(|note| !note.is_empty());
    let open_bill_id = draft.open_bill_id;

    let bill = db::transaction(async |_| {
        let bill = match open_bill_id {
            Some(id) => {
                let existing = OpenBill::query()
                    .filter(OpenBill::id.eq(id) & OpenBill::branch_id.eq(Branch::current_id()))
                    .lock_for_update()
                    .first()
                    .await?;

                let Some(mut existing) = existing else {
                    invalid!(open_bill_id => "Pesanan terbuka tidak ditemukan atau sudah dibayar.");
                };

                update!(OpenBill::query().filter(OpenBill::id.eq(existing.id)) {
                    order_type: draft.order_type,
                    table_number: table_number.clone(),
                    customer_name: customer_name.clone(),
                    note: note.clone(),
                })
                .await?;

                existing.order_type = draft.order_type;
                existing.table_number = table_number.clone();
                existing.customer_name = customer_name.clone();
                existing.note = note.clone();

                OpenBillItem::query()
                    .filter(OpenBillItem::open_bill_id.eq(existing.id))
                    .delete()
                    .await?;

                existing
            }
            None => {
                create!(OpenBill {
                    branch_id: Branch::current_id(),
                    code: OpenBill::next_code().await?,
                    order_type: draft.order_type,
                    table_number: table_number.clone(),
                    customer_name: customer_name.clone(),
                    note: note.clone(),
                    source: OpenBillSource::Kasir,
                    user_id: Some(user.id),
                })
                .await?
            }
        };

        for line in &prepared {
            create!(OpenBillItem {
                open_bill_id: bill.id,
                product_id: line.product_id,
                product_name: &line.product_name,
                product_category: line.product_category.clone(),
                price: line.price,
                qty: line.qty,
                discount: line.discount,
                note: line.note.clone(),
                modifiers: line.modifiers.clone(),
            })
            .await?;
        }

        Ok(bill)
    })
    .await?;

    kitchen::sync_for_open_bill(&bill).await?;

    load(bill.id).await
}

/// Moves an open bill (and its kitchen ticket) to another table.
pub async fn move_to(bill: &OpenBill, table_number: &str) -> laravel::Result<OpenBill> {
    let target = table_number.trim();
    let occupied = OpenBill::query()
        .filter(
            OpenBill::branch_id.eq(Branch::current_id())
                & OpenBill::table_number.eq(target)
                & OpenBill::order_type.eq(OrderType::DineIn)
                & OpenBill::id.ne(bill.id),
        )
        .exists()
        .await?;

    if occupied {
        invalid!(table_number => format!("Meja {target} masih terpakai pesanan terbuka lain."));
    }

    db::transaction(async |_| {
        update!(OpenBill::query().filter(OpenBill::id.eq(bill.id)) {
            table_number: target,
            order_type: OrderType::DineIn,
        })
        .await?;

        update!(KitchenTicket::query().filter(KitchenTicket::open_bill_id.eq(bill.id) & KitchenTicket::active()) {
            table_number: target,
            order_type: OrderType::DineIn,
        })
        .await?;

        KitchenTicketsChanged::notify("updated", vec![], Some(target)).await;

        Ok(())
    })
    .await?;

    load(bill.id).await
}

/// Merges `source_bill_id` into `bill`, deleting the source ticket and bill.
pub async fn merge(bill: &OpenBill, source_bill_id: u64) -> laravel::Result<OpenBill> {
    if source_bill_id == bill.id {
        invalid!(source_bill_id => "Pesanan tidak bisa digabung dengan dirinya sendiri.");
    }

    db::transaction(async |_| {
        let mut ids = [bill.id, source_bill_id];
        ids.sort_unstable();

        let locked: Vec<OpenBill> = OpenBill::query()
            .filter(OpenBill::id.is_in(ids) & OpenBill::branch_id.eq(Branch::current_id()))
            .order_by(OpenBill::id)
            .lock_for_update()
            .get()
            .await?;

        if locked.len() != 2 {
            invalid!(source_bill_id => "Pesanan yang digabung sudah dibayar atau dihapus.");
        }

        let source = locked
            .iter()
            .find(|candidate| candidate.id == source_bill_id)
            .cloned()
            .expect("source bill loaded");

        let source_items: Vec<OpenBillItem> = OpenBillItem::query()
            .filter(OpenBillItem::open_bill_id.eq(source.id))
            .order_by(OpenBillItem::id)
            .get()
            .await?;

        let mut target_items: Vec<OpenBillItem> = OpenBillItem::query()
            .filter(OpenBillItem::open_bill_id.eq(bill.id))
            .order_by(OpenBillItem::id)
            .get()
            .await?;

        for item in source_items {
            let twin_id = target_items
                .iter()
                .find(|target| {
                    target.product_id == item.product_id
                        && target.price == item.price
                        && target.note == item.note
                        && target.modifier_ids() == item.modifier_ids()
                })
                .map(|target| target.id);

            match twin_id {
                Some(twin_id) => {
                    let target = target_items
                        .iter()
                        .find(|target| target.id == twin_id)
                        .expect("twin exists");

                    update!(OpenBillItem::query().filter(OpenBillItem::id.eq(twin_id)) {
                        qty: target.qty + item.qty,
                        discount: target.discount + item.discount,
                    })
                    .await?;

                    OpenBillItem::query()
                        .filter(OpenBillItem::id.eq(item.id))
                        .delete()
                        .await?;

                    if let Some(target) = target_items.iter_mut().find(|target| target.id == twin_id) {
                        target.qty += item.qty;
                        target.discount += item.discount;
                    }
                }
                None => {
                    update!(OpenBillItem::query().filter(OpenBillItem::id.eq(item.id)) {
                        open_bill_id: bill.id,
                    })
                    .await?;

                    let mut moved = item;
                    moved.open_bill_id = bill.id;
                    target_items.push(moved);
                }
            }
        }

        KitchenTicket::query()
            .filter(KitchenTicket::open_bill_id.eq(source.id))
            .delete()
            .await?;

        OpenBill::query().filter(OpenBill::id.eq(source.id)).delete().await?;

        KitchenTicketsChanged::notify("deleted", vec![], source.table_number.as_deref()).await;

        Ok(())
    })
    .await?;

    let merged = load(bill.id).await?;
    kitchen::sync_for_open_bill(&merged).await?;

    load(bill.id).await
}

/// Splits moved quantities into a new open bill, leaving the remainder on the original.
pub async fn split(bill: &OpenBill, moves: &[(u64, i64)]) -> laravel::Result<(OpenBill, OpenBill)> {
    let split_id = db::transaction(async |_| {
        let locked = OpenBill::query()
            .filter(OpenBill::id.eq(bill.id))
            .lock_for_update()
            .first()
            .await?;

        let Some(bill) = locked else {
            invalid!(items => "Pesanan terbuka tidak ditemukan atau sudah dibayar.");
        };

        let items: Vec<OpenBillItem> = OpenBillItem::query()
            .filter(OpenBillItem::open_bill_id.eq(bill.id))
            .order_by(OpenBillItem::id)
            .get()
            .await?;

        let mut requested: HashMap<u64, i64> = HashMap::new();

        for (item_id, qty) in moves {
            *requested.entry(*item_id).or_default() += qty;
        }

        for (item_id, qty) in &requested {
            let item = items.iter().find(|item| item.id == *item_id);

            let Some(item) = item else {
                invalid!(items => "Item yang dipisah tidak ditemukan pada pesanan ini.");
            };

            if *qty > item.qty {
                invalid!(items => format!("Jumlah item {} melebihi yang tersisa di pesanan.", item.product_name));
            }
        }

        let moved_qty: i64 = requested.values().sum();
        let total_qty: i64 = items.iter().map(|item| item.qty).sum();

        if total_qty - moved_qty < 1 {
            invalid!(items => "Sisakan minimal satu item di pesanan asal.");
        }

        let split = create!(OpenBill {
            branch_id: Branch::current_id(),
            code: OpenBill::next_code().await?,
            order_type: bill.order_type,
            table_number: bill.table_number.clone(),
            customer_name: bill.customer_name.clone(),
            note: bill.note.clone(),
            source: OpenBillSource::Kasir,
            skip_kitchen_ticket: true,
            user_id: bill.user_id,
        })
        .await?;

        for (item_id, qty) in &requested {
            let item = items.iter().find(|item| item.id == *item_id).expect("validated item");

            if *qty == item.qty {
                update!(OpenBillItem::query().filter(OpenBillItem::id.eq(item.id)) {
                    open_bill_id: split.id,
                })
                .await?;
            } else {
                let discount_moved = item.discount * qty / item.qty;

                create!(OpenBillItem {
                    open_bill_id: split.id,
                    product_id: item.product_id,
                    product_name: &item.product_name,
                    product_category: item.product_category.clone(),
                    price: item.price,
                    qty: *qty,
                    discount: discount_moved,
                    note: item.note.clone(),
                    modifiers: item.modifiers.clone(),
                })
                .await?;

                update!(OpenBillItem::query().filter(OpenBillItem::id.eq(item.id)) {
                    qty: item.qty - qty,
                    discount: item.discount - discount_moved,
                })
                .await?;
            }
        }

        Ok(split.id)
    })
    .await?;

    let (original, split) = (load(bill.id).await?, load(split_id).await?);

    kitchen::sync_for_open_bill(&split).await?;

    Ok((original, split))
}

/// Deletes the bill and any open kitchen ticket attached to it.
pub async fn delete(bill: &OpenBill) -> laravel::Result<()> {
    db::transaction(async |_| {
        KitchenTicket::query()
            .filter(KitchenTicket::open_bill_id.eq(bill.id))
            .delete()
            .await?;

        OpenBill::query().filter(OpenBill::id.eq(bill.id)).delete().await?;

        KitchenTicketsChanged::notify("deleted", vec![], bill.table_number.as_deref()).await;

        Ok(())
    })
    .await
}

/// Reloads the bill with its items ordered as entered.
pub async fn load(id: u64) -> laravel::Result<OpenBill> {
    let bill = OpenBill::query()
        .filter(OpenBill::id.eq(id))
        .with(OpenBill::items)
        .first_or_fail()
        .await?;

    Ok(bill)
}

struct PreparedLine {
    product_id: u64,
    product_name: String,
    product_category: Option<String>,
    price: i64,
    qty: i64,
    discount: i64,
    note: Option<String>,
    modifiers: Option<Vec<ModifierSnapshot>>,
}

/// Active kitchen tickets keyed by open bill id (used for the kasir screen).
pub async fn active_ticket_statuses() -> laravel::Result<HashMap<u64, KitchenStatus>> {
    Ok(KitchenTicket::query()
        .filter(KitchenTicket::active() & KitchenTicket::open_bill_id.is_not_null())
        .get()
        .await?
        .into_iter()
        .filter_map(|ticket| ticket.open_bill_id.map(|id| (id, ticket.status)))
        .collect())
}
