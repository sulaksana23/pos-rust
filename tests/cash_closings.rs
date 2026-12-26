use app::models::{
    CashClosing, Expense, ExpenseCategory, PaymentMethod, Product, Purchase, PurchasePayment, Transaction,
    TransactionReturn, TransactionStatus, User,
};
use laravel::db;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde_json::{Value, json};

async fn sale(user: &User, receipt_no: &str, total: i64, method: PaymentMethod) -> laravel::Result<Transaction> {
    let product = create!(Product {
        sku: format!("SKU-{receipt_no}"),
        name: "Kopi",
        price: 10_000,
        cost: 5_000,
        stock: 10,
    })
    .await?;

    let transaction = create!(Transaction {
        receipt_no,
        user,
        subtotal: total,
        total,
        cash: total,
        change: 0,
        payment_method: method,
    })
    .await?;

    create!(transaction.items() {
        product_id: product.id,
        product_name: &product.name,
        price: total,
        cost: 5_000,
        qty: 1,
        subtotal: total,
    })
    .await?;

    create!(transaction.payments() {
        method,
        amount: total,
    })
    .await?;

    Ok(transaction)
}

async fn record_return(transaction: &Transaction, refund: i64) -> laravel::Result<TransactionReturn> {
    let item = app::models::TransactionItem::query()
        .filter(app::models::TransactionItem::transaction_id.eq(transaction.id))
        .first_or_fail()
        .await?;

    let transaction_return = create!(TransactionReturn {
        transaction_id: transaction.id,
        user_id: transaction.user_id,
        reason: "Retur",
        gross_amount: refund,
        refund_total: refund,
        cost_total: 5_000,
    })
    .await?;

    create!(transaction_return.items() {
        transaction_item_id: item.id,
        product_id: item.product_id,
        product_name: &item.product_name,
        price: item.price,
        cost: item.cost,
        qty: 1,
        subtotal: refund,
    })
    .await?;

    Ok(transaction_return)
}

async fn travel(app: &Application, at: &str) -> laravel::Result<()> {
    app.travel_to(at.parse::<Timestamp>()?);
    Ok(())
}

#[laravel::test]
async fn admin_can_close_cashier_and_cash_summary_excludes_non_cash_void_and_subtracts_refunds(
    app: Application,
) -> laravel::Result<()> {
    travel(&app, "2026-12-17T21:00:00Z").await?;

    let admin = User::factory().admin().create().await?;
    let kasir = User::factory().create().await?;

    let cash_sale = sale(&kasir, "TRX-A-0001", 36_000, PaymentMethod::Cash).await?;
    sale(&kasir, "TRX-B-0001", 20_000, PaymentMethod::Qris).await?;
    let voided = sale(&kasir, "TRX-C-0001", 50_000, PaymentMethod::Cash).await?;
    update!(Transaction::query().filter(Transaction::id.eq(voided.id)) {
        status: TransactionStatus::Voided,
    })
    .await?;
    record_return(&cash_sale, 18_000).await?;

    // Retur dari transaksi non-tunai tidak mengurangi uang laci.
    let qris_sale = sale(&kasir, "TRX-D-0001", 15_000, PaymentMethod::Qris).await?;
    record_return(&qris_sale, 5_000).await?;

    app.post("/cash-closings")
        .acting_as(&admin)
        .json(json!({
            "date": "2026-12-17",
            "opening_cash": 100_000,
            "counted_cash": 118_000,
            "note": "Pas",
        }))
        .await
        .assert_redirect_to("/cash-closings?date=2026-12-17")
        .assert_session_has(
            "inertia.flash_data.success",
            "Tutup kasir 17/12/2026 disimpan (selisih sesuai Rp 0).",
        );

    let closing = CashClosing::query().first_or_fail().await?;
    assert_eq!(closing.date.to_string(), "2026-12-17");
    assert_eq!(closing.user_id, admin.id);
    assert_eq!(closing.opening_cash, 100_000);
    assert_eq!(closing.cash_sales, 36_000);
    assert_eq!(closing.cash_refunds, 18_000);
    assert_eq!(closing.expected_cash, 118_000);
    assert_eq!(closing.counted_cash, 118_000);
    assert_eq!(closing.difference, 0);
    assert_eq!(closing.note.as_deref(), Some("Pas"));

    let log = app::models::ActivityLog::query()
        .filter(app::models::ActivityLog::action.eq("cash_closing.create"))
        .first_or_fail()
        .await?;
    assert_eq!(log.subject_id, Some(closing.id));
    assert_eq!(log.description, "Tutup kasir 17/12/2026 (selisih sesuai)");

    Ok(())
}

#[laravel::test]
async fn split_payment_cash_portion_counts_and_change_is_subtracted(app: Application) -> laravel::Result<()> {
    travel(&app, "2026-12-17T21:00:00Z").await?;

    let admin = User::factory().admin().create().await?;
    let kasir = User::factory().create().await?;

    let product = create!(Product {
        sku: "SKU-SPLIT",
        name: "Kopi",
        price: 18_000,
        cost: 9_000,
        stock: 10,
    })
    .await?;

    let transaction = create!(Transaction {
        receipt_no: "TRX-SPLIT-0001",
        user: &kasir,
        subtotal: 36_000,
        total: 36_000,
        cash: 40_000,
        change: 4_000,
        payment_method: PaymentMethod::Mixed,
    })
    .await?;

    create!(transaction.items() {
        product_id: product.id,
        product_name: &product.name,
        price: 18_000,
        cost: 9_000,
        qty: 2,
        subtotal: 36_000,
    })
    .await?;

    create!(transaction.payments() {
        method: PaymentMethod::Cash,
        amount: 30_000,
    })
    .await?;
    create!(transaction.payments() {
        method: PaymentMethod::Qris,
        amount: 10_000,
    })
    .await?;

    app.get("/cash-closings?date=2026-12-17")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("CashClosings/Index")
        .satisfies("summary", |summary: Value| {
            summary["cash_sales"] == 26_000 && summary["non_cash_sales"] == 10_000
        });

    Ok(())
}

#[laravel::test]
async fn difference_is_stored_when_counted_cash_is_less_or_more(app: Application) -> laravel::Result<()> {
    travel(&app, "2026-12-17T21:00:00Z").await?;

    let admin = User::factory().admin().create().await?;
    let kasir = User::factory().create().await?;
    sale(&kasir, "TRX-A-0001", 50_000, PaymentMethod::Cash).await?;

    app.post("/cash-closings")
        .acting_as(&admin)
        .json(json!({
            "date": "2026-12-17",
            "opening_cash": 100_000,
            "counted_cash": 142_000,
        }))
        .await
        .assert_session_has(
            "inertia.flash_data.success",
            "Tutup kasir 17/12/2026 disimpan (selisih kurang Rp 8.000).",
        );

    let closing = CashClosing::query().first_or_fail().await?;
    assert_eq!(closing.difference, -8_000);
    assert_eq!(closing.difference_label(), "Kurang");

    // Tanggal lain lebih: buat data kemarin.
    let yesterday_sale = sale(&kasir, "TRX-B-0001", 20_000, PaymentMethod::Cash).await?;
    let yesterday_at: Timestamp = "2026-12-16T10:00:00Z".parse()?;
    Transaction::query()
        .filter(Transaction::id.eq(yesterday_sale.id))
        .update_values(db::values! { created_at: yesterday_at })
        .await?;

    app.post("/cash-closings")
        .acting_as(&admin)
        .json(json!({
            "date": "2026-12-16",
            "opening_cash": 0,
            "counted_cash": 25_000,
        }))
        .await
        .assert_session_has(
            "inertia.flash_data.success",
            "Tutup kasir 16/12/2026 disimpan (selisih lebih Rp 5.000).",
        );

    let second = CashClosing::query()
        .filter(CashClosing::date.eq("2026-12-16".parse::<Date>()?))
        .first_or_fail()
        .await?;
    assert_eq!(second.difference, 5_000);
    assert_eq!(second.difference_label(), "Lebih");

    Ok(())
}

#[laravel::test]
async fn same_date_cannot_be_closed_twice(app: Application) -> laravel::Result<()> {
    travel(&app, "2026-12-17T21:00:00Z").await?;

    let admin = User::factory().admin().create().await?;

    app.post("/cash-closings")
        .acting_as(&admin)
        .json(json!({
            "date": "2026-12-17",
            "opening_cash": 0,
            "counted_cash": 0,
        }))
        .await
        .assert_redirect_to("/cash-closings?date=2026-12-17");

    app.post("/cash-closings")
        .acting_as(&admin)
        .from("/cash-closings")
        .json(json!({
            "date": "2026-12-17",
            "opening_cash": 0,
            "counted_cash": 0,
        }))
        .await
        .assert_invalid(&["date"]);

    assert_eq!(CashClosing::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn validation_rejects_future_date_and_negative_amounts(app: Application) -> laravel::Result<()> {
    travel(&app, "2026-12-17T21:00:00Z").await?;

    let admin = User::factory().admin().create().await?;

    app.post("/cash-closings")
        .acting_as(&admin)
        .from("/cash-closings")
        .json(json!({
            "date": "2026-12-18",
            "opening_cash": 0,
            "counted_cash": 0,
        }))
        .await
        .assert_invalid(&["date"]);

    app.post("/cash-closings")
        .acting_as(&admin)
        .from("/cash-closings")
        .json(json!({
            "date": "2026-12-17",
            "opening_cash": -1,
            "counted_cash": -5,
        }))
        .await
        .assert_invalid(&["opening_cash", "counted_cash"]);

    assert_eq!(CashClosing::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn kasir_cannot_access_cash_closings(app: Application) -> laravel::Result<()> {
    travel(&app, "2026-12-17T21:00:00Z").await?;

    let kasir = User::factory().create().await?;

    app.get("/cash-closings").acting_as(&kasir).await.assert_forbidden();
    app.post("/cash-closings")
        .acting_as(&kasir)
        .json(json!({
            "date": "2026-12-17",
            "opening_cash": 0,
            "counted_cash": 0,
        }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn page_shows_summary_for_selected_date_and_history(app: Application) -> laravel::Result<()> {
    travel(&app, "2026-12-17T21:00:00Z").await?;

    let admin = User::factory().admin().create().await?;
    let kasir = User::factory().create().await?;
    sale(&kasir, "TRX-A-0001", 50_000, PaymentMethod::Cash).await?;
    let older = sale(&kasir, "TRX-B-0001", 10_000, PaymentMethod::Cash).await?;
    let older_at: Timestamp = "2026-12-16T10:00:00Z".parse()?;
    Transaction::query()
        .filter(Transaction::id.eq(older.id))
        .update_values(db::values! { created_at: older_at })
        .await?;

    app.post("/cash-closings")
        .acting_as(&admin)
        .json(json!({
            "date": "2026-12-17",
            "opening_cash": 50_000,
            "counted_cash": 100_000,
            "note": "Lengkap",
        }))
        .await;

    app.get("/cash-closings?date=2026-12-17")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("CashClosings/Index")
        .satisfies("summary", |summary: Value| {
            summary["cash_sales"] == 50_000 && summary["transaction_count"] == 1
        })
        .satisfies("closing", |closing: Value| {
            closing.is_object() && closing["difference"] == 0 && closing["note"] == "Lengkap"
        })
        .satisfies("history.data", |rows: Vec<Value>| rows.len() == 1);

    app.get("/cash-closings?date=2026-12-16")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("CashClosings/Index")
        .satisfies("summary", |summary: Value| summary["cash_sales"] == 10_000)
        .satisfies("closing", |closing: Value| closing.is_null());

    Ok(())
}

#[laravel::test]
async fn cash_closing_subtracts_only_cash_expenses(app: Application) -> laravel::Result<()> {
    travel(&app, "2026-12-17T21:00:00Z").await?;

    let admin = User::factory().admin().create().await?;
    let kasir = User::factory().create().await?;
    sale(&kasir, "TRX-CLOSE-EXP-0001", 40_000, PaymentMethod::Cash).await?;

    let today: Date = "2026-12-17".parse()?;

    create!(Expense {
        date: today,
        category: ExpenseCategory::Listrik,
        description: "Listrik",
        amount: 5_000,
        payment_method: PaymentMethod::Cash,
        user_id: admin.id,
    })
    .await?;
    create!(Expense {
        date: today,
        category: ExpenseCategory::Bahan,
        description: "Bahan",
        amount: 7_000,
        payment_method: PaymentMethod::Transfer,
        user_id: admin.id,
    })
    .await?;

    app.get("/cash-closings?date=2026-12-17")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("CashClosings/Index")
        .satisfies("summary", |summary: Value| {
            summary["cash_sales"] == 40_000 && summary["cash_expenses"] == 5_000
        });

    app.post("/cash-closings")
        .acting_as(&admin)
        .json(json!({
            "date": "2026-12-17",
            "opening_cash": 100_000,
            "counted_cash": 135_000,
        }))
        .await
        .assert_redirect_to("/cash-closings?date=2026-12-17");

    let closing = CashClosing::query().first_or_fail().await?;
    assert_eq!(closing.cash_expenses, 5_000);
    assert_eq!(closing.expected_cash, 135_000);
    assert_eq!(closing.difference, 0);

    Ok(())
}

#[laravel::test]
async fn refunds_of_older_sales_and_cash_paid_to_suppliers_leave_the_drawer(app: Application) -> laravel::Result<()> {
    travel(&app, "2026-12-17T21:00:00Z").await?;

    let admin = User::factory().admin().create().await?;
    let older = sale(&admin, "TRX-LAMA-0001", 30_000, PaymentMethod::Cash).await?;
    let older_at: Timestamp = "2026-12-15T10:00:00Z".parse()?;
    Transaction::query()
        .filter(Transaction::id.eq(older.id))
        .update_values(db::values! { created_at: older_at })
        .await?;
    record_return(&older, 12_000).await?;

    let purchase = Purchase::factory().create().await?;
    create!(PurchasePayment {
        purchase_id: purchase.id,
        user_id: admin.id,
        paid_at: "2026-12-17".parse::<Date>()?,
        amount: 25_000,
        payment_method: PaymentMethod::Cash,
    })
    .await?;

    app.get("/cash-closings?date=2026-12-17")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("summary", |summary: Value| {
            summary["cash_sales"] == 0 && summary["cash_refunds"] == 12_000 && summary["cash_expenses"] == 25_000
        });

    Ok(())
}
