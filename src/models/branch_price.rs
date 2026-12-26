use laravel::model::model;
use laravel::time::Timestamp;

/// A branch's own price for a product, in place of the shared one.
#[model]
pub struct BranchPrice {
    pub id: u64,
    pub branch_id: u64,
    pub product_id: u64,
    pub price: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
