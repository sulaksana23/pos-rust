use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;

use crate::models::{PaymentMethod, User};

#[model]
pub struct TransactionReturn {
    pub id: u64,
    #[default]
    pub branch_id: u64,
    pub transaction_id: u64,
    pub user_id: u64,
    pub reason: String,
    #[default]
    pub gross_amount: i64,
    #[default]
    pub discount_share: i64,
    #[default]
    pub tax_share: i64,
    #[default]
    pub refund_total: i64,
    /// The part of the refund taken off the customer's kasbon instead of paid out.
    #[default]
    pub debt_reduction: i64,
    #[default]
    pub cost_total: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[has_many]
    pub items: HasMany<TransactionReturnItem>,
}

impl TransactionReturn {
    /// Money that left the drawer, given how the original sale was paid.
    pub fn cash_refund(&self, sale_method: PaymentMethod) -> i64 {
        match sale_method {
            PaymentMethod::Cash | PaymentMethod::Mixed | PaymentMethod::Credit => {
                self.refund_total - self.debt_reduction
            }
            PaymentMethod::Qris | PaymentMethod::Transfer | PaymentMethod::Card => 0,
        }
    }
}

#[model]
pub struct TransactionReturnItem {
    pub id: u64,
    pub transaction_return_id: u64,
    pub transaction_item_id: u64,
    pub product_id: u64,
    pub product_name: String,
    pub price: i64,
    #[default]
    pub cost: i64,
    pub qty: i64,
    pub subtotal: i64,
    #[default]
    pub discount_share: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
