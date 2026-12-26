use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Product, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum StockAdjustmentReason {
    StockOpname,
    Restock,
    Purchase,
    Damaged,
    Expired,
    Lost,
    Return,
    Import,
    Transfer,
    Other,
}

impl StockAdjustmentReason {
    pub const CHOICES: [StockAdjustmentReason; 10] = [
        StockAdjustmentReason::StockOpname,
        StockAdjustmentReason::Restock,
        StockAdjustmentReason::Purchase,
        StockAdjustmentReason::Damaged,
        StockAdjustmentReason::Expired,
        StockAdjustmentReason::Lost,
        StockAdjustmentReason::Return,
        StockAdjustmentReason::Import,
        StockAdjustmentReason::Transfer,
        StockAdjustmentReason::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            StockAdjustmentReason::StockOpname => "Stok opname",
            StockAdjustmentReason::Restock => "Barang masuk / restock",
            StockAdjustmentReason::Purchase => "Pembelian dari supplier",
            StockAdjustmentReason::Damaged => "Rusak",
            StockAdjustmentReason::Expired => "Kedaluwarsa",
            StockAdjustmentReason::Lost => "Hilang",
            StockAdjustmentReason::Return => "Retur pelanggan",
            StockAdjustmentReason::Import => "Impor massal",
            StockAdjustmentReason::Transfer => "Kirim antarcabang",
            StockAdjustmentReason::Other => "Lainnya",
        }
    }
}

#[model]
pub struct StockAdjustment {
    pub id: u64,
    #[default]
    pub branch_id: u64,
    pub product_id: u64,
    pub user_id: u64,
    pub qty_before: i64,
    pub qty_change: i64,
    pub qty_after: i64,
    pub reason: StockAdjustmentReason,
    pub note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub product: BelongsTo<Product>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl StockAdjustment {
    pub fn reason_label(&self) -> &'static str {
        self.reason.label()
    }
}
