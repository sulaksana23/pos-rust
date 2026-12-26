use std::collections::{HashMap, HashSet};

use laravel::db;
use laravel::model::{create, update};
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::stock;
use crate::models::{ActivityLog, Branch, Category, Product, User};
use crate::support::csv;

pub const COLUMNS: [&str; 10] = [
    "sku",
    "nama",
    "kategori",
    "barcode",
    "harga_jual",
    "harga_beli",
    "grosir_min",
    "harga_grosir",
    "stok",
    "stok_minimum",
];

const SHOWN_PROBLEMS: usize = 8;

pub struct Imported {
    pub created: usize,
    pub updated: usize,
}

/// What a row turns a product into, after its empty cells kept what the product already had.
struct Entry {
    existing: Option<Product>,
    sku: String,
    name: String,
    category: Option<String>,
    barcode: Option<String>,
    price: i64,
    cost: i64,
    wholesale_min_qty: Option<i64>,
    wholesale_price: Option<i64>,
    stock: i64,
    stock_alert: i64,
}

struct Row<'a> {
    columns: &'a HashMap<String, usize>,
    cells: Vec<String>,
}

impl Row<'_> {
    fn text(&self, column: &str) -> Option<&str> {
        self.columns
            .get(column)
            .and_then(|index| self.cells.get(*index))
            .map(String::as_str)
            .filter(|cell| !cell.is_empty())
    }

    fn number(&self, column: &str, max: i64) -> Result<Option<i64>, String> {
        let Some(cell) = self.text(column) else {
            return Ok(None);
        };

        csv::whole_number(cell)
            .filter(|number| *number <= max)
            .map(Some)
            .ok_or_else(|| format!("{column} \"{cell}\" harus angka bulat, misalnya 15000."))
    }
}

/// Adds new products and updates known ones, matched by SKU. Every row is checked before
/// anything is written, so one bad row leaves the catalogue untouched.
pub async fn import(text: &str, user: &User, ip: &str) -> laravel::Result<Imported> {
    let mut lines = text.lines();
    let Some(header) = lines.next().filter(|line| !line.trim().is_empty()) else {
        invalid!(file => "File CSV kosong.");
    };
    let separator = csv::separator(header);
    let columns: HashMap<String, usize> = csv::header(header, separator)
        .into_iter()
        .enumerate()
        .map(|(index, column)| (column, index))
        .collect();

    if !columns.contains_key("sku") {
        invalid!(file => "Baris pertama harus berisi nama kolom, dan kolom sku wajib ada.");
    }

    let rows: Vec<(usize, Row)> = lines
        .enumerate()
        .map(|(index, line)| (index + 2, csv::fields(line, separator)))
        .filter(|(_, cells)| cells.iter().any(|cell| !cell.is_empty()))
        .map(|(number, cells)| {
            let columns = &columns;
            (number, Row { columns, cells })
        })
        .collect();

    if rows.is_empty() {
        invalid!(file => "File CSV tidak berisi data produk.");
    }

    db::transaction(async |_| {
        let known: HashMap<String, Product> = Product::query()
            .order_by(Product::id)
            .lock_for_update()
            .get()
            .await?
            .into_iter()
            .map(|product| (product.sku.clone(), product))
            .collect();
        let barcodes: HashMap<&str, &str> = known
            .values()
            .filter_map(|product| Some((product.barcode.as_deref()?, product.sku.as_str())))
            .collect();
        let mut skus = HashSet::new();
        let mut new_barcodes = HashSet::new();
        let mut entries = Vec::new();
        let mut problems = Vec::new();

        for (number, row) in &rows {
            let checked = row
                .text("sku")
                .map(|sku| known.get(sku))
                .map_or_else(|| Err("sku kosong.".to_owned()), |existing| entry(row, existing));
            let checked = checked.and_then(|entry| {
                if !skus.insert(entry.sku.clone()) {
                    return Err(format!("SKU {} ditulis dua kali.", entry.sku));
                }

                if let Some(barcode) = &entry.barcode {
                    let taken = barcodes.get(barcode.as_str()).is_some_and(|sku| *sku != entry.sku);

                    if taken || !new_barcodes.insert(barcode.clone()) {
                        return Err(format!("barcode {barcode} sudah dipakai produk lain."));
                    }
                }

                Ok(entry)
            });

            match checked {
                Ok(entry) => entries.push(entry),
                Err(problem) => problems.push(format!("Baris {number}: {problem}")),
            }
        }

        if !problems.is_empty() {
            let more = problems.len().saturating_sub(SHOWN_PROBLEMS);
            problems.truncate(SHOWN_PROBLEMS);

            if more > 0 {
                problems.push(format!("Dan {more} baris lain."));
            }

            invalid!(file => problems.join("\n"));
        }

        add_categories(&entries).await?;
        let mut imported = Imported { created: 0, updated: 0 };

        for entry in entries {
            if entry.existing.is_some() {
                imported.updated += 1;
            } else {
                imported.created += 1;
            }

            save(entry, user, ip).await?;
        }

        Ok(imported)
    })
    .await
}

fn entry(row: &Row, existing: Option<&Product>) -> Result<Entry, String> {
    const MAX_PRICE: i64 = 1_000_000_000;
    const MAX_QTY: i64 = 1_000_000;

    let required = |column: &str| format!("{column} wajib diisi untuk produk baru.");
    let text = |column: &str, max: usize, current: Option<&str>| match row.text(column) {
        Some(cell) if cell.chars().count() > max => Err(format!("{column} terlalu panjang (maksimal {max} huruf).")),
        cell => Ok(cell.or(current).map(str::to_owned)),
    };
    let barcode = text("barcode", 64, existing.and_then(|product| product.barcode.as_deref()))?;

    if let Some(barcode) = &barcode {
        if barcode.contains("E+") && barcode.starts_with(|first: char| first.is_ascii_digit()) {
            return Err(format!(
                "barcode {barcode} diubah oleh Excel. Atur kolom barcode sebagai Teks, lalu ketik ulang angkanya."
            ));
        }

        if !barcode.chars().all(|character| character.is_ascii_graphic()) {
            return Err("barcode hanya boleh berisi huruf, angka, dan simbol tanpa spasi.".to_owned());
        }
    }

    let price = row
        .number("harga_jual", MAX_PRICE)?
        .or(existing.map(|product| product.price))
        .ok_or_else(|| required("harga_jual"))?;
    let wholesale_min_qty = row
        .number("grosir_min", 999)?
        .or(existing.and_then(|product| product.wholesale_min_qty));
    let wholesale_price = row
        .number("harga_grosir", MAX_PRICE)?
        .or(existing.and_then(|product| product.wholesale_price));

    match (wholesale_min_qty, wholesale_price) {
        (None, None) => {}
        (Some(min_qty), Some(_)) if min_qty < 2 => return Err("grosir_min minimal 2.".to_owned()),
        (Some(_), Some(wholesale)) if wholesale >= price => {
            return Err("harga_grosir harus lebih murah dari harga_jual.".to_owned());
        }
        (Some(_), Some(_)) => {}
        _ => return Err("grosir_min dan harga_grosir harus diisi keduanya.".to_owned()),
    }

    Ok(Entry {
        sku: text("sku", 32, None)?.unwrap_or_default(),
        name: text("nama", 255, existing.map(|product| product.name.as_str()))?.ok_or_else(|| required("nama"))?,
        category: text("kategori", 64, existing.and_then(|product| product.category.as_deref()))?,
        barcode,
        price,
        cost: row
            .number("harga_beli", MAX_PRICE)?
            .or(existing.map(|product| product.cost))
            .unwrap_or(0),
        wholesale_min_qty,
        wholesale_price,
        // Stock of a known product only changes through a stock adjustment, which records why.
        stock: match existing {
            Some(_) => 0,
            None => row.number("stok", MAX_QTY)?.unwrap_or(0),
        },
        stock_alert: row
            .number("stok_minimum", MAX_QTY)?
            .or(existing.map(|product| product.stock_alert))
            .unwrap_or(5),
        existing: existing.cloned(),
    })
}

async fn add_categories(entries: &[Entry]) -> laravel::Result<()> {
    let mut known: HashSet<String> = Category::query().pluck(Category::name).await?.into_iter().collect();

    for name in entries.iter().filter_map(|entry| entry.category.as_ref()) {
        if known.insert(name.clone()) {
            create!(Category { name }).await?;
        }
    }

    Ok(())
}

async fn save(entry: Entry, user: &User, ip: &str) -> laravel::Result<()> {
    let Some(mut product) = entry.existing else {
        let product = create!(Product {
            sku: entry.sku,
            name: entry.name,
            category: entry.category,
            barcode: entry.barcode,
            price: entry.price,
            cost: entry.cost,
            wholesale_min_qty: entry.wholesale_min_qty,
            wholesale_price: entry.wholesale_price,
            stock: entry.stock,
            stock_alert: entry.stock_alert,
        })
        .await?;

        return stock::shift(Branch::current_id(), product.id, entry.stock).await;
    };
    let before = (product.price, product.cost);

    update!(product {
        name: entry.name,
        category: entry.category,
        barcode: entry.barcode,
        price: entry.price,
        cost: entry.cost,
        wholesale_min_qty: entry.wholesale_min_qty,
        wholesale_price: entry.wholesale_price,
        stock_alert: entry.stock_alert,
    })
    .await?;

    if before != (entry.price, entry.cost) {
        ActivityLog::record(
            Some(user.id),
            Some(ip),
            "product.price_change",
            format!("Ubah harga {} lewat impor", product.name),
            Some(("products", product.id)),
            Some(json!({
                "before": { "price": before.0, "cost": before.1 },
                "after": { "price": entry.price, "cost": entry.cost },
            })),
        )
        .await?;
    }

    Ok(())
}
