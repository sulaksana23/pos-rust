use app::models::{
    Product, ProductBatch, Purchase, PurchaseItem, StockAdjustment, StockAdjustmentReason, Supplier, User,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde_json::{Value, json};

async fn product(stock: i64) -> laravel::Result<Product> {
    create!(Product {
        name: "Susu",
        sku: "SUSU",
        price: 10_000,
        cost: 6_000,
        stock,
        is_active: true,
    })
    .await
}

async fn batch(product: &Product, expires_at: &str, qty: i64) -> laravel::Result<ProductBatch> {
    create!(ProductBatch {
        product_id: product.id,
        expires_at: expires_at.parse::<Date>()?,
        qty,
    })
    .await
}

async fn stock(product: &Product) -> laravel::Result<i64> {
    Ok(Product::query()
        .filter(Product::id.eq(product.id))
        .first_or_fail()
        .await?
        .stock)
}

fn freeze(app: &Application) -> laravel::Result<()> {
    app.travel_to("2026-12-26T03:00:00Z".parse::<Timestamp>()?);
    Ok(())
}

#[laravel::test]
async fn sold_stock_comes_off_the_oldest_date_first(app: Application) -> laravel::Result<()> {
    freeze(&app)?;
    let admin = User::factory().admin().create().await?;
    let product = product(15).await?;
    batch(&product, "2026-12-20", 10).await?;
    batch(&product, "2027-01-10", 10).await?;

    app.get("/expiry")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("ProductBatches/Index")
        .satisfies("batches", |rows: Vec<Value>| rows.len() == 2)
        .equals("batches.0.qty", 5)
        .equals("batches.0.days_left", -6)
        .equals("batches.1.qty", 10)
        .equals("batches.1.days_left", 15);
    app.get("/dashboard")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Dashboard")
        .equals("expiry.expired", 1)
        .equals("expiry.soon", 1);
    app.get("/kasir")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Kasir")
        .equals("products.0.has_expired", true);

    update!(Product::query().filter(Product::id.eq(product.id)) { stock: 8 }).await?;
    app.get("/expiry")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("ProductBatches/Index")
        .satisfies("batches", |rows: Vec<Value>| rows.len() == 1)
        .equals("batches.0.qty", 8);

    Ok(())
}

#[laravel::test]
async fn discarding_a_batch_takes_it_out_of_stock(app: Application) -> laravel::Result<()> {
    freeze(&app)?;
    let admin = User::factory().admin().create().await?;
    let product = product(15).await?;
    let old = batch(&product, "2026-12-20", 10).await?;
    batch(&product, "2027-01-10", 10).await?;
    let url = format!("/expiry/{}/discard", old.id);

    app.post(&url)
        .acting_as(&admin)
        .json(json!({ "qty": 6 }))
        .await
        .assert_invalid(&["qty"]);
    assert_eq!(stock(&product).await?, 15);

    app.post(&url)
        .acting_as(&admin)
        .json(json!({ "qty": 5 }))
        .await
        .assert_redirect_to("/expiry");
    assert_eq!(stock(&product).await?, 10);
    assert_eq!(ProductBatch::query().count().await?, 1);

    let adjustment = StockAdjustment::query().first_or_fail().await?;
    assert_eq!(adjustment.reason, StockAdjustmentReason::Expired);
    assert_eq!(adjustment.qty_change, -5);

    Ok(())
}

#[laravel::test]
async fn receiving_goods_records_their_expiry(app: Application) -> laravel::Result<()> {
    freeze(&app)?;
    let admin = User::factory().admin().create().await?;
    let supplier = Supplier::factory().create().await?;
    let product = product(2).await?;
    batch(&product, "2026-12-20", 10).await?;

    app.post("/purchases")
        .acting_as(&admin)
        .json(json!({
            "supplier_id": supplier.id,
            "ordered_at": "2026-12-26",
            "items": [{ "product_id": product.id, "qty": 12, "cost": 6_000 }],
        }))
        .await;
    let purchase = Purchase::query().first_or_fail().await?;
    let item = PurchaseItem::query().first_or_fail().await?;
    app.post(format!("/purchases/{}/receive", purchase.id))
        .acting_as(&admin)
        .json(json!({ "expires": { item.id.to_string(): "2027-03-01" } }))
        .await
        .assert_redirect_to(format!("/purchases/{}", purchase.id));

    let batches = ProductBatch::query().order_by(ProductBatch::expires_at).get().await?;
    assert_eq!(stock(&product).await?, 14);
    assert_eq!(batches.iter().map(|batch| batch.qty).collect::<Vec<_>>(), [2, 12]);
    assert_eq!(batches[1].purchase_id, Some(purchase.id));

    Ok(())
}

#[laravel::test]
async fn existing_stock_can_be_dated_once(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let kasir = User::factory().create().await?;
    let product = product(10).await?;
    let form = |qty: i64| json!({ "product_id": product.id, "qty": qty, "expires_at": "2027-01-31" });

    app.get("/expiry").acting_as(&kasir).await.assert_forbidden();
    app.post("/expiry")
        .acting_as(&admin)
        .json(form(7))
        .await
        .assert_redirect_to("/expiry");
    app.post("/expiry")
        .acting_as(&admin)
        .json(form(4))
        .await
        .assert_invalid(&["qty"]);

    let batch = ProductBatch::query().first_or_fail().await?;
    app.delete(format!("/expiry/{}", batch.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/expiry");
    assert_eq!(stock(&product).await?, 10);
    assert!(!ProductBatch::query().exists().await?);

    Ok(())
}
