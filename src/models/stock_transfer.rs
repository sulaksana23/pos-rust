use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;

use crate::models::{Branch, User};

/// Goods sent from one branch to another.
#[model]
pub struct StockTransfer {
    pub id: u64,
    pub from_branch_id: u64,
    pub to_branch_id: u64,
    pub user_id: u64,
    pub note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub from_branch: BelongsTo<Branch>,
    #[belongs_to]
    pub to_branch: BelongsTo<Branch>,
    #[belongs_to]
    pub user: BelongsTo<User>,
    #[has_many]
    pub items: HasMany<StockTransferItem>,
}

#[model]
pub struct StockTransferItem {
    pub id: u64,
    pub stock_transfer_id: u64,
    pub product_id: Option<u64>,
    pub product_name: String,
    pub qty: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
