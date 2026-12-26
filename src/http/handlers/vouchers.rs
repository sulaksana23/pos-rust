use laravel::http::StatusCode;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::{Rule, Rules};
use serde_json::json;

use crate::models::{Voucher, VoucherType};
use crate::support::clock::StoreClock;

#[laravel::input]
#[validate(authenticated, rules = Self::rules)]
pub struct VoucherForm {
    #[transform(uppercase)]
    #[validate(required, max_length(32))]
    pub code: String,
    #[validate(required, max_length(100))]
    pub name: String,
    #[serde(rename = "type")]
    pub voucher_type: VoucherType,
    #[validate(required, min_value(1))]
    pub value: i64,
    #[validate(min_value(0))]
    pub min_spend: Option<i64>,
    #[validate(min_value(1))]
    pub max_discount: Option<i64>,
    pub starts_at: Option<Date>,
    pub ends_at: Option<Date>,
    #[validate(min_value(1))]
    pub usage_limit: Option<i64>,
    pub is_active: Option<bool>,
}

impl VoucherForm {
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let existing: Option<Voucher> = match request.route("voucher") {
            Some(_) => Some(request.bound().await?),
            None => None,
        };

        let code = match &existing {
            Some(voucher) => Rule::unique(Voucher::code).ignore(voucher.id),
            None => Rule::unique(Voucher::code),
        };

        Ok(rules.field("code", [code]))
    }

    /// Rejects input the standard rules can't express: a malformed code or a percent over 100.
    fn validate_business_rules(&self) -> laravel::Result<()> {
        let code_ok = !self.code.is_empty()
            && self.code.chars().all(|character| {
                character.is_ascii_uppercase() || character.is_ascii_digit() || character == '-' || character == '_'
            });

        if !code_ok {
            laravel::validation::invalid!(code => "Kode hanya boleh huruf, angka, tanda - dan _.");
        }

        if self.voucher_type == VoucherType::Percent && self.value > 100 {
            laravel::validation::invalid!(value => "Nilai persen tidak boleh lebih dari 100.");
        }

        if let (Some(starts_at), Some(ends_at)) = (self.starts_at, self.ends_at)
            && ends_at < starts_at
        {
            laravel::validation::invalid!(ends_at => "Tanggal selesai harus setelah atau sama dengan tanggal mulai.");
        }

        Ok(())
    }

    fn max_discount(&self) -> Option<i64> {
        if self.voucher_type == VoucherType::Percent {
            self.max_discount
        } else {
            None
        }
    }
}

pub async fn index() -> laravel::Result<Page> {
    let vouchers = Voucher::query()
        .order_by(Voucher::id.desc())
        .paginate(20)
        .await?
        .with_query_string()
        .map(|voucher| {
            json!({
                "id": voucher.id,
                "code": voucher.code,
                "name": voucher.name,
                "type": voucher.voucher_type,
                "value": voucher.value,
                "value_label": voucher.value_label(),
                "min_spend": voucher.min_spend,
                "max_discount": voucher.max_discount,
                "starts_at": voucher.starts_at.map(|date| date.to_string()),
                "ends_at": voucher.ends_at.map(|date| date.to_string()),
                "usage_limit": voucher.usage_limit,
                "used_count": voucher.used_count,
                "is_active": voucher.is_active,
            })
        });

    Ok(inertia::render("Vouchers/Index", props! { vouchers }))
}

pub async fn store(Valid(form): Valid<VoucherForm>) -> laravel::Result<Redirect> {
    form.validate_business_rules()?;

    create!(Voucher {
        code: &form.code,
        name: form.name.trim(),
        voucher_type: form.voucher_type,
        value: form.value,
        min_spend: form.min_spend.unwrap_or(0),
        max_discount: form.max_discount(),
        starts_at: form.starts_at,
        ends_at: form.ends_at,
        usage_limit: form.usage_limit,
        is_active: form.is_active.unwrap_or(false),
    })
    .await?;

    inertia::flash("success", "Voucher berhasil ditambahkan.")?;

    Ok(redirect!(index))
}

pub async fn edit(voucher: Voucher) -> laravel::Result<Page> {
    let voucher = json!({
        "id": voucher.id,
        "code": voucher.code,
        "name": voucher.name,
        "type": voucher.voucher_type,
        "value": voucher.value,
        "value_label": voucher.value_label(),
        "min_spend": voucher.min_spend,
        "max_discount": voucher.max_discount,
        "starts_at": voucher.starts_at.map(|date| date.to_string()),
        "ends_at": voucher.ends_at.map(|date| date.to_string()),
        "usage_limit": voucher.usage_limit,
        "used_count": voucher.used_count,
        "is_active": voucher.is_active,
    });

    Ok(inertia::render("Vouchers/Edit", props! { voucher }))
}

pub async fn update(voucher: Voucher, Valid(form): Valid<VoucherForm>) -> laravel::Result<Redirect> {
    form.validate_business_rules()?;

    update!(Voucher::query().filter(Voucher::id.eq(voucher.id)) {
        code: &form.code,
        name: form.name.trim(),
        voucher_type: form.voucher_type,
        value: form.value,
        min_spend: form.min_spend.unwrap_or(0),
        max_discount: form.max_discount(),
        starts_at: form.starts_at,
        ends_at: form.ends_at,
        usage_limit: form.usage_limit,
        is_active: form.is_active.unwrap_or(false),
    })
    .await?;

    inertia::flash("success", "Voucher berhasil diperbarui.")?;

    Ok(redirect!(index))
}

pub async fn destroy(voucher: Voucher) -> laravel::Result<Redirect> {
    let code = voucher.code.clone();
    voucher.delete().await?;

    inertia::flash("success", format!("Voucher {code} berhasil dihapus."))?;

    Ok(redirect!(index))
}

#[laravel::query]
pub struct CheckVoucherQuery {
    #[validate(max_length(32))]
    pub code: Option<String>,
    #[validate(min_value(0))]
    pub spend: Option<i64>,
}

/// Checks a voucher code from the cashier screen for a spend of a given size.
pub async fn check(Query(query): Query<CheckVoucherQuery>) -> laravel::Result<Response> {
    let Some(code) = query.code.as_deref().map(str::trim).filter(|code| !code.is_empty()) else {
        return Ok(rejected("Kode voucher wajib diisi."));
    };

    let Some(spend) = query.spend else {
        return Ok(rejected("Nominal belanja wajib diisi."));
    };

    let voucher = Voucher::query()
        .filter(Voucher::code.eq(Voucher::normalize_code(code)))
        .first()
        .await?;

    let Some(voucher) = voucher else {
        return Ok(rejected("Kode voucher tidak ditemukan."));
    };

    if let Some(reason) = voucher.unavailable_reason(spend, StoreClock::load().await?.today()) {
        return Ok(rejected(&reason));
    }

    Ok(Json(json!({
        "code": voucher.code,
        "name": voucher.name,
        "type": voucher.voucher_type,
        "value": voucher.value,
        "min_spend": voucher.min_spend,
        "max_discount": voucher.max_discount,
        "discount": voucher.discount_for(spend),
    }))
    .into_response())
}

fn rejected(message: &str) -> Response {
    (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "message": message }))).into_response()
}
