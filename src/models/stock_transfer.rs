use laravel::db::Condition;
use laravel::model::{BelongsTo, HasMany, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::models::{Branch, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TransferStatus {
    Sent,
    Received,
    Cancelled,
}

/// Goods sent from one branch to another. While they are on the way they count at neither.
#[model]
pub struct StockTransfer {
    pub id: u64,
    pub from_branch_id: u64,
    pub to_branch_id: u64,
    pub user_id: u64,
    pub status: TransferStatus,
    pub received_by: Option<u64>,
    pub received_at: Option<Timestamp>,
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

impl StockTransfer {
    pub fn on_the_way() -> Condition {
        StockTransfer::status.eq(TransferStatus::Sent)
    }
}

#[model]
pub struct StockTransferItem {
    pub id: u64,
    pub stock_transfer_id: u64,
    pub product_id: Option<u64>,
    pub product_name: String,
    pub qty: i64,
    pub qty_received: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub batches: HasMany<StockTransferBatch>,
}

/// The expiry dates of goods on the way.
#[model]
pub struct StockTransferBatch {
    pub id: u64,
    pub stock_transfer_item_id: u64,
    pub purchase_id: Option<u64>,
    pub expires_at: Date,
    pub qty: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
