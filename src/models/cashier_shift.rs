use laravel::model::{BelongsTo, HasMany, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

/// One cashier's time at the drawer. The totals stay 0 until the shift is closed.
#[model]
pub struct CashierShift {
    pub id: u64,
    #[default]
    pub branch_id: u64,
    pub user_id: u64,
    pub opened_at: Timestamp,
    pub closed_at: Option<Timestamp>,
    pub closed_by: Option<u64>,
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
    pub cash_in: i64,
    #[default]
    pub cash_out: i64,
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
    #[has_many]
    pub movements: HasMany<CashierShiftMovement>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CashDirection {
    In,
    Out,
}

/// Cash put into or taken out of the drawer for something other than a sale.
#[model]
pub struct CashierShiftMovement {
    pub id: u64,
    pub cashier_shift_id: u64,
    pub user_id: u64,
    pub direction: CashDirection,
    pub amount: i64,
    pub note: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}
