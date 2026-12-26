use laravel::db::Json;
use laravel::model::{BelongsTo, create, model};
use laravel::time::Timestamp;
use serde_json::Value;

use crate::models::User;

/// Sensitive actions recorded in the audit log.
pub const ACTIONS: [(&str, &str); 18] = [
    ("transaction.void", "Void transaksi"),
    ("transaction.return", "Retur barang"),
    ("transaction.exchange", "Tukar barang"),
    ("open_bill.delete", "Hapus pesanan terbuka"),
    ("cash_closing.create", "Tutup kasir"),
    ("shift.close", "Tutup shift"),
    ("debt.payment", "Bayar kasbon"),
    ("product.price_change", "Ubah harga produk"),
    ("product.delete", "Hapus produk"),
    ("user.create", "Tambah pengguna"),
    ("user.update", "Ubah pengguna"),
    ("user.delete", "Hapus pengguna"),
    ("settings.update", "Ubah pengaturan"),
    ("branch.create", "Tambah cabang"),
    ("branch.update", "Ubah cabang"),
    ("purchase.cancel", "Batalkan pembelian"),
    ("backup.create", "Buat backup"),
    ("backup.download", "Unduh backup"),
];

#[model]
pub struct ActivityLog {
    pub id: u64,
    pub user_id: Option<u64>,
    pub action: String,
    pub subject_type: Option<String>,
    pub subject_id: Option<u64>,
    pub description: String,
    pub properties: Option<Json<Value>>,
    pub ip_address: Option<String>,
    pub created_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

impl ActivityLog {
    pub fn action_label(&self) -> String {
        ACTIONS
            .iter()
            .find(|(action, _)| *action == self.action)
            .map(|(_, label)| (*label).to_owned())
            .unwrap_or_else(|| self.action.clone())
    }

    /// Records one sensitive action. `subject` is the affected model's table name and key.
    pub async fn record(
        user_id: Option<u64>,
        ip_address: Option<&str>,
        action: &str,
        description: impl Into<String>,
        subject: Option<(&str, u64)>,
        properties: Option<Value>,
    ) -> laravel::Result<ActivityLog> {
        create!(ActivityLog {
            user_id,
            action,
            subject_type: subject.map(|(kind, _)| kind.to_owned()),
            subject_id: subject.map(|(_, id)| id),
            description: description.into(),
            properties: properties.map(Json),
            ip_address: ip_address.map(str::to_owned),
            created_at: laravel::now().timestamp(),
        })
        .await
    }
}
