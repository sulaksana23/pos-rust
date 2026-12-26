use app::models::{
    Branch, BranchPrice, BranchStock, CashClosing, DiningTable, OpenBill, OpenBillItem, Product, ProductBatch,
    Purchase, Setting, StockAdjustment, StockTransfer, Supplier, Transaction, User,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde_json::{Value, json};

struct Shop {
    admin: User,
    ani: User,
    budi: User,
    ubud: Branch,
    rice: Product,
}

/// Ani works at the first branch and Budi in Ubud. Rice: 30 in total, 10 of them in Ubud.
async fn shop() -> laravel::Result<Shop> {
    let ubud: Branch = Branch::factory().create().await?;
    let admin = User::factory().admin().create().await?;
    let ani = User::factory().create().await?;
    let budi = User::factory().create().await?;
    update!(User::query().filter(User::id.eq(budi.id)) { branch_id: ubud.id }).await?;
    let budi = User::query().filter(User::id.eq(budi.id)).first_or_fail().await?;
    let rice = create!(Product {
        name: "Beras",
        sku: "BERAS",
        price: 10_000,
        cost: 6_000,
        stock: 30,
        stock_alert: 3,
        is_active: true,
    })
    .await?;
    create!(BranchStock {
        branch_id: ubud.id,
        product_id: rice.id,
        qty: 10,
    })
    .await?;

    Ok(Shop {
        admin,
        ani,
        budi,
        ubud,
        rice,
    })
}

/// Total, first branch, and Ubud.
async fn stock(shop: &Shop) -> laravel::Result<(i64, i64, i64)> {
    let total = Product::query()
        .filter(Product::id.eq(shop.rice.id))
        .first_or_fail()
        .await?
        .stock;
    let ubud = BranchStock::query().first_or_fail().await?.qty;

    Ok((total, total - ubud, ubud))
}

fn cart(shop: &Shop, qty: i64) -> Value {
    json!({ "items": [{ "product_id": shop.rice.id, "qty": qty }], "cash": 1_000_000, "payment_method": "cash" })
}

async fn latest_sale() -> laravel::Result<Transaction> {
    Transaction::query()
        .order_by(Transaction::id.desc())
        .with(Transaction::items)
        .first_or_fail()
        .await
}

#[laravel::test]
async fn sales_only_use_the_cashiers_own_branch(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;

    app.post("/kasir")
        .acting_as(&shop.budi)
        .json(cart(&shop, 11))
        .await
        .assert_invalid(&["items"]);
    app.post("/kasir")
        .acting_as(&shop.budi)
        .json(cart(&shop, 4))
        .await
        .assert_ok();
    assert_eq!(stock(&shop).await?, (26, 20, 6));
    let ubud_sale = latest_sale().await?;
    assert_eq!(ubud_sale.branch_id, shop.ubud.id);

    app.post("/kasir")
        .acting_as(&shop.ani)
        .json(cart(&shop, 5))
        .await
        .assert_ok();
    assert_eq!(stock(&shop).await?, (21, 15, 6));

    app.get("/kasir")
        .acting_as(&shop.budi)
        .await
        .assert_inertia()
        .equals("products.0.stock", 6);
    app.get(format!("/transactions/{}", ubud_sale.id))
        .acting_as(&shop.admin)
        .await
        .assert_not_found();
    app.get("/transactions")
        .acting_as(&shop.admin)
        .await
        .assert_inertia()
        .equals("summary.count", 1);

    Ok(())
}

#[laravel::test]
async fn admins_switch_branches_and_act_on_that_branchs_stock(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    app.post("/kasir")
        .acting_as(&shop.budi)
        .json(cart(&shop, 4))
        .await
        .assert_ok();
    let sale = latest_sale().await?;

    app.post(format!("/branches/{}/switch", shop.ubud.id))
        .acting_as(&shop.ani)
        .await
        .assert_forbidden();
    app.post(format!("/branches/{}/switch", shop.ubud.id))
        .acting_as(&shop.admin)
        .await
        .assert_redirect_to("/dashboard");

    let ubud = json!({ "branch_id": shop.ubud.id });
    app.post(format!("/transactions/{}/returns", sale.id))
        .with_session(ubud.clone())
        .acting_as(&shop.admin)
        .json(json!({ "reason": "Rusak", "items": { sale.items[0].id.to_string(): 1 } }))
        .await
        .assert_redirect_to(format!("/transactions/{}", sale.id));
    assert_eq!(stock(&shop).await?, (27, 20, 7));

    app.post("/stock-adjustments")
        .with_session(ubud.clone())
        .acting_as(&shop.admin)
        .json(json!({ "product_id": shop.rice.id, "mode": "set", "qty": 12, "reason": "stock_opname" }))
        .await
        .assert_redirect_to("/stock-adjustments");
    assert_eq!(stock(&shop).await?, (32, 20, 12));
    let adjustment = StockAdjustment::query().first_or_fail().await?;
    assert_eq!((adjustment.branch_id, adjustment.qty_before), (shop.ubud.id, 7));

    app.put(format!("/products/{}", shop.rice.id))
        .with_session(ubud.clone())
        .acting_as(&shop.admin)
        .json(json!({ "sku": "BERAS", "name": "Beras", "price": 10_000, "cost": 6_000, "stock": 9, "is_active": true }))
        .await;
    assert_eq!(stock(&shop).await?, (29, 20, 9));

    app.get("/transactions")
        .with_session(ubud.clone())
        .acting_as(&shop.ani)
        .await
        .assert_inertia()
        .equals("branch.id", Branch::MAIN);

    Ok(())
}

#[laravel::test]
async fn receiving_goods_averages_the_cost_over_every_branch(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let supplier = Supplier::factory().create().await?;
    let ubud = json!({ "branch_id": shop.ubud.id });

    app.post("/purchases")
        .with_session(ubud.clone())
        .acting_as(&shop.admin)
        .json(json!({
            "supplier_id": supplier.id,
            "ordered_at": laravel::time::today().to_string(),
            "receive_now": true,
            "items": [{ "product_id": shop.rice.id, "qty": 10, "cost": 10_000 }],
        }))
        .await;

    assert_eq!(stock(&shop).await?, (40, 20, 20));
    assert_eq!(
        Product::query()
            .filter(Product::id.eq(shop.rice.id))
            .first_or_fail()
            .await?
            .cost,
        7_000
    );
    assert_eq!(Purchase::query().first_or_fail().await?.branch_id, shop.ubud.id);

    Ok(())
}

#[laravel::test]
async fn transfers_move_stock_and_expiry_dates(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    for (date, qty) in [("2027-01-10", 4), ("2027-03-10", 6)] {
        create!(ProductBatch {
            product_id: shop.rice.id,
            expires_at: date.parse::<Date>()?,
            qty,
        })
        .await?;
    }
    let send =
        |qty: i64| json!({ "to_branch_id": shop.ubud.id, "items": [{ "product_id": shop.rice.id, "qty": qty }] });

    app.post("/stock-transfers")
        .acting_as(&shop.ani)
        .json(send(1))
        .await
        .assert_forbidden();
    app.post("/stock-transfers")
        .acting_as(&shop.admin)
        .json(send(21))
        .await
        .assert_invalid(&["items"]);
    app.post("/stock-transfers")
        .acting_as(&shop.admin)
        .json(json!({ "to_branch_id": Branch::MAIN, "items": [{ "product_id": shop.rice.id, "qty": 1 }] }))
        .await
        .assert_invalid(&["to_branch_id"]);
    assert_eq!(stock(&shop).await?, (30, 20, 10));

    app.post("/stock-transfers")
        .acting_as(&shop.admin)
        .json(send(15))
        .await
        .assert_redirect_to("/stock-transfers");
    let transfer = StockTransfer::query()
        .with(StockTransfer::items)
        .first_or_fail()
        .await?;
    let received = |qty: i64| json!({ "received": { transfer.items[0].id.to_string(): qty } });
    let receive = format!("/stock-transfers/{}/receive", transfer.id);
    assert_eq!(stock(&shop).await?, (15, 5, 10));
    app.get("/dashboard")
        .acting_as(&shop.budi)
        .await
        .assert_inertia()
        .equals("incoming", 1);

    app.post(&receive)
        .acting_as(&shop.ani)
        .json(received(15))
        .await
        .assert_not_found();
    app.post(&receive)
        .acting_as(&shop.budi)
        .json(received(16))
        .await
        .assert_invalid(&["received"]);
    app.post(&receive)
        .acting_as(&shop.budi)
        .json(received(13))
        .await
        .assert_redirect_to("/stock-transfers");
    assert_eq!(stock(&shop).await?, (28, 5, 23));
    app.post(&receive)
        .acting_as(&shop.budi)
        .json(received(13))
        .await
        .assert_invalid(&["transfer"]);
    assert_eq!(stock(&shop).await?, (28, 5, 23));

    let batches = ProductBatch::query()
        .order_by(ProductBatch::branch_id)
        .order_by(ProductBatch::expires_at)
        .get()
        .await?;
    let batches: Vec<_> = batches
        .iter()
        .map(|batch| (batch.branch_id, batch.expires_at.to_string(), batch.qty))
        .collect();
    assert_eq!(
        batches,
        [
            (Branch::MAIN, "2027-03-10".to_owned(), 5),
            (shop.ubud.id, "2027-01-10".to_owned(), 4),
            (shop.ubud.id, "2027-03-10".to_owned(), 1),
        ]
    );
    assert_eq!(
        StockAdjustment::query().sum(StockAdjustment::qty_change).await?,
        Some(-2)
    );

    Ok(())
}

#[laravel::test]
async fn each_branch_follows_its_own_clock(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    Setting::set("timezone", "Asia/Makassar").await?;
    update!(Branch::query().filter(Branch::id.eq(shop.ubud.id)) { timezone: Some("Asia/Jakarta") }).await?;
    app.travel_to("2026-12-26T16:30:00Z".parse::<Timestamp>()?);

    app.get("/kasir")
        .acting_as(&shop.ani)
        .await
        .assert_inertia()
        .equals("today", "2026-12-27");
    app.get("/kasir")
        .acting_as(&shop.budi)
        .await
        .assert_inertia()
        .equals("today", "2026-12-26");

    app.post("/kasir")
        .acting_as(&shop.budi)
        .json(cart(&shop, 1))
        .await
        .assert_ok();
    assert!(latest_sale().await?.receipt_no.starts_with("TRX-20261226-"));

    Ok(())
}

#[laravel::test]
async fn cash_closings_and_reports_stay_apart(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    app.post("/kasir")
        .acting_as(&shop.ani)
        .json(cart(&shop, 2))
        .await
        .assert_ok();
    app.post("/kasir")
        .acting_as(&shop.budi)
        .json(cart(&shop, 3))
        .await
        .assert_ok();
    let today = laravel::time::today().to_string();
    let form = json!({ "date": today, "opening_cash": 0, "counted_cash": 0 });

    app.post("/cash-closings")
        .acting_as(&shop.admin)
        .json(form.clone())
        .await
        .assert_redirect();
    app.post("/cash-closings")
        .with_session(json!({ "branch_id": shop.ubud.id }))
        .acting_as(&shop.admin)
        .json(form)
        .await
        .assert_redirect();

    let sales: Vec<i64> = CashClosing::query()
        .order_by(CashClosing::branch_id)
        .pluck(CashClosing::cash_sales)
        .await?;
    assert_eq!(sales, [20_000, 30_000]);

    app.get(format!("/reports?from={today}&to={today}"))
        .acting_as(&shop.admin)
        .await
        .assert_inertia()
        .equals("summary.revenue", 20_000)
        .satisfies("byBranch", |rows: Vec<Value>| {
            rows.iter()
                .map(|row| row["revenue"].as_i64().unwrap_or(0))
                .eq([20_000, 30_000])
        });

    Ok(())
}

#[laravel::test]
async fn tables_with_the_same_number_stay_apart(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let near = DiningTable::factory().numbered("1").create().await?;
    app.post("/tables")
        .with_session(json!({ "branch_id": shop.ubud.id }))
        .acting_as(&shop.admin)
        .json(json!({ "number": "1" }))
        .await
        .assert_redirect_to("/tables");
    let far = DiningTable::query()
        .filter(DiningTable::branch_id.eq(shop.ubud.id))
        .first_or_fail()
        .await?;
    let order = |qty: i64| json!({ "items": [{ "product_id": shop.rice.id, "qty": qty }] });

    app.post(far.order_path())
        .json(order(11))
        .await
        .assert_invalid(&["items"]);
    app.post(far.order_path()).json(order(2)).await;

    let bill = OpenBill::query().first_or_fail().await?;
    assert_eq!(bill.branch_id, shop.ubud.id);
    app.get(format!("{}/status", near.order_path()))
        .await
        .assert_json_path("open_bill", Value::Null);
    app.get("/kasir")
        .acting_as(&shop.ani)
        .await
        .assert_inertia()
        .satisfies("openBills", |bills: Vec<Value>| bills.is_empty());
    app.get("/kasir")
        .acting_as(&shop.budi)
        .await
        .assert_inertia()
        .satisfies("openBills", |bills: Vec<Value>| bills.len() == 1);

    app.put(format!("/tables/{}", near.id))
        .acting_as(&shop.admin)
        .json(json!({ "number": "1", "capacity": 4, "is_active": true }))
        .await
        .assert_redirect_to("/tables");

    Ok(())
}

#[laravel::test]
async fn branches_with_staff_stay_active(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let form = json!({ "name": "Ubud", "is_active": false });

    app.get("/branches").acting_as(&shop.ani).await.assert_forbidden();
    app.put(format!("/branches/{}", shop.ubud.id))
        .acting_as(&shop.admin)
        .json(form.clone())
        .await
        .assert_invalid(&["is_active"]);
    app.put(format!("/branches/{}", Branch::MAIN))
        .acting_as(&shop.admin)
        .json(form.clone())
        .await
        .assert_invalid(&["is_active"]);

    app.put(format!("/users/{}", shop.budi.id))
        .acting_as(&shop.admin)
        .json(json!({ "name": "Budi", "email": shop.budi.email, "role": "kasir", "branch_id": Branch::MAIN }))
        .await
        .assert_redirect_to("/users");
    app.put(format!("/branches/{}", shop.ubud.id))
        .acting_as(&shop.admin)
        .json(form)
        .await
        .assert_redirect_to("/branches");
    assert_eq!(
        User::query()
            .filter(User::id.eq(shop.budi.id))
            .first_or_fail()
            .await?
            .branch_id,
        Branch::MAIN
    );

    Ok(())
}

#[laravel::test]
async fn cancelled_transfers_come_back_with_their_dates(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    create!(ProductBatch {
        product_id: shop.rice.id,
        expires_at: "2027-01-10".parse::<Date>()?,
        qty: 20,
    })
    .await?;
    app.post("/stock-transfers")
        .acting_as(&shop.admin)
        .json(json!({ "to_branch_id": shop.ubud.id, "items": [{ "product_id": shop.rice.id, "qty": 8 }] }))
        .await;
    let transfer = StockTransfer::query().first_or_fail().await?;
    let cancel = format!("/stock-transfers/{}/cancel", transfer.id);

    app.put(format!("/users/{}", shop.budi.id))
        .acting_as(&shop.admin)
        .json(json!({ "name": "Budi", "email": shop.budi.email, "role": "kasir", "branch_id": Branch::MAIN }))
        .await;
    app.put(format!("/branches/{}", shop.ubud.id))
        .acting_as(&shop.admin)
        .json(json!({ "name": "Ubud", "is_active": false }))
        .await
        .assert_invalid(&["is_active"]);

    app.post(&cancel).acting_as(&shop.ani).await.assert_forbidden();
    app.post(&cancel)
        .acting_as(&shop.admin)
        .await
        .assert_redirect_to("/stock-transfers");
    assert_eq!(stock(&shop).await?, (30, 20, 10));
    assert_eq!(ProductBatch::query().sum(ProductBatch::qty).await?, Some(20));
    app.post(&cancel)
        .acting_as(&shop.admin)
        .json(json!({}))
        .await
        .assert_invalid(&["transfer"]);

    Ok(())
}

#[laravel::test]
async fn goods_on_the_way_still_count_in_the_average_cost(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let supplier = Supplier::factory().create().await?;
    app.post("/stock-transfers")
        .acting_as(&shop.admin)
        .json(json!({ "to_branch_id": shop.ubud.id, "items": [{ "product_id": shop.rice.id, "qty": 20 }] }))
        .await;
    app.post("/purchases")
        .acting_as(&shop.admin)
        .json(json!({
            "supplier_id": supplier.id,
            "ordered_at": laravel::time::today().to_string(),
            "receive_now": true,
            "items": [{ "product_id": shop.rice.id, "qty": 10, "cost": 10_000 }],
        }))
        .await;

    assert_eq!(Product::query().first_or_fail().await?.cost, 7_000);

    Ok(())
}

#[laravel::test]
async fn a_branch_can_sell_at_its_own_price(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    update!(Product::query().filter(Product::id.eq(shop.rice.id)) {
        wholesale_min_qty: Some(3),
        wholesale_price: Some(9_000),
    })
    .await?;
    let save = |price: Value| {
        json!({
            "sku": "BERAS", "name": "Beras", "price": 10_000, "cost": 6_000, "stock": 20, "is_active": true,
            "wholesale_min_qty": 3, "wholesale_price": 9_000,
            "branch_prices": { shop.ubud.id.to_string(): price, Branch::MAIN.to_string(): null },
        })
    };
    let page = format!("/products/{}", shop.rice.id);

    app.put(&page)
        .acting_as(&shop.admin)
        .json(save(json!(-1)))
        .await
        .assert_invalid(&["branch_prices"]);
    app.put(&page)
        .acting_as(&shop.admin)
        .json(save(json!(12_000)))
        .await
        .assert_redirect_to("/products");
    app.get("/kasir")
        .acting_as(&shop.budi)
        .await
        .assert_inertia()
        .equals("products.0.price", 12_000);
    app.get("/kasir")
        .acting_as(&shop.ani)
        .await
        .assert_inertia()
        .equals("products.0.price", 10_000);
    app.get(format!("{page}/edit"))
        .with_session(json!({ "branch_id": shop.ubud.id }))
        .acting_as(&shop.admin)
        .await
        .assert_inertia()
        .equals("product.price", 10_000)
        .equals("branchPrices.1.price", 12_000);

    app.post("/open-bills")
        .acting_as(&shop.budi)
        .json(json!({ "order_type": "takeaway", "items": [{ "product_id": shop.rice.id, "qty": 1 }] }))
        .await
        .assert_ok();
    assert_eq!(OpenBillItem::query().first_or_fail().await?.price, 12_000);

    for (qty, total) in [(1, 12_000), (3, 27_000)] {
        app.post("/kasir")
            .acting_as(&shop.budi)
            .json(cart(&shop, qty))
            .await
            .assert_ok();
        assert_eq!(latest_sale().await?.total, total);
    }

    app.put(&page).acting_as(&shop.admin).json(save(json!(8_000))).await;
    app.post("/kasir")
        .acting_as(&shop.budi)
        .json(cart(&shop, 3))
        .await
        .assert_ok();
    assert_eq!(latest_sale().await?.total, 24_000);

    app.put(&page).acting_as(&shop.admin).json(save(Value::Null)).await;
    assert!(!BranchPrice::query().exists().await?);

    Ok(())
}
