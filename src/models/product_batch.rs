use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::models::Product;

/// Stock of one product that expires on the same day.
#[model]
pub struct ProductBatch {
    pub id: u64,
    #[default]
    pub branch_id: u64,
    pub product_id: u64,
    pub purchase_id: Option<u64>,
    pub expires_at: Date,
    pub qty: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub product: BelongsTo<Product>,
}
