use laravel::db::Condition;
use laravel::model::{BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{ModifierGroup, StockAdjustment, TransactionItem};

#[model]
pub struct Product {
    pub id: u64,
    pub sku: String,
    pub name: String,
    pub category: Option<String>,
    pub image: Option<String>,
    pub barcode: Option<String>,
    #[default]
    pub price: i64,
    pub wholesale_min_qty: Option<i64>,
    pub wholesale_price: Option<i64>,
    #[default]
    pub cost: i64,
    #[default]
    pub stock: i64,
    #[default]
    pub stock_alert: i64,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub transaction_items: HasMany<TransactionItem>,
    #[has_many]
    pub stock_adjustments: HasMany<StockAdjustment>,
    #[belongs_to_many]
    pub modifier_groups: BelongsToMany<ModifierGroup>,
}

impl Product {
    pub fn active() -> Condition {
        Product::is_active.eq(true)
    }

    /// The unit price before options when this many are bought at once.
    pub fn price_for(&self, qty: i64) -> i64 {
        match (self.wholesale_min_qty, self.wholesale_price) {
            (Some(min_qty), Some(price)) if qty >= min_qty => price,
            _ => self.price,
        }
    }

    pub fn is_low_stock(&self) -> bool {
        self.stock <= self.stock_alert
    }
}

#[factory(Product)]
pub struct ProductFactory;

impl ProductFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Product> {
        create!(Product {
            sku: fake.unique().alphanumeric(8).to_uppercase(),
            name: fake.words(2),
            category: "Minuman",
            price: 18_000,
            cost: 9_000,
            stock: 10,
            stock_alert: 3,
        })
    }

    pub fn inactive(self) -> Self {
        self.state(|product, _| product.is_active(false))
    }
}
