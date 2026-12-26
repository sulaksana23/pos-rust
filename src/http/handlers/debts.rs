use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::actions::debts;
use crate::models::{ActivityLog, Customer, DebtPayment, PaymentMethod, User};
use crate::support::clock::StoreClock;
use crate::support::money;

#[laravel::input]
#[validate(authenticated)]
pub struct DebtPaymentForm {
    #[validate(required, min_value(1), max_value(1_000_000_000))]
    pub amount: i64,
    #[validate(required, one_of([PaymentMethod::Cash, PaymentMethod::Qris, PaymentMethod::Transfer, PaymentMethod::Card]))]
    pub method: PaymentMethod,
    #[validate(max_length(255))]
    pub note: Option<String>,
}

/// Customers who still owe the shop, biggest debt first.
pub async fn index() -> laravel::Result<Page> {
    let clock = StoreClock::load().await?;
    let owing = || Customer::query().filter(Customer::debt.gt(0));

    let customers = owing()
        .order_by(Customer::debt.desc())
        .order_by(Customer::name)
        .paginate(15)
        .await?
        .with_query_string()
        .map(|customer| {
            json!({
                "id": customer.id,
                "name": customer.name,
                "phone": customer.phone,
                "debt": customer.debt,
            })
        });

    let recent: Vec<Value> = DebtPayment::query()
        .with((DebtPayment::customer, DebtPayment::user))
        .order_by(DebtPayment::id.desc())
        .limit(10)
        .get()
        .await?
        .iter()
        .map(|payment| {
            json!({
                "id": payment.id,
                "created_at": clock.stamp(payment.created_at),
                "customer": payment.customer.as_ref().map(|customer| customer.name.clone()),
                "method_label": payment.method.label(),
                "amount": payment.amount,
                "cashier": payment.user.name,
            })
        })
        .collect();

    Ok(inertia::render(
        "Debts/Index",
        props! {
            customers,
            recent,
            totalDebt => owing().sum(Customer::debt).await?.unwrap_or(0),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    customer: Customer,
    input: ValidRequest<DebtPaymentForm>,
) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();
    let note = form
        .note
        .map(|note| note.trim().to_owned())
        .filter(|note| !note.is_empty());

    let payment = debts::pay(&customer, form.amount, form.method, note, &user).await?;
    let ip = request.ip().to_string();

    ActivityLog::record(
        Some(user.id),
        Some(&ip),
        "debt.payment",
        format!("Bayar kasbon {} {}", customer.name, money::rupiah(payment.amount)),
        Some(("customers", customer.id)),
        Some(json!({ "amount": payment.amount, "debt_after": payment.debt_after })),
    )
    .await?;

    let message = if payment.debt_after == 0 {
        format!("Kasbon {} sudah lunas.", customer.name)
    } else {
        format!(
            "Pembayaran tercatat. Sisa kasbon {}: {}.",
            customer.name,
            money::rupiah(payment.debt_after)
        )
    };
    inertia::flash("success", message)?;

    Ok(Redirect::to(format!("/customers/{}", customer.id)))
}
