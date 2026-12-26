use std::collections::HashMap;

use laravel::db::{self, Condition};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidRequest, invalid};
use serde::Serialize;
use serde_json::json;

use crate::actions::stock;
use crate::models::{
    ActivityLog, Branch, BranchPrice, Category, Product, StockAdjustment, StockAdjustmentReason, User,
};

#[laravel::query]
#[derive(Serialize)]
pub struct ProductFilters {
    #[validate(max_length(64))]
    pub q: Option<String>,
    #[validate(max_length(64))]
    pub category: Option<String>,
}

#[laravel::input(fills = Product)]
#[validate(authenticated, rules = Self::rules)]
pub struct ProductForm {
    #[validate(required, max_length(32))]
    pub sku: String,
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(64))]
    pub category: Option<String>,
    #[validate(max_length(255))]
    pub image: Option<String>,
    #[validate(max_length(64))]
    pub barcode: Option<String>,
    #[validate(required, min_value(0))]
    pub price: i64,
    #[validate(min_value(2), max_value(999), required_with(wholesale_price))]
    pub wholesale_min_qty: Option<i64>,
    #[validate(min_value(0), lt(price), required_with(wholesale_min_qty))]
    pub wholesale_price: Option<i64>,
    #[fill(skip)]
    #[validate(min_value(0))]
    pub cost: Option<i64>,
    #[validate(required, min_value(0))]
    pub stock: i64,
    #[fill(skip)]
    #[validate(min_value(0))]
    pub stock_alert: Option<i64>,
    #[fill(skip)]
    pub is_active: Option<bool>,
    /// Prices that differ from the shared one, by branch. Empty returns to the shared price.
    #[fill(skip)]
    pub branch_prices: Option<HashMap<u64, Option<i64>>>,
}

impl ProductForm {
    /// A product must use an active master category, though an existing product may keep its
    /// current one after that category is deactivated.
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let product: Option<Product> = match request.route("product") {
            Some(_) => Some(request.bound().await?),
            None => None,
        };

        let sku = match &product {
            Some(product) => Rule::unique(Product::sku).ignore(product.id),
            None => Rule::unique(Product::sku),
        };

        let barcode = match &product {
            Some(product) => Rule::unique(Product::barcode).ignore(product.id),
            None => Rule::unique(Product::barcode),
        };
        let printable = Rule::regex(r"^[\x21-\x7E]+$")
            .map_err(|error| laravel::Error::msg(error.to_string()))?
            .message("Barcode hanya boleh berisi huruf, angka, dan simbol tanpa spasi.");

        let category = Rule::exists(Category::name)
            .filter(category_options(
                product.as_ref().and_then(|product| product.category.as_deref()),
            ))
            .message("Pilih kategori dari daftar master kategori yang aktif.");

        Ok(rules
            .field("sku", [sku])
            .field(
                "barcode",
                (barcode.message("Barcode ini sudah dipakai produk lain."), printable),
            )
            .field("category", [category]))
    }
}

#[derive(Serialize)]
struct ProductRow {
    #[serde(flatten)]
    product: Product,
    /// Stock over every branch; `product.stock` is only this branch's.
    stock_total: i64,
    is_low_stock: bool,
    has_transactions: bool,
}

pub async fn index(Query(filters): Query<ProductFilters>) -> laravel::Result<Page> {
    let search = filters
        .q
        .as_deref()
        .map(|term| Product::name.contains(term) | Product::sku.contains(term) | Product::barcode.contains(term));

    let levels = stock::levels().await?;
    let products = Product::query()
        .with_exists(Product::transaction_items)
        .filter(search)
        .filter(Product::category.eq_if_some(filters.category.clone()))
        .order_by(Product::name)
        .order_by(Product::id)
        .paginate(10)
        .await?
        .with_query_string()
        .map(|product| {
            let stock_total = product.stock;
            let product = levels.apply(product);

            ProductRow {
                stock_total,
                is_low_stock: product.is_low_stock(),
                has_transactions: product.transaction_items.exists(),
                product,
            }
        });

    let summary = serde_json::json!({
        "total": Product::query().count().await?,
        "low": Product::query()
            .filter(Product::active())
            .get()
            .await?
            .into_iter()
            .filter(|product| levels.of(product) <= product.stock_alert)
            .count(),
        "inactive": Product::query().filter(Product::is_active.eq(false)).count().await?,
    });

    let categories = Category::query().order_by(Category::name).pluck(Category::name).await?;

    Ok(inertia::render(
        "Products/Index",
        props! { products, summary, categories, filters },
    ))
}

#[laravel::query]
pub struct LabelFilters {
    pub product: Option<u64>,
}

/// Barcode label sheet; products without a barcode are labelled with their SKU.
pub async fn labels(Query(filters): Query<LabelFilters>) -> laravel::Result<Page> {
    let levels = stock::levels().await?;
    let products: Vec<serde_json::Value> = Product::query()
        .filter(Product::active())
        .order_by(Product::name)
        .get()
        .await?
        .iter()
        .map(|product| {
            json!({
                "id": product.id,
                "name": product.name,
                "code": product.barcode.as_ref().unwrap_or(&product.sku),
                "price": levels.price(product),
                "stock": levels.of(product),
            })
        })
        .collect();

    Ok(inertia::render(
        "Products/Labels",
        props! { products, selected => filters.product },
    ))
}

pub async fn create() -> laravel::Result<Page> {
    let category_options = category_names(None).await?;

    Ok(inertia::render(
        "Products/Create",
        props! { categoryOptions => category_options },
    ))
}

pub async fn store(Valid(input): Valid<ProductForm>) -> laravel::Result<Redirect> {
    let product = create!(Product {
        cost: input.cost.unwrap_or(0),
        stock_alert: input.stock_alert.unwrap_or(5),
        is_active: input.is_active.unwrap_or(true),
        ..&input
    })
    .await?;
    stock::shift(Branch::current_id(), product.id, input.stock).await?;

    inertia::flash("success", "Produk berhasil ditambahkan.")?;

    Ok(redirect!(index))
}

pub async fn edit(product: Product) -> laravel::Result<Page> {
    let category_options = category_names(product.category.as_deref()).await?;
    let mut product = product;
    product.stock = stock::here(&product).await?;
    let own_prices: HashMap<u64, i64> = BranchPrice::query()
        .filter(BranchPrice::product_id.eq(product.id))
        .get()
        .await?
        .iter()
        .map(|row| (row.branch_id, row.price))
        .collect();
    let branches = Branch::query()
        .filter(Branch::active())
        .order_by(Branch::id)
        .get()
        .await?;
    let branch_prices: Vec<serde_json::Value> = branches
        .iter()
        .map(|branch| json!({ "id": branch.id, "name": branch.name, "price": own_prices.get(&branch.id) }))
        .collect();

    Ok(inertia::render(
        "Products/Edit",
        props! { product, categoryOptions => category_options, branchPrices => branch_prices },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    product: Product,
    input: ValidRequest<ProductForm>,
) -> laravel::Result<Redirect> {
    let (mut form, request) = input.into_parts();
    let ip = request.ip().to_string();
    let new_price = form.price;
    let new_cost = form.cost.unwrap_or(0);
    let new_stock = form.stock;
    let branch_prices = form.branch_prices.take().unwrap_or_default();

    if branch_prices.values().flatten().any(|price| *price < 0) {
        invalid!(branch_prices => "Harga cabang tidak boleh kurang dari 0.");
    }

    db::transaction(async |_| {
        let mut locked = Product::query()
            .filter(Product::id.eq(product.id))
            .lock_for_update()
            .first_or_fail()
            .await?;

        let stock_before = stock::here(&locked).await?;
        form.stock = locked.stock + new_stock - stock_before;
        let price_before = locked.price;
        let cost_before = locked.cost;

        update!(locked {
            cost: new_cost,
            stock_alert: form.stock_alert.unwrap_or(5),
            is_active: form.is_active.unwrap_or(false),
            ..&form
        })
        .await?;
        stock::shift(Branch::current_id(), locked.id, new_stock - stock_before).await?;

        for (branch_id, price) in &branch_prices {
            set_branch_price(&locked, *branch_id, *price, user.id, &ip).await?;
        }

        if new_price != price_before || new_cost != cost_before {
            ActivityLog::record(
                Some(user.id),
                Some(&ip),
                "product.price_change",
                format!("Ubah harga {}", locked.name),
                Some(("products", locked.id)),
                Some(json!({
                    "before": { "price": price_before, "cost": cost_before },
                    "after": { "price": new_price, "cost": new_cost },
                })),
            )
            .await?;
        }

        if new_stock != stock_before {
            create!(StockAdjustment {
                branch_id: Branch::current_id(),
                product_id: locked.id,
                user_id: user.id,
                qty_before: stock_before,
                qty_change: new_stock - stock_before,
                qty_after: new_stock,
                reason: StockAdjustmentReason::Other,
                note: Some("Diubah lewat form edit produk".to_owned()),
            })
            .await?;
        }

        Ok(())
    })
    .await?;

    inertia::flash("success", "Produk berhasil diperbarui.")?;

    Ok(redirect!(index))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    product: Product,
    request: Request,
) -> laravel::Result<Redirect> {
    if product.transaction_items().exists().await? || product.stock_adjustments().exists().await? {
        inertia::flash(
            "error",
            format!(
                "Produk {} sudah punya riwayat transaksi atau penyesuaian stok. Nonaktifkan saja agar tidak tampil di kasir.",
                product.name,
            ),
        )?;

        return Ok(redirect!(index));
    }

    let ip = request.ip().to_string();
    ActivityLog::record(
        Some(user.id),
        Some(&ip),
        "product.delete",
        format!("Hapus produk {} ({})", product.name, product.sku),
        None,
        Some(json!({
            "sku": product.sku,
            "name": product.name,
            "price": product.price,
        })),
    )
    .await?;

    product.delete().await?;

    inertia::flash("success", "Produk berhasil dihapus.")?;

    Ok(redirect!(index))
}

/// The categories a product form offers: every active category, plus the product's current one.
async fn category_names(current: Option<&str>) -> laravel::Result<Vec<String>> {
    Category::query()
        .filter(category_options(current))
        .order_by(Category::name)
        .pluck(Category::name)
        .await
}

fn category_options(current: Option<&str>) -> Condition {
    match current.filter(|name| !name.is_empty()) {
        Some(name) => Category::is_active.eq(true) | Category::name.eq(name),
        None => Category::is_active.eq(true),
    }
}

async fn set_branch_price(
    product: &Product,
    branch_id: u64,
    price: Option<i64>,
    user_id: u64,
    ip: &str,
) -> laravel::Result<()> {
    let Some(branch) = Branch::query().filter(Branch::id.eq(branch_id)).first().await? else {
        return Ok(());
    };
    let own =
        || BranchPrice::query().filter(BranchPrice::branch_id.eq(branch_id) & BranchPrice::product_id.eq(product.id));
    let before = own().first().await?.map(|row| row.price);

    if before == price {
        return Ok(());
    }

    match (before, price) {
        (_, None) => {
            own().delete().await?;
        }
        (Some(_), Some(price)) => {
            update!(own() { price }).await?;
        }
        (None, Some(price)) => {
            create!(BranchPrice {
                branch_id,
                product_id: product.id,
                price,
            })
            .await?;
        }
    }

    ActivityLog::record(
        Some(user_id),
        Some(ip),
        "product.price_change",
        format!("Ubah harga {} di {}", product.name, branch.name),
        Some(("products", product.id)),
        Some(json!({ "before": { "price": before }, "after": { "price": price } })),
    )
    .await?;

    Ok(())
}
