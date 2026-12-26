use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::reports::csv_line;
use crate::actions::{expiry, stock};
use crate::models::{Branch, Product, StockAdjustment, StockAdjustmentReason, User};
use crate::support::clock::StoreClock;

#[laravel::query]
pub struct StockAdjustmentFilters {
    #[validate(max_length(64))]
    pub q: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StockAdjustmentForm {
    #[validate(required, exists(Product::id))]
    pub product_id: u64,
    #[validate(required, one_of(["add", "subtract", "set"]))]
    pub mode: String,
    #[validate(required, min_value(0), max_value(1_000_000))]
    pub qty: i64,
    #[validate(required)]
    pub reason: StockAdjustmentReason,
    #[validate(max_length(255))]
    pub note: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StockImportForm {
    #[validate(required, extensions("csv", "txt"), max_kilobytes(2048))]
    pub file: UploadedFile,
}

impl StockAdjustmentForm {
    fn cleaned_note(&self) -> Option<String> {
        self.note
            .as_deref()
            .map(str::trim)
            .filter(|note| !note.is_empty())
            .map(str::to_owned)
    }
}

fn reasons() -> Vec<Value> {
    StockAdjustmentReason::CHOICES
        .into_iter()
        .map(|reason| json!({ "value": reason, "label": reason.label() }))
        .collect()
}

/// Stock adjustment history with a search box on product name or SKU.
pub async fn index(Query(filters): Query<StockAdjustmentFilters>) -> laravel::Result<Page> {
    let clock = StoreClock::load().await?;
    let search = filters
        .q
        .as_deref()
        .map(str::trim)
        .filter(|term| !term.is_empty())
        .map(str::to_owned);

    let query = || {
        let mut query = StockAdjustment::query().filter(StockAdjustment::branch_id.eq(Branch::current_id()));

        if let Some(term) = search.clone() {
            query = query.filter(
                StockAdjustment::product_id.is_in(
                    Product::query()
                        .filter(Product::name.contains(&term) | Product::sku.contains(&term))
                        .select_column(Product::id),
                ),
            );
        }

        query
    };

    let summary = json!({
        "count": query().count().await?,
        "in": query()
            .filter(StockAdjustment::qty_change.gt(0))
            .sum(StockAdjustment::qty_change)
            .await?
            .unwrap_or(0),
        "out": query()
            .filter(StockAdjustment::qty_change.lt(0))
            .sum::<i64>(StockAdjustment::qty_change)
            .await?
            .unwrap_or(0)
            .abs(),
    });

    let adjustments = query()
        .with((StockAdjustment::product, StockAdjustment::user))
        .order_by(StockAdjustment::created_at.desc())
        .order_by(StockAdjustment::id.desc())
        .paginate(15)
        .await?
        .with_query_string()
        .map(|adjustment| {
            json!({
                "id": adjustment.id,
                "created_at": clock.stamp(adjustment.created_at),
                "product_name": adjustment.product.name,
                "product_sku": adjustment.product.sku,
                "qty_before": adjustment.qty_before,
                "qty_change": adjustment.qty_change,
                "qty_after": adjustment.qty_after,
                "reason": adjustment.reason,
                "reason_label": adjustment.reason_label(),
                "note": adjustment.note,
                "user": adjustment.user.name,
            })
        });

    Ok(inertia::render(
        "StockAdjustments/Index",
        props! {
            adjustments,
            summary,
            q => search,
        },
    ))
}

pub async fn create() -> laravel::Result<Page> {
    let levels = stock::levels().await?;
    let products: Vec<Value> = Product::query()
        .order_by(Product::name)
        .get()
        .await?
        .iter()
        .map(|product| {
            json!({
                "id": product.id,
                "sku": product.sku,
                "name": product.name,
                "stock": levels.of(product),
            })
        })
        .collect();

    Ok(inertia::render(
        "StockAdjustments/Create",
        props! {
            products,
            reasons => reasons(),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StockAdjustmentForm>,
) -> laravel::Result<Redirect> {
    let note = form.cleaned_note();
    let qty = form.qty;
    let mode = form.mode.clone();

    let problem: Option<String> = laravel::db::transaction(async |_| {
        let product = Product::query()
            .filter(Product::id.eq(form.product_id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        let before = stock::here(&product).await?;

        let after = match mode.as_str() {
            "add" => before + qty,
            "subtract" => before - qty,
            "set" => qty,
            other => {
                return Err(laravel::Error::msg(format!(
                    "Mode penyesuaian stok tidak dikenal: {other}"
                )));
            }
        };

        if mode == "subtract" && qty > before {
            return Ok(Some(format!("Jumlah pengurangan melebihi stok saat ini ({before}).")));
        }

        if after == before {
            return Ok(Some(
                "Tidak ada perubahan stok. Isi jumlah yang berbeda dari stok sekarang.".to_owned(),
            ));
        }

        if after > before {
            expiry::settle(&product).await?;
        }

        stock::change(product.id, after - before).await?;

        create!(StockAdjustment {
            branch_id: Branch::current_id(),
            product_id: product.id,
            user_id: user.id,
            qty_before: before,
            qty_change: after - before,
            qty_after: after,
            reason: form.reason,
            note: note.as_deref(),
        })
        .await?;

        Ok(None)
    })
    .await?;

    if let Some(problem) = problem {
        invalid!(qty => problem);
    }

    inertia::flash("success", "Stok produk berhasil disesuaikan.")?;

    Ok(Redirect::to("/stock-adjustments"))
}

/// Products and their stock as a CSV template for the bulk import.
pub async fn export() -> laravel::Result<Response> {
    let clock = StoreClock::load().await?;
    let products = Product::query().order_by(Product::name).get().await?;

    let levels = stock::levels().await?;
    let mut csv = String::from('\u{feff}');
    csv.push_str("sku,nama,stok,stok_minimum\n");

    for product in products {
        let row = csv_line(&[
            product.sku.clone(),
            product.name.clone(),
            levels.of(&product).to_string(),
            product.stock_alert.to_string(),
        ]);
        csv.push_str(&row);
        csv.push('\n');
    }

    let filename = format!("stok-produk-{}.csv", clock.now().format("%Y%m%d-%H%M%S"));

    Ok(csv.with_headers([
        ("content-type", "text/csv; charset=UTF-8".to_owned()),
        ("content-disposition", format!("attachment; filename=\"{filename}\"")),
    ]))
}

/// Splits one CSV line into trimmed fields, honouring double quotes like PHP's fgetcsv.
fn csv_fields(line: &str) -> Vec<String> {
    let mut fields: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();

    while let Some(character) = chars.next() {
        if quoted {
            if character == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    current.push('"');
                } else {
                    quoted = false;
                }
            } else {
                current.push(character);
            }
        } else if character == '"' {
            quoted = true;
        } else if character == ',' {
            fields.push(current.trim().to_owned());
            current = String::new();
        } else {
            current.push(character);
        }
    }

    fields.push(current.trim().to_owned());
    fields
}

/// Bulk stock import from a CSV with `sku` and `stok` columns. Every row is checked
/// before anything is written, so one bad row leaves all stock untouched.
pub async fn import(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StockImportForm>,
) -> laravel::Result<Redirect> {
    let bytes = form.file.bytes().await?;
    let text = String::from_utf8_lossy(&bytes).to_string();
    let mut lines = text.lines();

    let Some(header_line) = lines.next() else {
        invalid!(file => "File CSV kosong.");
    };

    let header_line = header_line.trim_start_matches('\u{feff}');
    let header: Vec<String> = csv_fields(header_line)
        .into_iter()
        .map(|column| column.to_lowercase())
        .collect();
    let sku_index = header.iter().position(|column| column == "sku");
    let stock_index = header.iter().position(|column| column == "stok");

    let (Some(sku_index), Some(stock_index)) = (sku_index, stock_index) else {
        invalid!(file => "Header CSV harus berisi kolom sku dan stok.");
    };

    let mut rows: Vec<(usize, String, i64)> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut line_number = 1;

    for line in lines {
        line_number += 1;

        if line.trim().is_empty() {
            continue;
        }

        let data = csv_fields(line);
        let sku = data.get(sku_index).cloned().unwrap_or_default();
        let stock_raw = data.get(stock_index).cloned().unwrap_or_default();

        if sku.is_empty() && stock_raw.is_empty() {
            continue;
        }

        if sku.is_empty() {
            errors.push(format!("Baris {line_number}: SKU kosong."));
            continue;
        }

        if rows.iter().any(|(_, existing, _)| *existing == sku) {
            errors.push(format!("Baris {line_number}: SKU {sku} duplikat di file."));
            continue;
        }

        let parsed = stock_raw.parse::<i64>().ok().filter(|value| {
            *value >= 0 && *value <= 1_000_000 && stock_raw.chars().all(|character| character.is_ascii_digit())
        });

        let Some(stock) = parsed else {
            errors.push(format!(
                "Baris {line_number}: stok {sku} harus bilangan bulat 0–1.000.000."
            ));
            continue;
        };

        rows.push((line_number, sku, stock));
    }

    if !errors.is_empty() {
        invalid!(file => errors.iter().take(5).cloned().collect::<Vec<_>>().join(" "));
    }

    if rows.is_empty() {
        invalid!(file => "File CSV tidak berisi data produk.");
    }

    let skus: Vec<String> = rows.iter().map(|(_, sku, _)| sku.clone()).collect();
    let products = Product::query()
        .filter(Product::sku.is_in(&skus))
        .order_by(Product::id)
        .get()
        .await?;

    for (line, sku, _) in &rows {
        if !products.iter().any(|product| &product.sku == sku) {
            errors.push(format!("Baris {line}: SKU {sku} tidak ditemukan."));
        }
    }

    if !errors.is_empty() {
        invalid!(file => errors.iter().take(5).cloned().collect::<Vec<_>>().join(" "));
    }

    let (updated, skipped): (i64, i64) = laravel::db::transaction(async |_| {
        let locked = Product::query()
            .filter(Product::sku.is_in(&skus))
            .order_by(Product::id)
            .lock_for_update()
            .get()
            .await?;
        let mut updated = 0i64;
        let mut skipped = 0i64;

        for (line, sku, after) in &rows {
            let Some(product) = locked.iter().find(|product| &product.sku == sku) else {
                continue;
            };
            let before = stock::here(product).await?;

            if *after == before {
                skipped += 1;
                continue;
            }

            if *after > before {
                expiry::settle(product).await?;
            }

            stock::change(product.id, *after - before).await?;

            create!(StockAdjustment {
                branch_id: Branch::current_id(),
                product_id: product.id,
                user_id: user.id,
                qty_before: before,
                qty_change: *after - before,
                qty_after: *after,
                reason: StockAdjustmentReason::Import,
                note: Some(format!("Impor stok massal (baris {line})")),
            })
            .await?;

            updated += 1;
        }

        Ok((updated, skipped))
    })
    .await?;

    inertia::flash(
        "success",
        format!("Impor stok selesai: {updated} produk diperbarui, {skipped} tidak berubah."),
    )?;

    Ok(Redirect::to("/stock-adjustments"))
}
