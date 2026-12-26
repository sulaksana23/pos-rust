use laravel::prelude::*;
use laravel::view::View;
use serde_json::json;

use crate::models::{Branch, PaymentMethod, Setting, Transaction, TransactionPolicy, User};
use crate::support::clock::StoreClock;

/// The printable 80mm receipt.
pub async fn show(Authenticated(user): Authenticated<User>, mut transaction: Transaction) -> laravel::Result<View> {
    let clock = StoreClock::load().await?;
    user.authorize(TransactionPolicy::view, &transaction).await?;

    transaction
        .load((
            Transaction::user,
            Transaction::items,
            Transaction::payments,
            Transaction::customer,
        ))
        .await?;

    let payments: Vec<_> = transaction
        .payments
        .iter()
        .map(|payment| json!({ "label": payment.method.label(), "amount": payment.amount }))
        .collect();

    let items: Vec<_> = transaction
        .items
        .iter()
        .map(|item| {
            json!({
                "product_name": item.product_name,
                "qty": item.qty,
                "price": item.price,
                "subtotal": item.subtotal,
                "discount": item.discount,
                "net_subtotal": item.net_subtotal(),
                "note": item.note,
                "modifiers": item.modifier_summary(),
            })
        })
        .collect();

    Ok(view(
        "transactions.receipt",
        data! {
            store_name => Setting::store_name().await?,
            branch => if Branch::has_several().await? { Some(Branch::current().await?.name) } else { None },
            transaction => &transaction,
            date => clock.stamp(transaction.created_at),
            cashier => &transaction.user.name,
            payment_method_label => transaction.payment_method.label(),
            is_credit => transaction.payment_method == PaymentMethod::Credit,
            is_cash => transaction.payment_method == PaymentMethod::Cash,
            tax_rate => tax_rate_label(&transaction),
            payments,
            items,
            order_label => transaction.order_label(),
            order_note => transaction.order_note.clone().filter(|note| !note.is_empty()),
            customer_name => transaction.customer_name.clone().filter(|name| !name.is_empty()),
            member => transaction.customer.as_ref().map(|customer| json!({
                "name": customer.name,
                "phone": customer.phone,
                "points": customer.points,
                "debt": customer.debt,
            })),
            show_url => route!(super::show, &transaction)?,
            printer_enabled => Setting::printer_enabled().await?,
            print_url => route!(super::print_thermal, &transaction)?,
        },
    ))
}

/// The tax rate written the Indonesian way without trailing zeros, like "11" or "2,5".
fn tax_rate_label(transaction: &Transaction) -> String {
    transaction.tax_rate.normalized().to_string().replace('.', ",")
}
