use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::actions::reports::csv_field;
use crate::actions::{product_import, stock};
use crate::models::{Product, User};
use crate::support::clock::StoreClock;
use crate::support::csv;

#[laravel::input]
#[validate(authenticated)]
pub struct ProductImportForm {
    #[validate(required, extensions("csv", "txt"), max_kilobytes(2048))]
    pub file: UploadedFile,
}

pub async fn create() -> laravel::Result<Page> {
    let count = Product::query().count().await?;

    Ok(inertia::render("Products/Import", props! { count }))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<ProductImportForm>,
) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();
    let text = csv::decode(&form.file.bytes().await?);
    let imported = product_import::import(&text, &user, &request.ip().to_string()).await?;

    inertia::flash(
        "success",
        format!(
            "Impor selesai: {} produk baru, {} diperbarui.",
            imported.created, imported.updated
        ),
    )?;

    Ok(Redirect::to("/products"))
}

/// The whole catalogue in the shape the import reads. Semicolons, because that is what Excel
/// with Indonesian settings splits into columns.
pub async fn export() -> laravel::Result<Response> {
    let clock = StoreClock::load().await?;
    let levels = stock::levels().await?;
    let mut csv = format!("\u{feff}{}\n", product_import::COLUMNS.join(";"));

    for product in Product::query().order_by(Product::name).get().await? {
        let optional = |number: Option<i64>| number.map(|number| number.to_string()).unwrap_or_default();
        let row = [
            product.sku.clone(),
            product.name.clone(),
            product.category.clone().unwrap_or_default(),
            product.barcode.clone().unwrap_or_default(),
            product.price.to_string(),
            product.cost.to_string(),
            optional(product.wholesale_min_qty),
            optional(product.wholesale_price),
            levels.of(&product).to_string(),
            product.stock_alert.to_string(),
        ];
        csv.push_str(&row.map(|field| csv_field(&field)).join(";"));
        csv.push('\n');
    }

    let filename = format!("produk-{}.csv", clock.now().format("%Y%m%d-%H%M%S"));

    Ok(csv.with_headers([
        ("content-type", "text/csv; charset=UTF-8".to_owned()),
        ("content-disposition", format!("attachment; filename=\"{filename}\"")),
    ]))
}
