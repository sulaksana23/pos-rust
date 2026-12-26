use laravel::config::Section;
use laravel::numeric::Decimal;

#[derive(Debug, Clone, Section)]
pub struct Pos {
    /// The tax (PPN) percentage the cashier screen starts with; cashiers may change it per sale.
    #[env("POS_TAX_RATE", default = Decimal::from(0))]
    pub tax_rate: Decimal,

    /// Opens public registration even after the first (admin) account exists.
    #[env("POS_ALLOW_REGISTRATION", default = false)]
    pub allow_registration: bool,

    /// Shop time zone until one is chosen on the settings screen.
    #[env("POS_TIMEZONE", default = "Asia/Makassar".to_owned())]
    pub timezone: String,

    /// Hour of the daily automatic backup, in HH:MM shop time.
    #[env("POS_BACKUP_TIME", default = "23:30".to_owned())]
    pub backup_time: String,

    /// How many recent backup files to keep.
    #[env("POS_BACKUP_KEEP", default = 14)]
    pub backup_keep: i64,

    /// Directory holding backup files; defaults to storage/app/backups.
    #[env("POS_BACKUP_PATH")]
    pub backup_path: Option<String>,
}
