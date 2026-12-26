use laravel::db;
use laravel::model::{create, update};
use laravel::validation::invalid;

use crate::models::{
    Branch, Customer, DebtPayment, PaymentMethod, Transaction, TransactionPayment, TransactionReturn, User,
};
use crate::support::money;

/// The part of a sale that was put on the customer's tab.
pub async fn credit_of(transaction_id: u64) -> laravel::Result<i64> {
    Ok(TransactionPayment::query()
        .filter(
            TransactionPayment::transaction_id.eq(transaction_id)
                & TransactionPayment::method.eq(PaymentMethod::Credit),
        )
        .sum(TransactionPayment::amount)
        .await?
        .unwrap_or(0))
}

/// Records a payment towards a customer's debt.
pub async fn pay(
    customer: &Customer,
    amount: i64,
    method: PaymentMethod,
    note: Option<String>,
    cashier: &User,
) -> laravel::Result<DebtPayment> {
    db::transaction(async |_| {
        let customer = lock(customer.id).await?;

        let Some(customer) = customer else {
            invalid!(amount => "Pelanggan tidak ditemukan.");
        };

        if amount > customer.debt {
            invalid!(amount => format!("Pembayaran melebihi sisa kasbon ({}).", money::rupiah(customer.debt)));
        }

        let debt_after = customer.debt - amount;
        set_debt(customer.id, debt_after).await?;

        create!(DebtPayment {
            branch_id: Branch::current_id(),
            customer_id: Some(customer.id),
            user_id: cashier.id,
            method,
            amount,
            debt_after,
            note: note.clone(),
        })
        .await
    })
    .await
}

/// Takes a refund off the customer's tab first and returns how much of it was covered that way;
/// the rest is handed back in money.
pub async fn reduce_for_return(sale: &Transaction, refund: i64) -> laravel::Result<i64> {
    let credit = credit_of(sale.id).await?;

    if credit == 0 {
        return Ok(0);
    }

    let already_reduced = TransactionReturn::query()
        .filter(TransactionReturn::transaction_id.eq(sale.id))
        .sum(TransactionReturn::debt_reduction)
        .await?
        .unwrap_or(0);

    let Some(customer) = lock_customer_of(sale).await? else {
        return Ok(0);
    };

    let reduction = refund.min(credit - already_reduced).min(customer.debt).max(0);
    set_debt(customer.id, customer.debt - reduction).await?;

    Ok(reduction)
}

/// Removes a voided sale from the customer's tab. Returns false when the tab was already paid
/// down past it, because money would have to be handed back.
pub async fn cancel(sale: &Transaction) -> laravel::Result<bool> {
    let credit = credit_of(sale.id).await?;

    if credit == 0 {
        return Ok(true);
    }

    match lock_customer_of(sale).await? {
        Some(customer) if customer.debt >= credit => {
            set_debt(customer.id, customer.debt - credit).await?;

            Ok(true)
        }
        _ => Ok(false),
    }
}

async fn lock_customer_of(sale: &Transaction) -> laravel::Result<Option<Customer>> {
    match sale.customer_id {
        Some(id) => lock(id).await,
        None => Ok(None),
    }
}

async fn lock(customer_id: u64) -> laravel::Result<Option<Customer>> {
    Customer::query()
        .filter(Customer::id.eq(customer_id))
        .lock_for_update()
        .first()
        .await
}

async fn set_debt(customer_id: u64, debt: i64) -> laravel::Result<()> {
    update!(Customer::query().filter(Customer::id.eq(customer_id)) { debt: debt }).await?;

    Ok(())
}
