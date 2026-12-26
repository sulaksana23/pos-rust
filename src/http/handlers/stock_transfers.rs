use std::collections::{HashMap, HashSet};

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::{stock, transfers};
use crate::models::{Branch, Product, StockTransfer, User};
use crate::support::clock::StoreClock;

#[laravel::input]
#[validate(authenticated)]
pub struct TransferForm {
    #[validate(required, exists(Branch::id))]
    pub to_branch_id: u64,
    #[validate(max_length(255))]
    pub note: Option<String>,
    #[validate(required, min_items(1), max_items(100))]
    pub items: Vec<TransferItemForm>,
}

#[laravel::input]
pub struct TransferItemForm {
    #[validate(required, exists(Product::id))]
    pub product_id: u64,
    #[validate(required, min_value(1), max_value(1_000_000))]
    pub qty: i64,
}

/// What was counted on arrival, by transfer item.
#[laravel::input]
#[validate(authenticated)]
pub struct ReceiveTransferForm {
    #[validate(required)]
    pub received: HashMap<u64, i64>,
}

/// Goods sent from or to the current branch. Cashiers receive; only admins send.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let clock = StoreClock::load().await?;
    let here = Branch::current_id();
    let levels = stock::levels().await?;

    let transfers = StockTransfer::query()
        .filter(StockTransfer::from_branch_id.eq(here) | StockTransfer::to_branch_id.eq(here))
        .with((
            StockTransfer::from_branch,
            StockTransfer::to_branch,
            StockTransfer::user,
            StockTransfer::items,
        ))
        .order_by(StockTransfer::id.desc())
        .paginate(15)
        .await?
        .with_query_string()
        .map(|transfer| {
            json!({
                "id": transfer.id,
                "status": transfer.status,
                "outgoing": transfer.from_branch_id == here,
                "from": transfer.from_branch.name,
                "to": transfer.to_branch.name,
                "user": transfer.user.name,
                "note": transfer.note,
                "created_at": clock.stamp(transfer.created_at),
                "items": transfer.items.iter().map(|item| json!({
                    "id": item.id,
                    "name": item.product_name,
                    "qty": item.qty,
                    "qty_received": item.qty_received,
                })).collect::<Vec<_>>(),
            })
        });

    let destinations: Vec<Value> = Branch::query()
        .filter(Branch::active() & Branch::id.ne(here))
        .order_by(Branch::id)
        .get()
        .await?
        .iter()
        .map(|branch| json!({ "id": branch.id, "name": branch.name }))
        .collect();
    let products: Vec<Value> = Product::query()
        .order_by(Product::name)
        .get()
        .await?
        .iter()
        .filter(|product| levels.of(product) > 0)
        .map(|product| {
            json!({
                "id": product.id,
                "label": format!("{} ({})", product.name, product.sku),
                "stock": levels.of(product),
            })
        })
        .collect();

    Ok(inertia::render(
        "StockTransfers/Index",
        props! { transfers, destinations, products, canSend => user.is_admin() },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<TransferForm>,
) -> laravel::Result<Redirect> {
    let destination = Branch::query()
        .filter(Branch::id.eq(form.to_branch_id) & Branch::active() & Branch::id.ne(Branch::current_id()))
        .first()
        .await?;
    let Some(destination) = destination else {
        invalid!(to_branch_id => "Pilih cabang lain yang masih aktif.");
    };

    let mut seen: HashSet<u64> = HashSet::new();

    if !form.items.iter().all(|item| seen.insert(item.product_id)) {
        invalid!(items => "Produk yang sama tidak boleh dimasukkan dua kali.");
    }

    let lines: Vec<(u64, i64)> = form.items.iter().map(|item| (item.product_id, item.qty)).collect();
    let note = form.note.as_deref().map(str::trim).filter(|note| !note.is_empty());

    transfers::send(&destination, &lines, note, &user).await?;
    inertia::flash(
        "success",
        format!(
            "Barang dikirim ke {}. Stoknya masuk setelah diterima di sana.",
            destination.name
        ),
    )?;

    Ok(Redirect::to("/stock-transfers"))
}

pub async fn receive(
    Authenticated(user): Authenticated<User>,
    transfer: StockTransfer,
    Valid(form): Valid<ReceiveTransferForm>,
) -> laravel::Result<Redirect> {
    if transfer.to_branch_id != Branch::current_id() {
        laravel::abort!(404);
    }

    transfers::receive(&transfer, &form.received, &user).await?;
    inertia::flash("success", "Kiriman diterima dan masuk ke stok.")?;

    Ok(Redirect::to("/stock-transfers"))
}

pub async fn cancel(Authenticated(user): Authenticated<User>, transfer: StockTransfer) -> laravel::Result<Redirect> {
    if transfer.from_branch_id != Branch::current_id() {
        laravel::abort!(404);
    }

    transfers::cancel(&transfer, &user).await?;
    inertia::flash("success", "Kiriman dibatalkan. Stoknya kembali.")?;

    Ok(Redirect::to("/stock-transfers"))
}
