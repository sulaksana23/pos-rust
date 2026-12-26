use laravel::http::StatusCode;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde::Serialize;
use serde_json::json;

use crate::models::{Branch, Customer, DebtPayment, Transaction, TransactionStatus};
use crate::support::clock::StoreClock;
use crate::support::money;

#[laravel::query]
#[derive(Serialize)]
pub struct CustomerFilters {
    #[validate(max_length(64))]
    pub q: Option<String>,
}

#[laravel::query]
pub struct CustomerSearch {
    #[validate(max_length(64))]
    pub q: Option<String>,
}

#[laravel::input(fills = Customer)]
#[validate(authenticated)]
pub struct CustomerForm {
    #[validate(required, max_length(100))]
    pub name: String,
    #[validate(max_length(30))]
    pub phone: Option<String>,
    #[validate(email, max_length(255))]
    pub email: Option<String>,
    #[validate(max_length(255))]
    pub note: Option<String>,
}

#[derive(Serialize)]
pub struct CustomerPayload {
    pub id: u64,
    pub name: String,
    pub phone: Option<String>,
    pub points: i64,
    pub debt: i64,
}

impl CustomerPayload {
    pub fn new(customer: &Customer) -> Self {
        Self {
            id: customer.id,
            name: customer.name.clone(),
            phone: customer.phone.clone(),
            points: customer.points,
            debt: customer.debt,
        }
    }
}

#[derive(Serialize)]
struct CustomerRow {
    id: u64,
    name: String,
    phone: Option<String>,
    email: Option<String>,
    points: i64,
    debt: i64,
    transactions_count: u64,
    spent_total: i64,
}

pub async fn index(Query(filters): Query<CustomerFilters>) -> laravel::Result<Page> {
    let search = filters
        .q
        .as_deref()
        .map(|term| Customer::name.contains(term) | Customer::phone.contains(term));

    let page = Customer::query()
        .filter(search)
        .order_by(Customer::name)
        .order_by(Customer::id)
        .paginate(15)
        .await?
        .with_query_string();

    let total = page.total();
    let per_page = page.per_page();
    let current_page = page.current_page();
    let mut rows: Vec<CustomerRow> = Vec::new();

    for customer in page.items() {
        let completed = || {
            Transaction::query()
                .filter(Transaction::customer_id.eq(customer.id) & Transaction::status.eq(TransactionStatus::Completed))
        };

        rows.push(CustomerRow {
            id: customer.id,
            name: customer.name.clone(),
            phone: customer.phone.clone(),
            email: customer.email.clone(),
            points: customer.points,
            debt: customer.debt,
            transactions_count: completed().count().await?,
            spent_total: completed().sum(Transaction::total).await?.unwrap_or(0),
        });
    }

    let customers = laravel::pagination::Paginator::new(rows, total, per_page, current_page).with_query_string();
    let total_customers = Customer::query().count().await?;

    Ok(inertia::render(
        "Customers/Index",
        props! {
            customers,
            totalCustomers => total_customers,
            filters => json!({ "q": filters.q }),
        },
    ))
}

pub async fn search(Query(search): Query<CustomerSearch>) -> laravel::Result<Json<serde_json::Value>> {
    let term = search.q.as_deref().map(str::trim).filter(|term| !term.is_empty());

    let customers = Customer::query()
        .filter(term.map(|term| Customer::name.contains(term) | Customer::phone.contains(term)))
        .order_by(Customer::name)
        .limit(10)
        .get()
        .await?;

    let customers: Vec<CustomerPayload> = customers.iter().map(CustomerPayload::new).collect();

    Ok(Json(json!({ "customers": customers })))
}

pub async fn store(input: ValidRequest<CustomerForm>) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    let phone = normalize_phone(&form.phone);

    ensure_phone_is_free(&phone, None).await?;

    let customer = create!(Customer {
        name: form.name.trim(),
        phone: phone.as_deref(),
        email: trimmed(&form.email).as_deref(),
        note: trimmed(&form.note).as_deref(),
    })
    .await?;

    if request.wants_json() {
        return Ok((
            StatusCode::CREATED,
            Json(json!({ "customer": CustomerPayload::new(&customer) })),
        )
            .into_response());
    }

    inertia::flash("success", "Pelanggan berhasil ditambahkan.")?;

    Ok(redirect!(show, &customer).into_response())
}

pub async fn show(customer: Customer) -> laravel::Result<Page> {
    let clock = StoreClock::load().await?;
    let completed = || {
        Transaction::query()
            .filter(Transaction::customer_id.eq(customer.id) & Transaction::status.eq(TransactionStatus::Completed))
    };

    let last_at = completed()
        .order_by(Transaction::created_at.desc())
        .first()
        .await?
        .map(|transaction| clock.stamp(transaction.created_at));

    let stats = json!({
        "count": completed().count().await?,
        "total": completed().sum(Transaction::total).await?.unwrap_or(0),
        "last_at": last_at,
        "points_earned": completed().sum(Transaction::points_earned).await?.unwrap_or(0),
        "points_redeemed": completed().sum(Transaction::points_redeemed).await?.unwrap_or(0),
    });

    let debt_payments: Vec<serde_json::Value> = DebtPayment::query()
        .filter(DebtPayment::customer_id.eq(customer.id))
        .with(DebtPayment::user)
        .order_by(DebtPayment::id.desc())
        .limit(20)
        .get()
        .await?
        .iter()
        .map(|payment| {
            json!({
                "id": payment.id,
                "created_at": clock.stamp(payment.created_at),
                "method_label": payment.method.label(),
                "amount": payment.amount,
                "debt_after": payment.debt_after,
                "cashier": payment.user.name,
                "note": payment.note,
            })
        })
        .collect();

    let transactions = Transaction::query()
        .filter(Transaction::branch_id.eq(Branch::current_id()))
        .filter(Transaction::customer_id.eq(customer.id))
        .with(Transaction::user)
        .order_by(Transaction::created_at.desc())
        .order_by(Transaction::id.desc())
        .paginate(15)
        .await?
        .with_query_string()
        .map(|transaction| {
            json!({
                "id": transaction.id,
                "receipt_no": transaction.receipt_no,
                "created_at": clock.stamp(transaction.created_at),
                "cashier": transaction.user.name,
                "total": transaction.total,
                "status": transaction.status,
                "payment_method": transaction.payment_method,
                "order_label": transaction.order_label(),
            })
        });

    Ok(inertia::render(
        "Customers/Show",
        props! { customer, stats, transactions, debtPayments => debt_payments },
    ))
}

pub async fn edit(customer: Customer) -> laravel::Result<Page> {
    Ok(inertia::render("Customers/Edit", props! { customer }))
}

pub async fn update(customer: Customer, Valid(form): Valid<CustomerForm>) -> laravel::Result<Redirect> {
    let phone = normalize_phone(&form.phone);

    ensure_phone_is_free(&phone, Some(customer.id)).await?;

    update!(Customer::query().filter(Customer::id.eq(customer.id)) {
        name: form.name.trim(),
        phone: phone.clone(),
        email: trimmed(&form.email),
        note: trimmed(&form.note),
    })
    .await?;

    inertia::flash("success", "Data pelanggan berhasil diperbarui.")?;

    Ok(redirect!(show, &customer))
}

pub async fn destroy(customer: Customer) -> laravel::Result<Redirect> {
    if customer.debt > 0 {
        inertia::flash(
            "error",
            format!(
                "{} masih punya kasbon {}. Lunasi dulu sebelum dihapus.",
                customer.name,
                money::rupiah(customer.debt)
            ),
        )?;

        return Ok(redirect!(show, &customer));
    }

    let name = customer.name.clone();
    customer.delete().await?;

    inertia::flash("success", format!("Pelanggan {name} berhasil dihapus."))?;

    Ok(redirect!(index))
}

/// Keeps only digits and a leading plus sign, like the way staff type phone numbers.
fn normalize_phone(phone: &Option<String>) -> Option<String> {
    let cleaned: String = phone
        .as_deref()
        .unwrap_or_default()
        .chars()
        .filter(|character| character.is_ascii_digit() || *character == '+')
        .collect();

    if cleaned.is_empty() || cleaned == "+" {
        None
    } else {
        Some(cleaned)
    }
}

async fn ensure_phone_is_free(phone: &Option<String>, ignore_id: Option<u64>) -> laravel::Result<()> {
    let Some(phone) = phone else {
        return Ok(());
    };

    let mut query = Customer::query().filter(Customer::phone.eq(phone));

    if let Some(id) = ignore_id {
        query = query.filter(Customer::id.ne(id));
    }

    if query.first().await?.is_some() {
        laravel::validation::invalid!(phone => "No. HP ini sudah terdaftar untuk pelanggan lain.");
    }

    Ok(())
}

fn trimmed(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}
