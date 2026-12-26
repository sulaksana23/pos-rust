use app::models::{ActivityLog, Category, Product, StockAdjustment, StockAdjustmentReason, Transaction, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn product(sku: &str, name: &str, category: Option<&str>) -> laravel::Result<Product> {
    create!(Product {
        sku,
        name,
        category,
        price: 18_000,
        cost: 9_000,
        stock: 10,
        stock_alert: 3,
    })
    .await
}

fn product_names(rows: Vec<Value>) -> Vec<String> {
    rows.iter()
        .map(|row| row["name"].as_str().unwrap_or_default().to_owned())
        .collect()
}

#[laravel::test]
async fn a_cashier_can_browse_the_product_list(app: Application) -> laravel::Result<()> {
    let cashier = User::factory().create().await?;
    product("KP-001", "Kopi Susu", Some("Minuman")).await?;

    app.get("/products")
        .acting_as(&cashier)
        .await
        .assert_inertia()
        .component("Products/Index")
        .satisfies("products.data", |rows: Vec<Value>| product_names(rows) == ["Kopi Susu"])
        .equals("summary.total", 1)
        .equals("summary.low", 0)
        .equals("summary.inactive", 0);

    Ok(())
}

#[laravel::test]
async fn the_product_list_can_be_filtered_by_category_and_search(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    product("KP-001", "Kopi Susu", Some("Minuman")).await?;
    product("MK-001", "Roti Bakar", Some("Makanan")).await?;
    product("SN-001", "Keripik", None).await?;
    create!(Category { name: "Minuman" }).await?;
    create!(Category { name: "Makanan" }).await?;

    app.get("/products?category=Minuman")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Products/Index")
        .satisfies("products.data", |rows: Vec<Value>| product_names(rows) == ["Kopi Susu"])
        .equals("categories", json!(["Makanan", "Minuman"]));

    app.get("/products?category=Makanan&q=Roti")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Products/Index")
        .satisfies("products.data", |rows: Vec<Value>| {
            product_names(rows) == ["Roti Bakar"]
        });

    Ok(())
}

#[laravel::test]
async fn a_cashier_cannot_create_update_or_delete_products(app: Application) -> laravel::Result<()> {
    let cashier = User::factory().create().await?;
    let coffee = product("KP-001", "Kopi Susu", Some("Minuman")).await?;

    app.get("/products/create").acting_as(&cashier).await.assert_forbidden();
    app.post("/products")
        .acting_as(&cashier)
        .form(form("KP-002", "Teh", 5_000, 5))
        .await
        .assert_forbidden();
    app.put(format!("/products/{}", coffee.id))
        .acting_as(&cashier)
        .form(form("KP-001", "Diubah", 5_000, 5))
        .await
        .assert_forbidden();
    app.delete(format!("/products/{}", coffee.id))
        .acting_as(&cashier)
        .await
        .assert_forbidden();

    let coffee = Product::find_or_fail(coffee.id).await?;
    assert_eq!(coffee.name, "Kopi Susu");

    Ok(())
}

fn form<'a>(sku: &'a str, name: &'a str, price: i64, stock: i64) -> Vec<(&'a str, String)> {
    vec![
        ("sku", sku.to_owned()),
        ("name", name.to_owned()),
        ("price", price.to_string()),
        ("stock", stock.to_string()),
    ]
}

#[laravel::test]
async fn an_admin_can_create_update_and_delete_an_unused_product(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(Category { name: "Minuman" }).await?;

    app.post("/products")
        .acting_as(&admin)
        .form([
            ("sku", "KP-002".to_owned()),
            ("name", "Teh Manis".to_owned()),
            ("category", "Minuman".to_owned()),
            ("price", "8000".to_owned()),
            ("cost", "3000".to_owned()),
            ("stock", "12".to_owned()),
            ("stock_alert", "2".to_owned()),
            ("is_active", "1".to_owned()),
        ])
        .await
        .assert_redirect_to("/products");

    let tea = Product::query()
        .filter(Product::sku.eq("KP-002"))
        .first_or_fail()
        .await?;
    assert_eq!(tea.name, "Teh Manis");
    assert_eq!(tea.category.as_deref(), Some("Minuman"));
    assert_eq!(tea.price, 8_000);
    assert!(tea.is_active);

    app.put(format!("/products/{}", tea.id))
        .acting_as(&admin)
        .form([
            ("sku", "KP-002".to_owned()),
            ("name", "Teh Manis Dingin".to_owned()),
            ("price", "9000".to_owned()),
            ("cost", "3000".to_owned()),
            ("stock", "12".to_owned()),
            ("stock_alert", "2".to_owned()),
        ])
        .await
        .assert_redirect_to("/products");

    let tea = Product::find_or_fail(tea.id).await?;
    assert_eq!(tea.name, "Teh Manis Dingin");
    assert_eq!(tea.price, 9_000);
    assert!(!tea.is_active);

    app.delete(format!("/products/{}", tea.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/products");

    assert!(Product::query().filter(Product::id.eq(tea.id)).first().await?.is_none());

    Ok(())
}

#[laravel::test]
async fn a_product_sku_must_be_unique(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    product("KP-001", "Kopi Susu", None).await?;

    app.post("/products")
        .acting_as(&admin)
        .from("/products/create")
        .form(form("KP-001", "Duplikat", 5_000, 5))
        .await
        .assert_redirect_back_with_errors(&["sku"]);

    assert_eq!(Product::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_product_with_transactions_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let coffee = product("KP-001", "Kopi Susu", None).await?;

    let transaction = create!(Transaction {
        receipt_no: "TRX-TEST-0001",
        user: &admin,
        total: 18_000,
        cash: 20_000,
        change: 2_000,
    })
    .await?;

    create!(transaction.items() {
        product_id: coffee.id,
        product_name: &coffee.name,
        price: coffee.price,
        qty: 1,
        subtotal: 18_000,
    })
    .await?;

    let response = app.delete(format!("/products/{}", coffee.id)).acting_as(&admin).await;

    response.assert_redirect_to("/products");

    app.get("/products")
        .acting_as(&admin)
        .with_cookies_from(&response)
        .await
        .assert_inertia()
        .has_flash("error");

    assert!(
        Product::query()
            .filter(Product::id.eq(coffee.id))
            .first()
            .await?
            .is_some()
    );

    Ok(())
}

#[laravel::test]
async fn the_product_form_offers_active_categories(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(Category { name: "Minuman" }).await?;
    create!(Category {
        name: "Arsip",
        is_active: false
    })
    .await?;

    app.get("/products/create")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Products/Create")
        .equals("categoryOptions", json!(["Minuman"]));

    Ok(())
}

#[laravel::test]
async fn a_product_category_must_be_an_active_master_category(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(Category { name: "Minuman" }).await?;
    create!(Category {
        name: "Lama",
        is_active: false
    })
    .await?;

    for category in ["Minumn", "Lama"] {
        app.post("/products")
            .acting_as(&admin)
            .from("/products/create")
            .form([
                ("sku", "NEW-001".to_owned()),
                ("name", "Produk Baru".to_owned()),
                ("category", category.to_owned()),
                ("price", "12000".to_owned()),
                ("stock", "5".to_owned()),
            ])
            .await
            .assert_redirect_back_with_errors(&["category"]);
    }

    app.post("/products")
        .acting_as(&admin)
        .form([
            ("sku", "NEW-001".to_owned()),
            ("name", "Produk Baru".to_owned()),
            ("category", "Minuman".to_owned()),
            ("price", "12000".to_owned()),
            ("stock", "5".to_owned()),
        ])
        .await
        .assert_redirect_to("/products");

    let created = Product::query()
        .filter(Product::sku.eq("NEW-001"))
        .first_or_fail()
        .await?;
    assert_eq!(created.category.as_deref(), Some("Minuman"));

    Ok(())
}

#[laravel::test]
async fn a_product_can_keep_its_inactive_category_on_update(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(Category {
        name: "Lama",
        is_active: false
    })
    .await?;
    let coffee = product("OLD-001", "Kopi Lama", Some("Lama")).await?;

    app.put(format!("/products/{}", coffee.id))
        .acting_as(&admin)
        .form([
            ("sku", "OLD-001".to_owned()),
            ("name", "Kopi Baru".to_owned()),
            ("category", "Lama".to_owned()),
            ("price", "18000".to_owned()),
            ("stock", "10".to_owned()),
        ])
        .await
        .assert_redirect_to("/products");

    assert_eq!(Product::find_or_fail(coffee.id).await?.name, "Kopi Baru");

    Ok(())
}

#[laravel::test]
async fn editing_a_product_logs_price_and_stock_changes_and_blocks_deleting(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let coffee = product("KP-001", "Kopi Susu", None).await?;

    app.put(format!("/products/{}", coffee.id))
        .acting_as(&admin)
        .form([
            ("sku", "KP-001".to_owned()),
            ("name", "Kopi Susu".to_owned()),
            ("price", "20000".to_owned()),
            ("cost", "9500".to_owned()),
            ("stock", "14".to_owned()),
        ])
        .await
        .assert_redirect_to("/products");

    let adjustment = StockAdjustment::query().first_or_fail().await?;
    assert_eq!(adjustment.product_id, coffee.id);
    assert_eq!(adjustment.qty_before, 10);
    assert_eq!(adjustment.qty_change, 4);
    assert_eq!(adjustment.qty_after, 14);
    assert_eq!(adjustment.reason, StockAdjustmentReason::Other);
    assert_eq!(adjustment.note.as_deref(), Some("Diubah lewat form edit produk"));

    let price_log = ActivityLog::query()
        .filter(ActivityLog::action.eq("product.price_change"))
        .first_or_fail()
        .await?;
    assert_eq!(price_log.user_id, Some(admin.id));
    assert_eq!(price_log.subject_id, Some(coffee.id));

    app.delete(format!("/products/{}", coffee.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/products");

    assert!(Product::query().filter(Product::id.eq(coffee.id)).exists().await?);
    assert!(
        !ActivityLog::query()
            .filter(ActivityLog::action.eq("product.delete"))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn deleting_an_unused_product_records_the_action(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let coffee = product("KP-002", "Americano", None).await?;

    app.delete(format!("/products/{}", coffee.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/products");

    assert!(!Product::query().filter(Product::id.eq(coffee.id)).exists().await?);

    let log = ActivityLog::query()
        .filter(ActivityLog::action.eq("product.delete"))
        .first_or_fail()
        .await?;
    assert_eq!(log.description, "Hapus produk Americano (KP-002)");

    Ok(())
}

#[laravel::test]
async fn a_product_stores_and_clears_its_image_path(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/products")
        .acting_as(&admin)
        .form([
            ("sku", "IMG-001".to_owned()),
            ("name", "Es Kopi".to_owned()),
            ("price", "18000".to_owned()),
            ("stock", "5".to_owned()),
            ("image", "/images/products/kopi-susu.svg".to_owned()),
        ])
        .await
        .assert_redirect_to("/products");

    let created = Product::query()
        .filter(Product::sku.eq("IMG-001"))
        .first_or_fail()
        .await?;
    assert_eq!(created.image.as_deref(), Some("/images/products/kopi-susu.svg"));

    app.put(format!("/products/{}", created.id))
        .acting_as(&admin)
        .form([
            ("sku", "IMG-001".to_owned()),
            ("name", "Es Kopi".to_owned()),
            ("price", "18000".to_owned()),
            ("stock", "5".to_owned()),
        ])
        .await
        .assert_redirect_to("/products");

    assert_eq!(Product::find_or_fail(created.id).await?.image, None);

    Ok(())
}

#[laravel::test]
async fn barcodes_are_unique_and_wholesale_terms_come_in_pairs(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let form = |sku: &str, extra: Value| {
        let mut form = json!({ "sku": sku, "name": "Sabun", "price": 5_000, "stock": 10, "is_active": true });
        form.as_object_mut()
            .expect("object")
            .extend(extra.as_object().expect("object").clone());

        form
    };

    app.post("/products")
        .acting_as(&admin)
        .json(form(
            "SBN-1",
            json!({ "barcode": "8991234567890", "wholesale_min_qty": 12, "wholesale_price": 4_500 }),
        ))
        .await
        .assert_redirect_to("/products");

    for (extra, field) in [
        (json!({ "barcode": "8991234567890" }), "barcode"),
        (json!({ "barcode": "ada spasi" }), "barcode"),
        (json!({ "wholesale_min_qty": 12 }), "wholesale_price"),
        (json!({ "wholesale_price": 4_500 }), "wholesale_min_qty"),
        (
            json!({ "wholesale_min_qty": 12, "wholesale_price": 5_000 }),
            "wholesale_price",
        ),
    ] {
        app.post("/products")
            .acting_as(&admin)
            .json(form("SBN-2", extra))
            .await
            .assert_invalid(&[field]);
    }

    app.post("/products")
        .acting_as(&admin)
        .json(form("SBN-2", json!({ "barcode": null })))
        .await
        .assert_redirect_to("/products");

    app.get("/products?q=899123")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("products.data", |rows: Vec<Value>| rows.len() == 1);

    app.get("/products/labels")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Products/Labels")
        .satisfies("products", |rows: Vec<Value>| {
            rows.iter()
                .map(|row| row["code"].as_str().unwrap_or_default())
                .eq(["8991234567890", "SBN-2"])
        });

    Ok(())
}
