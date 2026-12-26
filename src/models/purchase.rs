use laravel::db::{self, Condition};
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::models::{PaymentMethod, Product, Supplier, User};
use crate::support::clock::StoreClock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PurchaseStatus {
    Ordered,
    Received,
    Cancelled,
}

impl PurchaseStatus {
    pub const CHOICES: [PurchaseStatus; 3] = [
        PurchaseStatus::Ordered,
        PurchaseStatus::Received,
        PurchaseStatus::Cancelled,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PurchaseStatus::Ordered => "Dipesan",
            PurchaseStatus::Received => "Diterima",
            PurchaseStatus::Cancelled => "Dibatalkan",
        }
    }
}

#[model]
pub struct Purchase {
    pub id: u64,
    #[default]
    pub branch_id: u64,
    pub code: String,
    pub supplier_id: u64,
    pub user_id: u64,
    #[default]
    pub status: PurchaseStatus,
    pub ordered_at: Date,
    pub due_date: Option<Date>,
    pub received_at: Option<Timestamp>,
    pub received_by: Option<u64>,
    #[default]
    pub total: i64,
    #[default]
    pub paid_amount: i64,
    pub note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub supplier: BelongsTo<Supplier>,
    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to(foreign_key = "received_by")]
    pub received_by_user: BelongsTo<Option<User>>,
    #[has_many]
    pub items: HasMany<PurchaseItem>,
    #[has_many]
    pub payments: HasMany<PurchasePayment>,
}

impl Purchase {
    pub fn status_label(&self) -> &'static str {
        self.status.label()
    }

    /// Remaining debt to the supplier; cancelled purchases owe nothing.
    pub fn outstanding(&self) -> i64 {
        if self.status == PurchaseStatus::Cancelled {
            0
        } else {
            (self.total - self.paid_amount).max(0)
        }
    }

    pub fn is_overdue(&self, today: Date) -> bool {
        self.outstanding() > 0 && self.due_date.is_some_and(|due| due < today)
    }

    /// Purchases that still owe money and were not cancelled.
    pub fn unpaid() -> Condition {
        Purchase::status.ne(PurchaseStatus::Cancelled) & db::raw!("paid_amount < total")
    }

    pub async fn next_code() -> laravel::Result<String> {
        let clock = StoreClock::load().await?;
        let prefix = format!("PO-{}-", clock.today().format("%Y%m%d"));

        let last = Purchase::query()
            .filter(Purchase::code.starts_with(&prefix))
            .pluck(Purchase::code)
            .await?
            .iter()
            .filter_map(|code| code[prefix.len()..].parse::<u32>().ok())
            .max()
            .unwrap_or(0);

        Ok(format!("{prefix}{:04}", last + 1))
    }
}

#[model]
pub struct PurchaseItem {
    pub id: u64,
    pub purchase_id: u64,
    pub product_id: u64,
    pub product_name: String,
    pub qty: i64,
    pub cost: i64,
    pub subtotal: i64,
    pub expires_at: Option<Date>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub purchase: BelongsTo<Purchase>,
    #[belongs_to]
    pub product: BelongsTo<Product>,
}

#[model]
pub struct PurchasePayment {
    pub id: u64,
    #[default]
    pub branch_id: u64,
    pub purchase_id: u64,
    pub user_id: u64,
    pub paid_at: Date,
    pub amount: i64,
    #[default]
    pub payment_method: PaymentMethod,
    pub note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub purchase: BelongsTo<Purchase>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl PurchasePayment {
    pub fn method_label(&self) -> &'static str {
        self.payment_method.label()
    }
}

#[factory(Purchase)]
pub struct PurchaseFactory;

impl PurchaseFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Purchase> {
        create!(Purchase {
            code: format!("PO-{}", fake.unique().alphanumeric(10).to_uppercase()),
            supplier: Supplier::factory(),
            user: User::factory(),
            ordered_at: laravel::time::today(),
        })
    }
}
