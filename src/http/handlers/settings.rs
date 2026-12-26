use laravel::inertia::{self, Page, props};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules};
use serde_json::{Map, Value, json};

use crate::models::setting::TIMEZONES;
use crate::models::{ActivityLog, Setting, User};

/// Every key managed on the settings screen, in the order they are stored.
const KEYS: [&str; 14] = [
    "store_name",
    "store_address",
    "store_phone",
    "receipt_footer",
    "timezone",
    "require_shift",
    "default_tax_rate",
    "loyalty_earn_per",
    "loyalty_point_value",
    "printer_enabled",
    "printer_host",
    "printer_port",
    "printer_paper_width",
    "printer_auto_kitchen",
];

#[laravel::input]
#[validate(authenticated, rules = Self::rules)]
pub struct SettingForm {
    #[validate(required, max_length(100))]
    pub store_name: String,
    #[validate(max_length(255))]
    pub store_address: Option<String>,
    #[validate(max_length(30))]
    pub store_phone: Option<String>,
    #[validate(max_length(255))]
    pub receipt_footer: Option<String>,
    #[validate(required, one_of(["Asia/Jakarta", "Asia/Makassar", "Asia/Jayapura"]))]
    pub timezone: String,
    pub require_shift: Option<bool>,
    #[validate(required, min_value(0), max_value(100))]
    pub default_tax_rate: Decimal,
    #[validate(min_value(0), max_value(100_000_000))]
    pub loyalty_earn_per: Option<i64>,
    #[validate(min_value(0), max_value(100_000_000))]
    pub loyalty_point_value: Option<i64>,
    pub printer_enabled: Option<bool>,
    #[validate(max_length(255))]
    pub printer_host: Option<String>,
    #[validate(min_value(1), max_value(65535))]
    pub printer_port: Option<i64>,
    #[validate(one_of(["58", "80"]))]
    pub printer_paper_width: Option<String>,
    pub printer_auto_kitchen: Option<bool>,
}

impl SettingForm {
    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let host = Rule::regex(r"^[A-Za-z0-9.\-:]+$")
            .map_err(|error| laravel::Error::msg(error.to_string()))?
            .message("Alamat IP/host printer tidak valid.");
        let required = Rule::required_if_accepted("printer_enabled")
            .message("Alamat IP printer wajib diisi bila printer thermal diaktifkan.");

        Ok(rules.field("printer_host", [required, host]))
    }

    fn cleaned(value: &Option<String>) -> String {
        value.as_deref().map(str::trim).unwrap_or("").to_owned()
    }

    /// The settings ready to store: all strings, trimmed, booleans as "1"/"0".
    fn settings(&self) -> Vec<(&'static str, String)> {
        vec![
            ("store_name", self.store_name.trim().to_owned()),
            ("store_address", Self::cleaned(&self.store_address)),
            ("store_phone", Self::cleaned(&self.store_phone)),
            ("receipt_footer", Self::cleaned(&self.receipt_footer)),
            ("timezone", self.timezone.clone()),
            (
                "require_shift",
                if self.require_shift.unwrap_or(false) { "1" } else { "0" }.to_owned(),
            ),
            ("default_tax_rate", self.default_tax_rate.normalized().to_string()),
            ("loyalty_earn_per", self.loyalty_earn_per.unwrap_or(0).to_string()),
            ("loyalty_point_value", self.loyalty_point_value.unwrap_or(0).to_string()),
            (
                "printer_enabled",
                if self.printer_enabled.unwrap_or(false) {
                    "1"
                } else {
                    "0"
                }
                .to_owned(),
            ),
            ("printer_host", Self::cleaned(&self.printer_host)),
            ("printer_port", self.printer_port.unwrap_or(9100).to_string()),
            (
                "printer_paper_width",
                self.printer_paper_width.clone().unwrap_or_else(|| "80".to_owned()),
            ),
            (
                "printer_auto_kitchen",
                if self.printer_auto_kitchen.unwrap_or(false) {
                    "1"
                } else {
                    "0"
                }
                .to_owned(),
            ),
        ]
    }
}

pub async fn edit() -> laravel::Result<Page> {
    let receipt_footer = Setting::get("receipt_footer")
        .await?
        .unwrap_or_else(|| "Terima kasih sudah berbelanja!".to_owned());

    let settings = json!({
        "store_name": Setting::store_name().await?,
        "store_address": Setting::get("store_address").await?.unwrap_or_default(),
        "store_phone": Setting::get("store_phone").await?.unwrap_or_default(),
        "receipt_footer": receipt_footer,
        "timezone": Setting::timezone().await?,
        "require_shift": Setting::require_shift().await?,
        "default_tax_rate": Setting::default_tax_rate().await?.normalized().to_string(),
        "loyalty_earn_per": Setting::loyalty_earn_per().await?,
        "loyalty_point_value": Setting::loyalty_point_value().await?,
        "printer_enabled": Setting::printer_enabled().await?,
        "printer_host": Setting::printer_host().await?,
        "printer_port": Setting::printer_port().await?,
        "printer_paper_width": Setting::printer_paper_width().await?.to_string(),
        "printer_auto_kitchen": Setting::printer_auto_kitchen().await?,
    });

    Ok(inertia::render(
        "Settings/Edit",
        props! {
            settings,
            keys => KEYS,
            timezones => TIMEZONES.map(|(value, label)| json!({ "value": value, "label": label })),
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<SettingForm>,
) -> laravel::Result<Redirect> {
    let mut before: Map<String, Value> = Map::new();

    for key in KEYS {
        before.insert(key.to_owned(), json!(Setting::get(key).await?.unwrap_or_default()));
    }

    let settings = form.settings();

    for (key, value) in &settings {
        Setting::set(key, value).await?;
    }

    let mut changed: Vec<String> = Vec::new();
    let mut diff_before: Map<String, Value> = Map::new();
    let mut diff_after: Map<String, Value> = Map::new();

    for (key, value) in &settings {
        let previous = before.get(*key).and_then(Value::as_str).unwrap_or_default().to_owned();

        if &previous != value {
            changed.push((*key).to_owned());
            diff_before.insert((*key).to_owned(), json!(previous));
            diff_after.insert((*key).to_owned(), json!(value));
        }
    }

    if !changed.is_empty() {
        ActivityLog::record(
            Some(user.id),
            None,
            "settings.update",
            "Ubah pengaturan toko",
            None,
            Some(json!({ "before": diff_before, "after": diff_after })),
        )
        .await?;
    }

    inertia::flash("success", "Pengaturan toko berhasil disimpan.")?;

    Ok(Redirect::to("/settings"))
}
