use app::models::{ActivityLog, CashierShift, Customer, PaymentMethod, Product, Setting, Transaction, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

fn at(app: &Application, time: &str) -> laravel::Result<()> {
    app.travel_to(format!("2026-12-26T{time}Z").parse::<Timestamp>()?);
    Ok(())
}

async fn product() -> laravel::Result<Product> {
    create!(Product {
        name: "Kopi",
        sku: "KOPI",
        price: 10_000,
        cost: 5_000,
        stock: 50,
        is_active: true,
    })
    .await
}

fn cart(product: &Product, qty: i64) -> Value {
    json!({ "items": [{ "product_id": product.id, "qty": qty }], "cash": 100_000, "payment_method": "cash" })
}

async fn open(app: &Application, user: &User, cash: i64) -> laravel::Result<CashierShift> {
    app.post("/shifts")
        .acting_as(user)
        .json(json!({ "opening_cash": cash }))
        .await;

    CashierShift::query()
        .order_by(CashierShift::id.desc())
        .first_or_fail()
        .await
}

async fn reload(shift: &CashierShift) -> laravel::Result<CashierShift> {
    CashierShift::query()
        .filter(CashierShift::id.eq(shift.id))
        .first_or_fail()
        .await
}

#[laravel::test]
async fn a_shift_counts_only_its_own_cashier_and_time(app: Application) -> laravel::Result<()> {
    let ani = User::factory().create().await?;
    let budi = User::factory().create().await?;
    let admin = User::factory().admin().create().await?;
    let product = product().await?;

    at(&app, "01:00:00")?;
    app.post("/kasir")
        .acting_as(&ani)
        .json(cart(&product, 1))
        .await
        .assert_ok();

    at(&app, "02:00:00")?;
    let shift = open(&app, &ani, 100_000).await?;

    at(&app, "03:00:00")?;
    app.post("/kasir")
        .acting_as(&ani)
        .json(cart(&product, 3))
        .await
        .assert_ok();
    app.post("/kasir")
        .acting_as(&budi)
        .json(cart(&product, 5))
        .await
        .assert_ok();
    app.post("/kasir")
        .acting_as(&ani)
        .json(json!({ "items": [{ "product_id": product.id, "qty": 2 }], "cash": 0, "payment_method": "qris" }))
        .await
        .assert_ok();
    for (direction, amount) in [("in", 50_000), ("out", 20_000)] {
        app.post(format!("/shifts/{}/movements", shift.id))
            .acting_as(&ani)
            .json(json!({ "direction": direction, "amount": amount, "note": "Uang receh" }))
            .await
            .assert_redirect_to(format!("/shifts/{}", shift.id));
    }

    at(&app, "04:00:00")?;
    app.post(format!("/shifts/{}/close", shift.id))
        .acting_as(&ani)
        .json(json!({ "counted_cash": 155_000 }))
        .await
        .assert_redirect_to(format!("/shifts/{}", shift.id));

    let closed = reload(&shift).await?;
    assert_eq!(closed.cash_sales, 30_000);
    assert_eq!((closed.cash_in, closed.cash_out), (50_000, 20_000));
    assert_eq!(closed.expected_cash, 160_000);
    assert_eq!(closed.difference, -5_000);
    assert_eq!(closed.closed_by, Some(ani.id));
    assert!(
        ActivityLog::query()
            .filter(ActivityLog::action.eq("shift.close"))
            .exists()
            .await?
    );

    app.post(format!("/shifts/{}/close", shift.id))
        .acting_as(&admin)
        .json(json!({ "counted_cash": 0 }))
        .await
        .assert_invalid(&["shift"]);
    assert_eq!(reload(&shift).await?.counted_cash, 155_000);

    Ok(())
}

#[laravel::test]
async fn a_shift_counts_cash_debt_payments_refunds_and_expenses(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let customer: Customer = Customer::factory().create().await?;
    let product = product().await?;

    at(&app, "02:00:00")?;
    let shift = open(&app, &admin, 0).await?;

    at(&app, "03:00:00")?;
    app.post("/kasir")
        .acting_as(&admin)
        .json(json!({
            "items": [{ "product_id": product.id, "qty": 4 }],
            "cash": 0,
            "payment_method": "credit",
            "customer_id": customer.id,
        }))
        .await
        .assert_ok();
    app.post(format!("/customers/{}/debt-payments", customer.id))
        .acting_as(&admin)
        .json(json!({ "amount": 15_000, "method": "cash" }))
        .await;
    app.post("/kasir")
        .acting_as(&admin)
        .json(cart(&product, 2))
        .await
        .assert_ok();
    let sale = Transaction::query()
        .filter(Transaction::payment_method.eq(PaymentMethod::Cash))
        .with(Transaction::items)
        .first_or_fail()
        .await?;
    app.post(format!("/transactions/{}/returns", sale.id))
        .acting_as(&admin)
        .json(json!({ "reason": "Rusak", "items": { sale.items[0].id.to_string(): 1 } }))
        .await;
    for (date, amount) in [("2026-12-26", 3_000), ("2026-12-01", 9_000)] {
        app.post("/expenses")
            .acting_as(&admin)
            .json(json!({
                "date": date,
                "category": "listrik",
                "description": "Token",
                "amount": amount,
                "payment_method": "cash",
            }))
            .await;
    }

    at(&app, "04:00:00")?;
    app.post(format!("/shifts/{}/close", shift.id))
        .acting_as(&admin)
        .json(json!({ "counted_cash": 22_000 }))
        .await;

    let closed = reload(&shift).await?;
    assert_eq!(closed.cash_sales, 20_000);
    assert_eq!(closed.cash_debt_payments, 15_000);
    assert_eq!(closed.cash_refunds, 10_000);
    assert_eq!(closed.cash_expenses, 3_000);
    assert_eq!(closed.difference, 0);

    Ok(())
}

#[laravel::test]
async fn cashiers_only_reach_their_own_shifts(app: Application) -> laravel::Result<()> {
    let ani = User::factory().create().await?;
    let budi = User::factory().create().await?;
    let admin = User::factory().admin().create().await?;
    let shift = open(&app, &ani, 10_000).await?;

    app.post("/shifts")
        .acting_as(&ani)
        .json(json!({ "opening_cash": 5_000 }))
        .await
        .assert_invalid(&["opening_cash"]);

    let page = format!("/shifts/{}", shift.id);
    app.get(&page).acting_as(&budi).await.assert_forbidden();
    app.post(format!("{page}/close"))
        .acting_as(&budi)
        .json(json!({ "counted_cash": 0 }))
        .await
        .assert_forbidden();
    app.post(format!("{page}/movements"))
        .acting_as(&budi)
        .json(json!({ "direction": "out", "amount": 1_000, "note": "x" }))
        .await
        .assert_forbidden();
    app.get(&page).acting_as(&admin).await.assert_ok();

    app.get("/shifts")
        .acting_as(&budi)
        .await
        .assert_inertia()
        .component("Shifts/Index")
        .satisfies("shifts.data", |rows: Vec<Value>| rows.is_empty());
    app.get("/shifts")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Shifts/Index")
        .satisfies("shifts.data", |rows: Vec<Value>| rows.len() == 1);

    Ok(())
}

#[laravel::test]
async fn selling_can_require_an_open_shift(app: Application) -> laravel::Result<()> {
    let ani = User::factory().create().await?;
    let product = product().await?;
    Setting::set("require_shift", "1").await?;

    app.post("/kasir")
        .acting_as(&ani)
        .json(cart(&product, 1))
        .await
        .assert_invalid(&["shift"]);
    assert_eq!(Transaction::query().count().await?, 0);

    open(&app, &ani, 0).await?;
    app.post("/kasir")
        .acting_as(&ani)
        .json(cart(&product, 1))
        .await
        .assert_ok();

    Ok(())
}
