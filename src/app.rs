use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::http::middleware::{HandleInertiaRequests, use_branch};
use crate::models::User;
use crate::routes;
use crate::support::money;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(use_branch);
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
        .with_views(|views, _| {
            views.minijinja(|environment| {
                environment.add_filter("rupiah", money::rupiah);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
