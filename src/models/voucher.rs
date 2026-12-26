use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};

use crate::models::Transaction;
use crate::support::money;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum VoucherType {
    Nominal,
    Percent,
}

impl VoucherType {
    pub fn label(self) -> &'static str {
        match self {
            VoucherType::Nominal => "Nominal",
            VoucherType::Percent => "Persen",
        }
    }
}

#[model]
pub struct Voucher {
    pub id: u64,
    pub code: String,
    pub name: String,
    #[column("type")]
    #[serde(rename = "type")]
    pub voucher_type: VoucherType,
    pub value: i64,
    #[default]
    pub min_spend: i64,
    pub max_discount: Option<i64>,
    pub starts_at: Option<Date>,
    pub ends_at: Option<Date>,
    pub usage_limit: Option<i64>,
    #[default]
    pub used_count: i64,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub transactions: HasMany<Transaction>,
}

impl Voucher {
    pub fn normalize_code(code: &str) -> String {
        code.trim().to_uppercase()
    }

    pub fn value_label(&self) -> String {
        match self.voucher_type {
            VoucherType::Percent => match self.max_discount {
                Some(max) => format!("{}% (maks {})", self.value, money::rupiah(max)),
                None => format!("{}%", self.value),
            },
            VoucherType::Nominal => money::rupiah(self.value),
        }
    }

    /// Why the voucher can't be used for a spend of this size, or `None` when it can.
    pub fn unavailable_reason(&self, spend: i64, today: Date) -> Option<String> {
        if !self.is_active {
            return Some("Voucher tidak aktif.".into());
        }

        if let Some(starts_at) = self.starts_at
            && today < starts_at
        {
            return Some(format!("Voucher belum berlaku (mulai {}).", date_label(starts_at)));
        }

        if let Some(ends_at) = self.ends_at
            && today > ends_at
        {
            return Some("Voucher sudah kedaluwarsa.".into());
        }

        if let Some(usage_limit) = self.usage_limit
            && self.used_count >= usage_limit
        {
            return Some("Kuota voucher sudah habis.".into());
        }

        if spend < self.min_spend {
            return Some(format!(
                "Minimal belanja {} untuk voucher ini.",
                money::rupiah(self.min_spend)
            ));
        }

        None
    }

    /// The discount for a spend of this size, never more than the spend itself.
    pub fn discount_for(&self, spend: i64) -> i64 {
        let mut amount = match self.voucher_type {
            VoucherType::Percent => (Decimal::from(spend) * Decimal::from(self.value.min(100)) / Decimal::from(100))
                .round(0)
                .to_i64()
                .unwrap_or_default(),
            VoucherType::Nominal => self.value,
        };

        if self.voucher_type == VoucherType::Percent
            && let Some(max) = self.max_discount
        {
            amount = amount.min(max);
        }

        amount.clamp(0, spend.max(0))
    }
}

fn date_label(date: Date) -> String {
    format!("{:02}/{:02}/{}", date.month(), date.day(), date.year())
}

#[factory(Voucher)]
pub struct VoucherFactory;

impl VoucherFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Voucher> {
        create!(Voucher {
            code: fake.unique().alphanumeric(8).to_uppercase(),
            name: fake.words(2),
            voucher_type: VoucherType::Nominal,
            value: 5_000,
        })
    }

    pub fn percent(self, value: i64) -> Self {
        self.state(move |voucher, _| voucher.voucher_type(VoucherType::Percent).value(value))
    }

    pub fn inactive(self) -> Self {
        self.state(|voucher, _| voucher.is_active(false))
    }
}
