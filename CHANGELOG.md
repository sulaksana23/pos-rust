# Changelog

Nomor versi mengikuti [Semantic Versioning](https://semver.org/).

## 0.2.0 - 2026-12-26

### Baru

- Zona waktu toko (WIB, WITA, WIT) di menu Pengaturan. Berlaku untuk struk, nomor struk, dashboard, laporan, tutup kasir, dapur, voucher, reservasi, pembelian, log, dan backup.
- Menu untuk Penyesuaian Stok, Pengguna, Catatan Aktivitas, Backup, dan Pengaturan.
- Nomor versi tampil di menu samping dan halaman Pengaturan.

### Diperbaiki

- Penjualan dini hari tidak lagi masuk ke laporan hari sebelumnya.
- Menu bawah di HP bisa digeser, sehingga semua menu terjangkau.

### Saat memperbarui

- Zona waktu bawaan adalah WITA. Pilih WIB atau WIT di Pengaturan bila perlu, atau isi `POS_TIMEZONE` di `.env`.
- `POS_BACKUP_TIME` sekarang memakai jam toko, sebelumnya UTC.
- Data lama tidak berubah. Penjualan lama ditampilkan dengan jam toko, jadi angka harian di laporan lama bisa bergeser. Nomor struk dan tutup kasir yang sudah tersimpan tetap sama.

## 0.1.0

- Versi pertama: kasir, dapur, meja, pesan mandiri lewat QR, stok, pembelian, laporan, dan tutup kasir.
