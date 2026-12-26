use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::models::{
    ActivityLog, CashClosing, DebtPayment, Expense, PaymentMethod, PurchasePayment, Transaction, TransactionPayment,
    TransactionReturn, TransactionStatus, User,
};
use crate::support::clock::StoreClock;
use crate::support::money;

#[laravel::query]
pub struct CashClosingFilters {
    pub date: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CashClosingForm {
    #[validate(required)]
    pub date: String,
    #[validate(required, min_value(0), max_value(1_000_000_000))]
    pub opening_cash: i64,
    #[validate(required, min_value(0), max_value(1_000_000_000))]
    pub counted_cash: i64,
    #[validate(max_length(255))]
    pub note: Option<String>,
}

pub struct CashSummary {
    pub cash_sales: i64,
    pub non_cash_sales: i64,
    pub credit_sales: i64,
    pub cash_debt_payments: i64,
    pub cash_refunds: i64,
    pub cash_expenses: i64,
    pub transaction_count: i64,
}

pub async fn summary_for_date(date: Date) -> laravel::Result<CashSummary> {
    let clock = StoreClock::load().await?;
    let (start, end) = clock.days(date, date)?;

    let transactions: Vec<Transaction> = Transaction::query()
        .filter(
            Transaction::status.eq(TransactionStatus::Completed)
                & Transaction::created_at.ge(start)
                & Transaction::created_at.lt(end),
        )
        .get()
        .await?;

    let transaction_ids: Vec<u64> = transactions.iter().map(|transaction| transaction.id).collect();

    let payments: Vec<TransactionPayment> = if transaction_ids.is_empty() {
        Vec::new()
    } else {
        TransactionPayment::query()
            .filter(TransactionPayment::transaction_id.is_in(&transaction_ids))
            .get()
            .await?
    };

    let cash_tendered: i64 = payments
        .iter()
        .filter(|payment| payment.method == PaymentMethod::Cash)
        .map(|payment| payment.amount)
        .sum();
    let cash_change: i64 = transactions.iter().map(|transaction| transaction.change).sum();
    let cash_sales = cash_tendered - cash_change;
    let credit_sales: i64 = payments
        .iter()
        .filter(|payment| payment.method == PaymentMethod::Credit)
        .map(|payment| payment.amount)
        .sum();
    let non_cash_sales: i64 = payments
        .iter()
        .filter(|payment| !matches!(payment.method, PaymentMethod::Cash | PaymentMethod::Credit))
        .map(|payment| payment.amount)
        .sum();

    let returns: Vec<TransactionReturn> = TransactionReturn::query()
        .filter(TransactionReturn::created_at.ge(start) & TransactionReturn::created_at.lt(end))
        .get()
        .await?;
    let returned_ids: Vec<u64> = returns.iter().map(|row| row.transaction_id).collect();
    let returned_sales: Vec<Transaction> = Transaction::query()
        .filter(Transaction::id.is_in(&returned_ids))
        .get()
        .await?;
    let cash_refunds: i64 = returns
        .iter()
        .filter_map(|row| {
            let sale = returned_sales.iter().find(|sale| sale.id == row.transaction_id)?;

            Some(row.cash_refund(sale.payment_method))
        })
        .sum();

    let cash_debt_payments = DebtPayment::query()
        .filter(
            DebtPayment::method.eq(PaymentMethod::Cash)
                & DebtPayment::created_at.ge(start)
                & DebtPayment::created_at.lt(end),
        )
        .sum(DebtPayment::amount)
        .await?
        .unwrap_or(0);

    let supplier_payments = PurchasePayment::query()
        .filter(PurchasePayment::payment_method.eq(PaymentMethod::Cash) & PurchasePayment::paid_at.eq(date))
        .sum(PurchasePayment::amount)
        .await?
        .unwrap_or(0);

    let cash_expenses: i64 = Expense::query()
        .filter(Expense::payment_method.eq(PaymentMethod::Cash) & Expense::date.ge(date) & Expense::date.le(date))
        .get()
        .await?
        .iter()
        .map(|expense| expense.amount)
        .sum::<i64>()
        + supplier_payments;

    Ok(CashSummary {
        cash_sales,
        non_cash_sales,
        credit_sales,
        cash_debt_payments,
        cash_refunds,
        cash_expenses,
        transaction_count: transactions.len() as i64,
    })
}

pub async fn index(Query(filters): Query<CashClosingFilters>) -> laravel::Result<Page> {
    let clock = StoreClock::load().await?;
    let today = clock.today();
    let mut date = filters
        .date
        .as_deref()
        .and_then(|value| value.parse::<Date>().ok())
        .unwrap_or(today);

    if date > today {
        date = today;
    }

    let summary = summary_for_date(date).await?;
    let closing = CashClosing::query()
        .filter(CashClosing::date.eq(date))
        .with(CashClosing::user)
        .first()
        .await?;

    let history = CashClosing::query()
        .with(CashClosing::user)
        .order_by(CashClosing::date.desc())
        .paginate(12)
        .await?
        .with_query_string()
        .map(|closing| {
            json!({
                "id": closing.id,
                "date": closing.date.to_string(),
                "cashier": closing.user.name,
                "opening_cash": closing.opening_cash,
                "cash_sales": closing.cash_sales,
                "cash_debt_payments": closing.cash_debt_payments,
                "cash_refunds": closing.cash_refunds,
                "cash_expenses": closing.cash_expenses,
                "expected_cash": closing.expected_cash,
                "counted_cash": closing.counted_cash,
                "difference": closing.difference,
                "difference_label": closing.difference_label(),
                "note": closing.note,
            })
        });

    let closing_payload = closing.map(|closing| {
        json!({
            "id": closing.id,
            "date": closing.date.to_string(),
            "cashier": closing.user.name,
            "opening_cash": closing.opening_cash,
            "cash_sales": closing.cash_sales,
            "cash_debt_payments": closing.cash_debt_payments,
            "cash_refunds": closing.cash_refunds,
            "cash_expenses": closing.cash_expenses,
            "expected_cash": closing.expected_cash,
            "counted_cash": closing.counted_cash,
            "difference": closing.difference,
            "difference_label": closing.difference_label(),
            "note": closing.note,
            "created_at": clock.stamp(closing.created_at),
        })
    });

    Ok(inertia::render(
        "CashClosings/Index",
        props! {
            date => date.to_string(),
            summary => json!({
                "cash_sales": summary.cash_sales,
                "non_cash_sales": summary.non_cash_sales,
                "credit_sales": summary.credit_sales,
                "cash_debt_payments": summary.cash_debt_payments,
                "cash_refunds": summary.cash_refunds,
                "cash_expenses": summary.cash_expenses,
                "transaction_count": summary.transaction_count,
            }),
            closing => closing_payload,
            history,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<CashClosingForm>,
) -> laravel::Result<Redirect> {
    let clock = StoreClock::load().await?;
    let (form, request) = input.into_parts();
    let today = clock.today();
    let date = match form.date.trim().parse::<Date>() {
        Ok(date) => date,
        Err(_) => {
            laravel::validation::invalid!(date => "Tanggal tutup kasir tidak valid.");
        }
    };

    if date > today {
        laravel::validation::invalid!(date => "Tanggal tutup kasir tidak boleh di masa depan.");
    }

    let already_closed = CashClosing::query().filter(CashClosing::date.eq(date)).exists().await?;

    if already_closed {
        laravel::validation::invalid!(date => "Tanggal ini sudah ditutup. Pilih tanggal lain.");
    }

    let summary = summary_for_date(date).await?;
    let expected = form.opening_cash + summary.cash_sales + summary.cash_debt_payments
        - summary.cash_refunds
        - summary.cash_expenses;
    let difference = form.counted_cash - expected;
    let status = if difference == 0 {
        "sesuai"
    } else if difference > 0 {
        "lebih"
    } else {
        "kurang"
    };
    let note = form
        .note
        .map(|note| note.trim().to_owned())
        .filter(|note| !note.is_empty());

    let closing = create!(CashClosing {
        date,
        user_id: user.id,
        opening_cash: form.opening_cash,
        cash_sales: summary.cash_sales,
        cash_debt_payments: summary.cash_debt_payments,
        cash_refunds: summary.cash_refunds,
        cash_expenses: summary.cash_expenses,
        expected_cash: expected,
        counted_cash: form.counted_cash,
        difference,
        note,
    })
    .await?;

    let ip = request.ip().to_string();
    ActivityLog::record(
        Some(user.id),
        Some(&ip),
        "cash_closing.create",
        format!("Tutup kasir {} (selisih {})", date.format("%d/%m/%Y"), status),
        Some(("cash_closings", closing.id)),
        Some(json!({
            "expected_cash": expected,
            "counted_cash": form.counted_cash,
            "difference": difference,
        })),
    )
    .await?;

    inertia::flash(
        "success",
        format!(
            "Tutup kasir {} disimpan (selisih {} {}).",
            date.format("%d/%m/%Y"),
            status,
            money::rupiah(difference.abs()),
        ),
    )?;

    Ok(Redirect::to(format!("/cash-closings?date={date}")))
}
