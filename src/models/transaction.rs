use laravel::auth::policy;
use laravel::db::{self, Json};
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Customer, TransactionReturn, User, Voucher};
use crate::support::money;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PaymentMethod {
    Cash,
    Qris,
    Transfer,
    Card,
    /// Store credit (kasbon) the customer pays later.
    Credit,
    Mixed,
}

impl PaymentMethod {
    /// Methods that bring in money right away.
    pub const CHOICES: [PaymentMethod; 4] = [
        PaymentMethod::Cash,
        PaymentMethod::Qris,
        PaymentMethod::Transfer,
        PaymentMethod::Card,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PaymentMethod::Cash => "Tunai",
            PaymentMethod::Qris => "QRIS",
            PaymentMethod::Transfer => "Transfer",
            PaymentMethod::Card => "Kartu",
            PaymentMethod::Credit => "Kasbon",
            PaymentMethod::Mixed => "Gabungan",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TransactionStatus {
    Completed,
    Voided,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrderType {
    DineIn,
    Takeaway,
    Delivery,
}

impl OrderType {
    /// Methods that bring in money right away.
    pub const CHOICES: [OrderType; 3] = [OrderType::DineIn, OrderType::Takeaway, OrderType::Delivery];

    pub fn label(self) -> &'static str {
        match self {
            OrderType::DineIn => "Dine-in",
            OrderType::Takeaway => "Takeaway",
            OrderType::Delivery => "Delivery",
        }
    }
}

#[model]
pub struct Transaction {
    pub id: u64,
    #[default]
    pub branch_id: u64,
    pub receipt_no: String,
    pub user_id: u64,
    pub customer_id: Option<u64>,
    #[default]
    pub points_earned: i64,
    #[default]
    pub points_redeemed: i64,
    #[default]
    pub points_discount: i64,
    pub voucher_id: Option<u64>,
    pub voucher_code: Option<String>,
    #[default]
    pub voucher_discount: i64,
    #[default]
    pub subtotal: i64,
    #[default]
    pub discount: i64,
    #[default]
    pub tax_rate: Decimal,
    #[default]
    pub tax: i64,
    #[default]
    pub total: i64,
    #[default]
    pub cash: i64,
    #[default]
    pub change: i64,
    #[default]
    pub payment_method: PaymentMethod,
    #[default]
    pub order_type: OrderType,
    pub table_number: Option<String>,
    pub customer_name: Option<String>,
    pub order_note: Option<String>,
    pub exchange_of_transaction_id: Option<u64>,
    #[default]
    pub status: TransactionStatus,
    pub voided_at: Option<Timestamp>,
    pub void_reason: Option<String>,
    pub voided_by: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub customer: BelongsTo<Option<Customer>>,
    #[belongs_to]
    pub voucher: BelongsTo<Option<Voucher>>,
    #[has_many]
    pub items: HasMany<TransactionItem>,
    #[has_many]
    pub payments: HasMany<TransactionPayment>,
    #[has_many]
    pub returns: HasMany<TransactionReturn>,
}

impl Transaction {
    pub fn is_voided(&self) -> bool {
        self.status == TransactionStatus::Voided
    }

    /// Short label for lists, like "Dine-in · Meja 5 · Budi".
    pub fn order_label(&self) -> String {
        let mut parts = vec![self.order_type.label().to_owned()];

        if self.order_type == OrderType::DineIn
            && let Some(table) = self.table_number.as_deref().filter(|table| !table.is_empty())
        {
            parts.push(format!("Meja {table}"));
        }

        if let Some(name) = self.customer_name.as_deref().filter(|name| !name.is_empty()) {
            parts.push(name.to_owned());
        }

        parts.join(" · ")
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, db::Json)]
pub struct ModifierSnapshot {
    pub id: u64,
    pub group: String,
    pub name: String,
    pub price: i64,
}

#[model]
pub struct TransactionItem {
    pub id: u64,
    pub transaction_id: u64,
    pub product_id: u64,
    pub product_name: String,
    pub product_category: Option<String>,
    pub price: i64,
    #[default]
    pub cost: i64,
    pub qty: i64,
    pub subtotal: i64,
    #[default]
    pub discount: i64,
    pub note: Option<String>,
    pub modifiers: Option<Json<Vec<ModifierSnapshot>>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl TransactionItem {
    pub fn net_subtotal(&self) -> i64 {
        self.subtotal - self.discount
    }

    /// Chosen options written the way receipts show them, like "Large, Extra Shot (+Rp 6.000)".
    pub fn modifier_summary(&self) -> Option<String> {
        let modifiers = self.modifiers.as_ref()?;

        if modifiers.is_empty() {
            return None;
        }

        Some(
            modifiers
                .iter()
                .map(|modifier| {
                    if modifier.price > 0 {
                        format!("{} (+{})", modifier.name, money::rupiah(modifier.price))
                    } else {
                        modifier.name.clone()
                    }
                })
                .collect::<Vec<_>>()
                .join(", "),
        )
    }

    pub fn modifier_ids(&self) -> Vec<u64> {
        let mut ids: Vec<u64> = match &self.modifiers {
            Some(modifiers) => modifiers.iter().map(|modifier| modifier.id).collect(),
            None => Vec::new(),
        };
        ids.sort_unstable();

        ids
    }
}

#[model]
pub struct TransactionPayment {
    pub id: u64,
    pub transaction_id: u64,
    pub method: PaymentMethod,
    pub amount: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl TransactionPayment {
    pub fn method_label(&self) -> &'static str {
        self.method.label()
    }
}

pub struct TransactionPolicy;

#[policy]
impl TransactionPolicy {
    pub fn view(user: &User, transaction: &Transaction) -> bool {
        user.is_admin() || transaction.user_id == user.id
    }
}

#[factory(Transaction)]
pub struct TransactionFactory;

impl TransactionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Transaction> {
        let total = 18_000;

        create!(Transaction {
            receipt_no: format!("TRX-{}", fake.unique().alphanumeric(12).to_uppercase()),
            user: User::factory(),
            subtotal: total,
            total,
            cash: total,
        })
    }

    pub fn receipt_no(self, receipt_no: impl Into<String>) -> Self {
        let receipt_no = receipt_no.into();
        self.state(move |transaction, _| transaction.receipt_no(&receipt_no))
    }

    pub fn total(self, total: i64) -> Self {
        self.state(move |transaction, _| transaction.subtotal(total).total(total).cash(total))
    }

    pub fn created_at(self, created_at: Timestamp) -> Self {
        self.state(move |transaction, _| transaction.created_at(created_at))
    }
}
