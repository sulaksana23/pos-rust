use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Branch, Setting, User};
use crate::support::clock::StoreClock;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;

        let branch = Branch::current().await?;
        let branches: Vec<_> = if user.is_some() {
            Branch::query()
                .filter(Branch::active())
                .order_by(Branch::id)
                .get()
                .await?
                .iter()
                .map(|branch| json!({ "id": branch.id, "name": branch.name }))
                .collect()
        } else {
            Vec::new()
        };

        Ok(props! {
            version => env!("CARGO_PKG_VERSION"),
            today => StoreClock::load().await?.today().to_string(),
            branch => json!({ "id": branch.id, "name": branch.name }),
            branches,
            storeName => Setting::store_name().await?,
            name => laravel::config().app.name.clone(),
            auth => json!({
                "user": user.map(|user| json!({
                    "id": user.id,
                    "name": user.name,
                    "email": user.email,
                    "role": user.role,
                    "is_admin": user.is_admin(),
                })),
            }),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
