use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::models::User;

#[model]
pub struct CashClosing {
    pub id: u64,
    #[default]
    pub branch_id: u64,
    pub date: Date,
    pub user_id: u64,
    #[default]
    pub opening_cash: i64,
    #[default]
    pub cash_sales: i64,
    #[default]
    pub cash_debt_payments: i64,
    #[default]
    pub cash_refunds: i64,
    #[default]
    pub cash_expenses: i64,
    #[default]
    pub expected_cash: i64,
    #[default]
    pub counted_cash: i64,
    #[default]
    pub difference: i64,
    pub note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl CashClosing {
    pub fn difference_label(&self) -> &'static str {
        if self.difference == 0 {
            "Sesuai"
        } else if self.difference > 0 {
            "Lebih"
        } else {
            "Kurang"
        }
    }
}
