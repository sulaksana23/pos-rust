use laravel::model::model;
use laravel::time::Timestamp;

/// Stock of a product at a branch other than the first one.
#[model]
pub struct BranchStock {
    pub id: u64,
    pub branch_id: u64,
    pub product_id: u64,
    #[default]
    pub qty: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
