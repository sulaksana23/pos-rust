use app::models::{ActivityLog, Branch, BranchStock, Category, Product, Setting, User};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn csv(contents: impl Into<Vec<u8>>) -> Attachment {
    Attachment::from_data(contents.into(), "produk.csv")
}

async fn product(sku: &str) -> laravel::Result<Product> {
    Product::query().filter(Product::sku.eq(sku)).first_or_fail().await
}

#[laravel::test]
async fn a_spreadsheet_adds_new_products_and_updates_known_ones(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(Product {
        sku: "KP-001",
        name: "Kopi",
        barcode: Some("111"),
        price: 15_000,
        cost: 8_000,
        stock: 7,
    })
    .await?;

    app.post("/products/import")
        .acting_as(&admin)
        .attach(
            "file",
            csv(
                "\u{feff}SKU;Nama;Kategori;Barcode;Harga Jual;Harga_Beli;Grosir_Min;Harga_Grosir;Stok\r\n\
                 KP-001;;Minuman;;Rp 18.000;;;;99\r\n\
                 ;;;;;;;;\r\n\
                 GL-001;\"Gula; 1 kg\";Sembako;222;17000;15.500;10;16.000;1.200\r\n",
            ),
        )
        .await
        .assert_redirect_to("/products");

    let coffee = product("KP-001").await?;
    assert_eq!(
        (coffee.name.as_str(), coffee.price, coffee.cost),
        ("Kopi", 18_000, 8_000)
    );
    assert_eq!((coffee.barcode.as_deref(), coffee.stock), (Some("111"), 7));
    assert_eq!(
        ActivityLog::query()
            .filter(ActivityLog::action.eq("product.price_change"))
            .count()
            .await?,
        1
    );

    let sugar = product("GL-001").await?;
    assert_eq!(
        (sugar.name.as_str(), sugar.price, sugar.cost),
        ("Gula; 1 kg", 17_000, 15_500)
    );
    assert_eq!(
        (sugar.wholesale_min_qty, sugar.wholesale_price),
        (Some(10), Some(16_000))
    );
    assert_eq!((sugar.stock, sugar.stock_alert), (1_200, 5));
    assert_eq!(Category::query().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn one_bad_row_leaves_the_catalogue_untouched(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(Product {
        sku: "LAMA",
        name: "Lama",
        barcode: Some("111"),
        price: 1_000,
    })
    .await?;

    for row in [
        "B,,1000,,,",
        "B,Beras,,,,",
        "B,Beras,12.50,,,",
        "B,Beras,-5,,,",
        ",Beras,1000,,,",
        "A,Dobel,1000,,,",
        "B,Beras,1000,111,,",
        "B,Beras,1000,\"8,99E+12\",,",
        "B,Beras,1000,,10,",
        "B,Beras,1000,,10,1000",
    ] {
        app.post("/products/import")
            .acting_as(&admin)
            .attach(
                "file",
                csv(format!(
                    "sku,nama,harga_jual,barcode,grosir_min,harga_grosir\nA,Aman,1000,,,\n{row}\n"
                )),
            )
            .await
            .assert_invalid(&["file"]);
        assert_eq!(Product::query().count().await?, 1, "{row}");
    }

    for contents in ["", "nama,harga_jual\nBeras,1000\n", "sku,nama\n"] {
        app.post("/products/import")
            .acting_as(&admin)
            .attach("file", csv(contents))
            .await
            .assert_invalid(&["file"]);
    }

    Ok(())
}

#[laravel::test]
async fn the_exported_file_can_be_imported_again(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(Product {
        sku: "GL-001",
        name: "Gula \"Bali\"; 1 kg",
        price: 17_000,
        stock: 4,
    })
    .await?;

    let export = app.get("/products/export").acting_as(&admin).await;
    export.assert_ok();
    let contents = export.text();
    assert!(
        contents.contains("GL-001;\"Gula \"\"Bali\"\"; 1 kg\";;;17000;0;;;4;"),
        "{contents}"
    );

    app.post("/products/import")
        .acting_as(&admin)
        .attach("file", csv(contents.to_string()))
        .await
        .assert_redirect_to("/products");
    assert_eq!(product("GL-001").await?.name, "Gula \"Bali\"; 1 kg");
    assert_eq!(ActivityLog::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn imported_stock_belongs_to_the_open_branch(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let kasir = User::factory().create().await?;
    let ubud: Branch = Branch::factory().create().await?;

    app.post("/products/import")
        .with_session(json!({ "branch_id": ubud.id }))
        .acting_as(&admin)
        .attach("file", csv("sku,nama,harga_jual,stok\nA,Kopi,1000,6\n"))
        .await
        .assert_redirect_to("/products");
    assert_eq!(BranchStock::query().first_or_fail().await?.qty, 6);

    app.get("/products/import").acting_as(&kasir).await.assert_forbidden();
    app.get("/products/export").acting_as(&kasir).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn stock_files_saved_by_indonesian_excel_are_read(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(Product {
        sku: "A",
        name: "Kopi",
        price: 1_000,
        stock: 2,
    })
    .await?;

    app.post("/stock-adjustments/import")
        .acting_as(&admin)
        .attach("file", csv(b"sku;nama;stok\r\nA;Caf\xe9;9\r\n".to_vec()))
        .await
        .assert_redirect_to("/stock-adjustments");
    assert_eq!(product("A").await?.stock, 9);

    Ok(())
}

#[laravel::test]
async fn new_shops_see_what_is_left_to_set_up(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    app.get("/dashboard")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("setup", json!({ "store": false, "products": false, "cashier": false }));

    Setting::set("store_name", "Warung Bayu").await?;
    let kasir = User::factory().create().await?;
    let coffee = create!(Product {
        sku: "A",
        name: "Kopi",
        price: 1_000,
        stock: 2,
    })
    .await?;
    app.get("/dashboard")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("setup", json!({ "store": true, "products": true, "cashier": true }));
    app.get("/dashboard")
        .acting_as(&kasir)
        .await
        .assert_inertia()
        .equals("setup", Value::Null);

    app.post("/kasir")
        .acting_as(&kasir)
        .json(json!({ "items": [{ "product_id": coffee.id, "qty": 1 }], "cash": 1_000, "payment_method": "cash" }))
        .await
        .assert_ok();
    app.get("/dashboard")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("setup", Value::Null);

    Ok(())
}
