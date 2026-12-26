use app::models::{ActivityLog, PaymentMethod, Product, Setting, Transaction, User};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

fn form(timezone: &str) -> Value {
    json!({
        "store_name": "Warung Kopi",
        "default_tax_rate": "0",
        "timezone": timezone,
    })
}

/// A cash sale rung up at an exact moment.
async fn sale(user: &User, receipt_no: &str, at: &str) -> laravel::Result<Transaction> {
    let transaction = create!(Transaction {
        receipt_no,
        user,
        subtotal: 20_000,
        total: 20_000,
        cash: 20_000,
        change: 0,
        payment_method: PaymentMethod::Cash,
    })
    .await?;

    create!(transaction.payments() {
        method: PaymentMethod::Cash,
        amount: 20_000,
    })
    .await?;

    Transaction::query()
        .filter(Transaction::id.eq(transaction.id))
        .update_values(db::values! { created_at: at.parse::<Timestamp>()? })
        .await?;

    Ok(transaction)
}

#[laravel::test]
async fn only_admin_can_manage_settings(app: Application) -> laravel::Result<()> {
    let kasir = User::factory().create().await?;

    app.get("/settings").await.assert_redirect_to("/login");
    app.get("/settings").acting_as(&kasir).await.assert_forbidden();
    app.put("/settings")
        .acting_as(&kasir)
        .json(form("Asia/Jakarta"))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn admin_can_choose_the_store_timezone(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.put("/settings")
        .acting_as(&admin)
        .json(form("Asia/Jayapura"))
        .await
        .assert_redirect_to("/settings");

    assert_eq!(Setting::timezone().await?, "Asia/Jayapura");

    let log = ActivityLog::query()
        .filter(ActivityLog::action.eq("settings.update"))
        .first_or_fail()
        .await?;
    assert_eq!(
        log.properties.expect("properties").0["after"]["timezone"],
        "Asia/Jayapura"
    );

    app.get("/settings")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Settings/Edit")
        .equals("settings.timezone", "Asia/Jayapura")
        .equals("version", env!("CARGO_PKG_VERSION"))
        .satisfies("timezones", |zones: Vec<Value>| zones.len() == 3);

    Ok(())
}

#[laravel::test]
async fn a_timezone_outside_indonesia_is_rejected(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.put("/settings")
        .acting_as(&admin)
        .json(form("Europe/London"))
        .await
        .assert_invalid(&["timezone"]);

    assert_eq!(Setting::get("timezone").await?, None);

    Ok(())
}

#[laravel::test]
async fn early_morning_sales_count_for_the_local_business_day(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    Setting::set("timezone", "Asia/Makassar").await?;
    app.travel_to("2026-12-17T23:30:00Z".parse::<Timestamp>()?);

    // 07:00 WITA on the 18th, still the 17th in UTC...
    let morning = sale(&admin, "TRX-PAGI", "2026-12-17T23:00:00Z").await?;
    sale(&admin, "TRX-KEMARIN", "2026-12-17T15:59:00Z").await?;

    app.get("/dashboard")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("today", "2026-12-18")
        .satisfies("weekly", |days: Vec<Value>| {
            days[5]["total"] == 20_000 && days[6]["total"] == 20_000
        });

    app.get("/reports?from=2026-12-18&to=2026-12-18")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("summary", |summary: Value| {
            summary["count"] == 1 && summary["revenue"] == 20_000
        });

    app.get("/transactions?from=2026-12-18&to=2026-12-18")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("summary.count", 1)
        .equals("transactions.data.0.created_at", "18/12/2026 07:00");

    app.get("/cash-closings")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("date", "2026-12-18")
        .equals("summary.cash_sales", 20_000);

    app.get(format!("/transactions/{}/receipt", morning.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("18/12/2026 07:00");

    Ok(())
}

#[laravel::test]
async fn receipt_numbers_follow_the_local_date(app: Application) -> laravel::Result<()> {
    let cashier = User::factory().create().await?;
    let coffee = create!(Product {
        sku: "KP-001",
        name: "Kopi Susu",
        price: 18_000,
        cost: 8_000,
        stock: 10,
    })
    .await?;
    app.travel_to("2026-12-17T16:30:00Z".parse::<Timestamp>()?);

    for (timezone, receipt_no) in [
        ("Asia/Jakarta", "TRX-20261217-0001"),
        ("Asia/Makassar", "TRX-20261218-0001"),
        ("Asia/Jayapura", "TRX-20261218-0002"),
    ] {
        Setting::set("timezone", timezone).await?;

        app.post("/kasir")
            .acting_as(&cashier)
            .json(json!({
                "items": [{ "product_id": coffee.id, "qty": 1 }],
                "cash": 20_000,
            }))
            .await
            .assert_ok()
            .assert_json_path("receipt_no", receipt_no);
    }

    Ok(())
}
