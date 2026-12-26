use laravel::db::{self, col};
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::models::{Branch, User};

/// The session key holding the branch an admin is working in.
pub const CHOSEN_BRANCH: &str = "branch_id";

/// Route parameters whose record belongs to one branch, with their tables.
const OWNED: [(&str, &str); 9] = [
    ("transaction", "transactions"),
    ("open_bill", "open_bills"),
    ("kitchen_ticket", "kitchen_tickets"),
    ("dining_table", "dining_tables"),
    ("table_reservation", "table_reservations"),
    ("product_batch", "product_batches"),
    ("purchase", "purchases"),
    ("expense", "expenses"),
    ("cashier_shift", "cashier_shifts"),
];

/// Cashiers work in their own branch; admins in the one they last switched to.
#[middleware]
pub async fn use_branch(request: Request, next: Next) -> laravel::Result<Response> {
    if let Some(user) = request.user::<User>().await? {
        let chosen: Option<u64> = request
            .session()
            .ok()
            .and_then(|session| session.get(CHOSEN_BRANCH))
            .filter(|_| user.is_admin());
        let branch = match chosen {
            Some(id) => {
                Branch::query()
                    .filter(Branch::id.eq(id) & Branch::active())
                    .exists()
                    .await?
            }
            None => false,
        };

        Branch::enter(if branch {
            chosen.unwrap_or(user.branch_id)
        } else {
            user.branch_id
        });
    }

    Ok(next.run(request).await)
}

/// Hides records of other branches, so an action never lands on the wrong branch's stock or cash.
#[middleware]
pub async fn same_branch(request: Request, next: Next) -> laravel::Result<Response> {
    for (parameter, table) in OWNED {
        let Some(id) = request.route(parameter).and_then(|id| id.parse::<u64>().ok()) else {
            continue;
        };
        let here = db::table(table)
            .filter(col("id").eq(id) & col("branch_id").eq(Branch::current_id()))
            .exists()
            .await?;

        if !here {
            laravel::abort!(404, "Data ini tidak ada di cabang yang sedang dibuka.");
        }
    }

    Ok(next.run(request).await)
}
