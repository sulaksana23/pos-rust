use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::{expiry, stock};
use crate::models::{Branch, Product, ProductBatch, StockAdjustment, StockAdjustmentReason, User};
use crate::support::clock::StoreClock;

#[laravel::input]
#[validate(authenticated)]
pub struct ProductBatchForm {
    #[validate(required, exists(Product::id))]
    pub product_id: u64,
    #[validate(required, min_value(1), max_value(1_000_000))]
    pub qty: i64,
    #[validate(required)]
    pub expires_at: Date,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DiscardForm {
    #[validate(required, min_value(1), max_value(1_000_000))]
    pub qty: i64,
}

pub async fn index() -> laravel::Result<Page> {
    let today = StoreClock::load().await?.today();
    let mut batches: Vec<Value> = Vec::new();

    for (batch, qty) in expiry::remaining().await? {
        batches.push(json!({
            "id": batch.id,
            "product_name": batch.product.name,
            "product_sku": batch.product.sku,
            "expires_at": batch.expires_at.to_string(),
            "days_left": (batch.expires_at - today).get_days(),
            "qty": qty,
            "loss": qty * batch.product.cost,
        }));
    }

    let levels = stock::levels().await?;
    let products: Vec<Value> = Product::query()
        .order_by(Product::name)
        .get()
        .await?
        .iter()
        .filter(|product| levels.of(product) > 0)
        .map(|product| json!({ "id": product.id, "label": format!("{} ({})", product.name, product.sku) }))
        .collect();

    Ok(inertia::render(
        "ProductBatches/Index",
        props! {
            batches,
            products,
            warningDays => expiry::WARNING_DAYS,
        },
    ))
}

/// Dates stock that is already on the shelf; the stock itself doesn't change.
pub async fn store(Valid(form): Valid<ProductBatchForm>) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        let product = lock(form.product_id).await?;
        expiry::settle(&product).await?;

        let dated = ProductBatch::query()
            .filter(ProductBatch::product_id.eq(product.id) & ProductBatch::branch_id.eq(Branch::current_id()))
            .sum(ProductBatch::qty)
            .await?
            .unwrap_or(0);
        let undated = stock::here(&product).await? - dated;

        if form.qty > undated {
            invalid!(qty => format!("Hanya {} stok {} yang belum punya tanggal.", undated.max(0), product.name));
        }

        create!(ProductBatch {
            branch_id: Branch::current_id(),
            product_id: product.id,
            expires_at: form.expires_at,
            qty: form.qty,
        })
        .await
    })
    .await?;

    inertia::flash("success", "Tanggal kedaluwarsa tercatat.")?;

    Ok(Redirect::to("/expiry"))
}

/// Takes expired goods off the shelf and out of stock.
pub async fn discard(
    Authenticated(user): Authenticated<User>,
    batch: ProductBatch,
    Valid(form): Valid<DiscardForm>,
) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        let product = lock(batch.product_id).await?;
        expiry::settle(&product).await?;

        let left = ProductBatch::query()
            .filter(ProductBatch::id.eq(batch.id))
            .first()
            .await?
            .map_or(0, |batch| batch.qty);

        if form.qty > left {
            invalid!(qty => format!("Sisa stok tanggal ini hanya {left}."));
        }

        let before = stock::here(&product).await?;

        expiry::set_qty(batch.id, left - form.qty).await?;
        stock::change(product.id, -form.qty).await?;
        create!(StockAdjustment {
            branch_id: Branch::current_id(),
            product_id: product.id,
            user_id: user.id,
            qty_before: before,
            qty_change: -form.qty,
            qty_after: before - form.qty,
            reason: StockAdjustmentReason::Expired,
            note: format!("Kedaluwarsa {}", batch.expires_at.strftime("%d/%m/%Y")),
        })
        .await
    })
    .await?;

    inertia::flash("success", "Barang kedaluwarsa dikeluarkan dari stok.")?;

    Ok(Redirect::to("/expiry"))
}

/// Forgets a wrongly entered date; the stock stays.
pub async fn destroy(batch: ProductBatch) -> laravel::Result<Redirect> {
    batch.delete().await?;

    inertia::flash("success", "Catatan tanggal dihapus. Stok tidak berubah.")?;

    Ok(Redirect::to("/expiry"))
}

async fn lock(product_id: u64) -> laravel::Result<Product> {
    Product::query()
        .filter(Product::id.eq(product_id))
        .lock_for_update()
        .first_or_fail()
        .await
}
