use app::models::{Customer, DebtPayment, PaymentMethod, Product, Setting, Transaction, TransactionReturn, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

async fn rice() -> laravel::Result<Product> {
    create!(Product {
        sku: "BRS-5",
        name: "Beras 5 kg",
        price: 50_000,
        cost: 40_000,
        stock: 20,
    })
    .await
}

/// Buys `qty` bags of rice on credit from the cashier screen.
async fn buy_on_credit(
    app: &Application,
    cashier: &User,
    customer: &Customer,
    product: &Product,
    qty: i64,
) -> laravel::Result<Transaction> {
    app.post("/kasir")
        .acting_as(cashier)
        .json(json!({
            "items": [{ "product_id": product.id, "qty": qty }],
            "payments": [{ "method": "credit", "amount": product.price * qty }],
            "customer_id": customer.id,
        }))
        .await
        .assert_ok()
        .assert_json_path("payment_method_label", "Kasbon");

    Transaction::query().latest(Transaction::id).first_or_fail().await
}

async fn debt_of(customer: &Customer) -> laravel::Result<i64> {
    Ok(Customer::find_or_fail(customer.id).await?.debt)
}

#[laravel::test]
async fn a_credit_sale_needs_a_customer_and_adds_to_their_debt(app: Application) -> laravel::Result<()> {
    let cashier = User::factory().create().await?;
    let customer = Customer::factory().create().await?;
    let rice = rice().await?;

    app.post("/kasir")
        .acting_as(&cashier)
        .json(json!({
            "items": [{ "product_id": rice.id, "qty": 1 }],
            "payments": [{ "method": "credit", "amount": 50_000 }],
        }))
        .await
        .assert_invalid(&["customer_id"]);
    assert_eq!(Transaction::query().count().await?, 0);

    app.post("/kasir")
        .acting_as(&cashier)
        .json(json!({
            "items": [{ "product_id": rice.id, "qty": 1 }],
            "payments": [
                { "method": "cash", "amount": 20_000 },
                { "method": "credit", "amount": 30_000 },
            ],
            "customer_id": customer.id,
        }))
        .await
        .assert_ok()
        .assert_json_path("customer.debt", 30_000);

    assert_eq!(debt_of(&customer).await?, 30_000);

    Ok(())
}

#[laravel::test]
async fn cashiers_can_record_payments_up_to_the_remaining_debt(app: Application) -> laravel::Result<()> {
    let cashier = User::factory().create().await?;
    let customer = Customer::factory().create().await?;
    let rice = rice().await?;
    buy_on_credit(&app, &cashier, &customer, &rice, 1).await?;
    let url = format!("/customers/{}/debt-payments", customer.id);

    app.get("/debts").await.assert_redirect_to("/login");
    app.post(&url)
        .acting_as(&cashier)
        .json(json!({ "amount": 50_001, "method": "cash" }))
        .await
        .assert_invalid(&["amount"]);
    app.post(&url)
        .acting_as(&cashier)
        .json(json!({ "amount": 10_000, "method": "credit" }))
        .await
        .assert_invalid(&["method"]);

    app.post(&url)
        .acting_as(&cashier)
        .json(json!({ "amount": 20_000, "method": "cash", "note": "Titip" }))
        .await
        .assert_redirect_to(format!("/customers/{}", customer.id));

    let payment = DebtPayment::query().first_or_fail().await?;
    assert_eq!((payment.amount, payment.debt_after), (20_000, 30_000));

    app.get("/debts")
        .acting_as(&cashier)
        .await
        .assert_inertia()
        .component("Debts/Index")
        .equals("totalDebt", 30_000)
        .equals("customers.data.0.debt", 30_000)
        .equals("recent.0.amount", 20_000);

    Ok(())
}

#[laravel::test]
async fn returns_reduce_the_debt_before_money_is_paid_back(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let customer = Customer::factory().create().await?;
    let rice = rice().await?;
    let mut sale = buy_on_credit(&app, &admin, &customer, &rice, 2).await?;
    sale.load(Transaction::items).await?;
    let item_id = sale.items[0].id.to_string();

    app.post(format!("/customers/{}/debt-payments", customer.id))
        .acting_as(&admin)
        .json(json!({ "amount": 70_000, "method": "transfer" }))
        .await;

    app.post(format!("/transactions/{}/returns", sale.id))
        .acting_as(&admin)
        .json(json!({ "reason": "Rusak", "items": { item_id: 1 } }))
        .await;

    let returned = TransactionReturn::query().first_or_fail().await?;
    assert_eq!((returned.refund_total, returned.debt_reduction), (50_000, 30_000));
    assert_eq!(returned.cash_refund(PaymentMethod::Credit), 20_000);
    assert_eq!(debt_of(&customer).await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_credit_sale_can_be_voided_only_while_unpaid(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let customer = Customer::factory().create().await?;
    let rice = rice().await?;
    let first = buy_on_credit(&app, &admin, &customer, &rice, 1).await?;

    app.post(format!("/transactions/{}/void", first.id))
        .acting_as(&admin)
        .json(json!({ "reason": "Salah input" }))
        .await;
    assert_eq!(debt_of(&customer).await?, 0);
    assert!(Transaction::find_or_fail(first.id).await?.is_voided());

    let second = buy_on_credit(&app, &admin, &customer, &rice, 1).await?;
    app.post(format!("/customers/{}/debt-payments", customer.id))
        .acting_as(&admin)
        .json(json!({ "amount": 10_000, "method": "cash" }))
        .await;
    app.post(format!("/transactions/{}/void", second.id))
        .acting_as(&admin)
        .json(json!({ "reason": "Salah input" }))
        .await
        .assert_session_has(
            "inertia.flash_data.error",
            "Kasbon transaksi ini sudah dibayar, jadi tidak bisa dibatalkan. Pakai retur agar uangnya tercatat.",
        );

    assert!(!Transaction::find_or_fail(second.id).await?.is_voided());
    assert_eq!(debt_of(&customer).await?, 40_000);
    assert_eq!(Product::find_or_fail(rice.id).await?.stock, 19);

    Ok(())
}

#[laravel::test]
async fn only_paid_debt_counts_as_money_in(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-12-17T10:00:00Z".parse::<Timestamp>()?);
    let admin = User::factory().admin().create().await?;
    let customer = Customer::factory().create().await?;
    let rice = rice().await?;
    buy_on_credit(&app, &admin, &customer, &rice, 2).await?;
    app.post(format!("/customers/{}/debt-payments", customer.id))
        .acting_as(&admin)
        .json(json!({ "amount": 40_000, "method": "cash" }))
        .await;

    app.get("/reports/cash-flow?from=2026-12-17&to=2026-12-17")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("summary", |summary: Value| {
            summary["cash_in"] == 40_000
                && summary["non_cash_in"] == 0
                && summary["credit_sales"] == 100_000
                && summary["debt_paid"] == 40_000
        });

    app.get("/cash-closings")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("summary", |summary: Value| {
            summary["cash_sales"] == 0
                && summary["non_cash_sales"] == 0
                && summary["credit_sales"] == 100_000
                && summary["cash_debt_payments"] == 40_000
        });

    app.post("/cash-closings")
        .acting_as(&admin)
        .json(json!({ "date": "2026-12-17", "opening_cash": 100_000, "counted_cash": 140_000 }))
        .await
        .assert_session_has(
            "inertia.flash_data.success",
            "Tutup kasir 17/12/2026 disimpan (selisih sesuai Rp 0).",
        );

    Ok(())
}

#[laravel::test]
async fn a_customer_with_debt_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let customer = Customer::factory().create().await?;
    let rice = rice().await?;
    buy_on_credit(&app, &admin, &customer, &rice, 1).await?;

    app.delete(format!("/customers/{}", customer.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to(format!("/customers/{}", customer.id));
    app.assert_model_exists(&customer).await;

    Ok(())
}

#[laravel::test]
async fn wholesale_prices_apply_once_the_quantity_is_reached(app: Application) -> laravel::Result<()> {
    Setting::set("store_name", "Toko Grosir").await?;
    let cashier = User::factory().create().await?;
    let soap = create!(Product {
        sku: "SBN-1",
        name: "Sabun",
        price: 5_000,
        cost: 3_000,
        stock: 100,
        wholesale_min_qty: 12,
        wholesale_price: 4_500,
    })
    .await?;

    for (lines, total) in [
        (json!([{ "product_id": soap.id, "qty": 11 }]), 55_000),
        (json!([{ "product_id": soap.id, "qty": 12 }]), 54_000),
        (
            json!([
                { "product_id": soap.id, "qty": 6 },
                { "product_id": soap.id, "qty": 6, "note": "Bungkus terpisah" },
            ]),
            54_000,
        ),
    ] {
        app.post("/kasir")
            .acting_as(&cashier)
            .json(json!({ "items": lines, "cash": 60_000 }))
            .await
            .assert_ok()
            .assert_json_path("total", total);
    }

    Ok(())
}
