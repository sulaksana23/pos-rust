use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::prelude::*;
use laravel::routing::resource;

use crate::http::handlers::{
    activity_logs, backups, branches, cash_closings, categories, customers, dashboard, debts, expenses, home, kasir,
    kitchen, login, logout, modifier_groups, open_bills, product_batches, product_imports, products, purchases,
    register, reports, reservations, self_order, settings, shifts, stock_adjustments, stock_transfers, suppliers,
    tables, transactions, users, vouchers,
};
use crate::http::middleware::{ensure_active, ensure_admin, same_branch, throttle_self_order};

pub fn routes(route: &mut Router) {
    route.get("/", home::show);

    // Printable QR per table: opened without signing in so staff can show or print it quickly.
    route.get("/tables/{dining_table}/qr", tables::qr_page);

    route.get("/order/{token}", self_order::show);
    route.get("/order/{token}/status", self_order::status);
    route
        .post("/order/{token}", self_order::store)
        .middleware(throttle_self_order);
    route
        .post("/order/{token}/cancel", self_order::cancel)
        .middleware(throttle_self_order);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", login::create);
        route.post("/login", login::store);
        route.get("/register", register::create);
        route.post("/register", register::store);
    });

    route.post("/logout", logout::store);

    route
        .middleware((Authenticate, ensure_active, same_branch))
        .group(|route| {
            route.get("/dashboard", dashboard::show);
            route.get("/kasir", kasir::index);
            route.post("/kasir", kasir::store);

            resource!(transactions::{index, show});
            resource!(transactions::receipt).single();
            resource!(products::{index});

            route.get("/vouchers/check", vouchers::check);
            route.get("/customers/search", customers::search);
            route.get("/customers", customers::index);
            route.post("/customers", customers::store);
            route.get("/customers/{customer}", customers::show);
            route.get("/debts", debts::index);
            route.post("/customers/{customer}/debt-payments", debts::store);

            route.get("/stock-transfers", stock_transfers::index);
            route.post("/stock-transfers/{stock_transfer}/receive", stock_transfers::receive);
            route.get("/shifts", shifts::index);
            route.post("/shifts", shifts::store);
            route.get("/shifts/{cashier_shift}", shifts::show);
            route.post("/shifts/{cashier_shift}/movements", shifts::store_movement);
            route.post("/shifts/{cashier_shift}/close", shifts::close);

            route.get("/reservations", reservations::index);
            route.post("/reservations", reservations::store);
            route.put("/reservations/{table_reservation}", reservations::update);
            route.post("/reservations/{table_reservation}/seat", reservations::seat);
            route.post("/reservations/{table_reservation}/complete", reservations::complete);
            route.post("/reservations/{table_reservation}/cancel", reservations::cancel);

            route.get("/kitchen", kitchen::index);
            route.get("/kitchen/feed", kitchen::feed);
            route.patch("/kitchen/{kitchen_ticket}/status", kitchen::update_status);
            route.get("/kitchen/{kitchen_ticket}/print", kitchen::print_ticket);
            route.post("/kitchen/{kitchen_ticket}/print-thermal", kitchen::print_thermal);
            route.post("/transactions/{transaction}/print-thermal", transactions::print_thermal);

            route.post("/open-bills", open_bills::store);
            route.patch("/open-bills/{open_bill}/move", open_bills::move_bill);
            route.post("/open-bills/{open_bill}/merge", open_bills::merge);
            route.post("/open-bills/{open_bill}/split", open_bills::split);
            route.delete("/open-bills/{open_bill}", open_bills::destroy);

            route.middleware(ensure_admin).group(|route| {
                resource!(categories::{index, store, update, destroy});
                route.get("/products/labels", products::labels);
                route.get("/products/import", product_imports::create);
                route.post("/products/import", product_imports::store);
                route.get("/products/export", product_imports::export);
                resource!(products::{create, store, edit, update, destroy});
                resource!(customers::{edit, update, destroy});
                resource!(vouchers::{index, store, edit, update, destroy});
                resource!(modifier_groups::{index, create, store, edit, update, destroy});
                route.get("/tables", tables::index);
                route.post("/tables", tables::store);
                route.put("/tables/{dining_table}", tables::update);
                route.delete("/tables/{dining_table}", tables::destroy);
                route.post("/transactions/{transaction}/void", transactions::void);
                route.post("/transactions/{transaction}/returns", transactions::store_return);
                route.post("/transactions/{transaction}/exchange", transactions::exchange);
                route.get("/reports", reports::index);
                route.get("/reports/export", reports::export);
                route.get("/reports/cash-flow", reports::cash_flow);
                route.get("/cash-closings", cash_closings::index);
                route.post("/cash-closings", cash_closings::store);
                resource!(expenses::{index, create, store, edit, update, destroy});

                resource!(suppliers::{index, store, update, destroy});
                resource!(users::{index, create, store, edit, update, destroy});
                route.get("/settings", settings::edit);
                route.put("/settings", settings::update);
                route.get("/stock-adjustments", stock_adjustments::index);
                route.get("/stock-adjustments/create", stock_adjustments::create);
                route.post("/stock-adjustments", stock_adjustments::store);
                route.get("/stock-adjustments/export", stock_adjustments::export);
                route.post("/stock-adjustments/import", stock_adjustments::import);
                route.get("/branches", branches::index);
                route.post("/branches", branches::store);
                route.put("/branches/{branch}", branches::update);
                route.post("/branches/{branch}/switch", branches::switch);
                route.post("/stock-transfers/{stock_transfer}/cancel", stock_transfers::cancel);
                route.post("/stock-transfers", stock_transfers::store);
                route.get("/expiry", product_batches::index);
                route.post("/expiry", product_batches::store);
                route.post("/expiry/{product_batch}/discard", product_batches::discard);
                route.delete("/expiry/{product_batch}", product_batches::destroy);
                route.get("/backups", backups::index);
                route.post("/backups", backups::store);
                route.get("/backups/{name}", backups::download);
                route.get("/activity-logs", activity_logs::index);
                resource!(purchases::{index, create, store, show});
                route.post("/purchases/{purchase}/receive", purchases::receive);
                route.post("/purchases/{purchase}/cancel", purchases::cancel);
                route.post("/purchases/{purchase}/payments", purchases::store_payment);
            });
        });

    route.fallback(async || laravel::abort(404));
}
