use laravel::model::{create, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use crate::config::pos::Pos;

/// Key/value store for the shop's runtime settings (store name, tax, loyalty, printer).
#[model]
pub struct Setting {
    pub id: u64,
    pub key: String,
    pub value: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// The Indonesian time zones offered on the settings screen.
pub const TIMEZONES: [(&str, &str); 3] = [
    ("Asia/Jakarta", "WIB (Jakarta)"),
    ("Asia/Makassar", "WITA (Makassar, Bali)"),
    ("Asia/Jayapura", "WIT (Jayapura)"),
];

impl Setting {
    pub async fn get(key: &str) -> laravel::Result<Option<String>> {
        let setting = Setting::query().filter(Setting::key.eq(key)).first().await?;

        Ok(setting.and_then(|setting| setting.value))
    }

    pub async fn set(key: &str, value: &str) -> laravel::Result<()> {
        Setting::update_or_create(Setting::key.eq(key), create!(Setting { value, .. })).await?;

        Ok(())
    }

    pub async fn store_name() -> laravel::Result<String> {
        let name = match Setting::get("store_name").await? {
            Some(name) => name.trim().to_owned(),
            None => laravel::config().app.name.clone(),
        };

        Ok(if name.is_empty() { "POS".to_owned() } else { name })
    }

    pub async fn default_tax_rate() -> laravel::Result<Decimal> {
        let configured = Setting::get("default_tax_rate").await?;
        let from_store = configured.and_then(|value| value.trim().parse::<Decimal>().ok());

        Ok(from_store.unwrap_or_else(|| laravel::config().section::<Pos>().tax_rate.clone()))
    }

    pub async fn timezone() -> laravel::Result<String> {
        let chosen = Setting::get("timezone")
            .await?
            .filter(|zone| TIMEZONES.iter().any(|(name, _)| name == zone));

        Ok(chosen.unwrap_or_else(|| laravel::config().section::<Pos>().timezone.clone()))
    }

    /// Rupiah of net spend that earns one loyalty point; 0 disables earning.
    pub async fn loyalty_earn_per() -> laravel::Result<i64> {
        Ok(Self::whole_number("loyalty_earn_per").await?.unwrap_or(0).max(0))
    }

    /// Rupiah discount for each redeemed point; 0 disables redeeming.
    pub async fn loyalty_point_value() -> laravel::Result<i64> {
        Ok(Self::whole_number("loyalty_point_value").await?.unwrap_or(0).max(0))
    }

    pub async fn printer_enabled() -> laravel::Result<bool> {
        Ok(Setting::get("printer_enabled").await?.as_deref() == Some("1"))
    }

    pub async fn printer_host() -> laravel::Result<String> {
        Ok(Setting::get("printer_host")
            .await?
            .unwrap_or_default()
            .trim()
            .to_owned())
    }

    pub async fn printer_port() -> laravel::Result<u16> {
        Ok(Self::whole_number("printer_port")
            .await?
            .and_then(|port| u16::try_from(port).ok())
            .filter(|port| *port >= 1)
            .unwrap_or(9100))
    }

    pub async fn printer_paper_width() -> laravel::Result<u16> {
        Ok(if Setting::get("printer_paper_width").await?.as_deref() == Some("58") {
            58
        } else {
            80
        })
    }

    pub async fn printer_line_chars() -> laravel::Result<usize> {
        Ok(if Self::printer_paper_width().await? == 58 {
            32
        } else {
            48
        })
    }

    pub async fn printer_auto_kitchen() -> laravel::Result<bool> {
        Ok(Setting::get("printer_auto_kitchen").await?.as_deref() == Some("1"))
    }

    pub async fn require_shift() -> laravel::Result<bool> {
        Ok(Setting::get("require_shift").await?.as_deref() == Some("1"))
    }

    async fn whole_number(key: &str) -> laravel::Result<Option<i64>> {
        Ok(Setting::get(key)
            .await?
            .and_then(|value| value.trim().parse::<i64>().ok()))
    }
}
