use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::{Customer, PaymentMethod, User};

/// Money a customer hands over to pay off their store credit (kasbon).
#[model]
pub struct DebtPayment {
    pub id: u64,
    #[default]
    pub branch_id: u64,
    pub customer_id: Option<u64>,
    pub user_id: u64,
    pub method: PaymentMethod,
    pub amount: i64,
    #[default]
    pub debt_after: i64,
    pub note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub customer: BelongsTo<Option<Customer>>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
