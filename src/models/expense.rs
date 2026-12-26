use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::models::{PaymentMethod, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ExpenseCategory {
    Listrik,
    Sewa,
    Gaji,
    Bahan,
    Transport,
    Perlengkapan,
    Lainnya,
}

impl ExpenseCategory {
    pub const CHOICES: [ExpenseCategory; 7] = [
        ExpenseCategory::Listrik,
        ExpenseCategory::Sewa,
        ExpenseCategory::Gaji,
        ExpenseCategory::Bahan,
        ExpenseCategory::Transport,
        ExpenseCategory::Perlengkapan,
        ExpenseCategory::Lainnya,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ExpenseCategory::Listrik => "Listrik",
            ExpenseCategory::Sewa => "Sewa tempat",
            ExpenseCategory::Gaji => "Gaji karyawan",
            ExpenseCategory::Bahan => "Bahan baku",
            ExpenseCategory::Transport => "Transportasi",
            ExpenseCategory::Perlengkapan => "Perlengkapan",
            ExpenseCategory::Lainnya => "Lainnya",
        }
    }
}

#[model]
pub struct Expense {
    pub id: u64,
    #[default]
    pub branch_id: u64,
    pub date: Date,
    pub category: ExpenseCategory,
    pub description: String,
    pub amount: i64,
    #[default]
    pub payment_method: PaymentMethod,
    pub note: Option<String>,
    pub user_id: u64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl Expense {
    pub fn is_cash(&self) -> bool {
        self.payment_method == PaymentMethod::Cash
    }

    pub fn category_label(&self) -> &'static str {
        self.category.label()
    }
}
