# Changelog

Nomor versi mengikuti [Semantic Versioning](https://semver.org/).

## 0.7.0 - 2026-12-26

### Baru

- Impor produk dari Excel lewat file CSV. Produk baru ditambahkan dan yang sudah ada diperbarui berdasarkan SKU. Kategori yang belum ada dibuat otomatis.
- Semua baris diperiksa dulu. Bila ada yang salah, tidak ada yang disimpan dan nomor barisnya ditampilkan.
- Ekspor semua produk ke file yang sama, untuk diubah lalu diimpor lagi.
- Langkah awal di Dashboard untuk toko baru: data toko, produk, akun kasir, dan penjualan pertama. Hilang setelah ada penjualan.

### Diperbaiki

- Impor stok kini membaca CSV dari Excel berbahasa Indonesia, yang memakai titik koma.

### Perlu diketahui

- Stok produk yang sudah ada tidak berubah lewat impor produk; pakai Penyesuaian Stok agar alasannya tercatat.

## 0.6.0 - 2026-12-26

### Baru

- Kiriman stok harus diterima dulu. Stok keluar dari cabang asal saat dikirim, dan baru masuk setelah cabang tujuan menghitung barangnya. Kekurangannya tercatat di kiriman dan di riwayat stok.
- Kasir bisa menerima kiriman untuk cabangnya, dengan pemberitahuan di Dashboard. Mengirim dan membatalkan tetap khusus admin.
- Kiriman yang belum diterima bisa dibatalkan; stok dan tanggal kedaluwarsanya kembali.
- Harga per cabang untuk kasir, pesanan tersimpan, dan pesanan lewat QR meja, diisi di halaman edit produk. Yang kosong mengikuti harga jual biasa.

### Perlu diketahui

- Barang di jalan tidak masuk stok cabang mana pun, tetapi tetap dihitung dalam harga beli rata-rata.
- Harga grosir berlaku di cabang selama lebih murah dari harga cabang itu.
- Bila ada yang kurang, tanggal kedaluwarsa terlama dianggap sampai lebih dulu.
- Cabang yang masih punya kiriman belum diterima tidak bisa dinonaktifkan.

### Saat memperbarui

- Buat backup dulu, lalu jalankan `laravel migrate` dan `npm run build`. Kiriman lama dianggap sudah diterima. Setelah itu buat backup baru.

## 0.5.0 - 2026-12-26

### Baru

- Beberapa cabang dalam satu aplikasi. Stok, penjualan, dapur, meja, reservasi, shift, tutup kasir, beban, pembelian, dan kedaluwarsa dihitung per cabang. Produk, harga, pelanggan, kasbon, voucher, dan supplier dipakai bersama.
- Setiap cabang bisa punya alamat, telepon, printer, dan zona waktu sendiri. Yang kosong mengikuti Pengaturan.
- Kasir bekerja di cabangnya sendiri. Admin berpindah cabang lewat pilihan di atas halaman.
- Kirim Stok antarcabang, lengkap dengan tanggal kedaluwarsanya.
- Laporan Penjualan menampilkan omzet dan beban semua cabang.

### Diperbaiki

- Meja kini bisa diubah tanpa mengganti nomornya.

### Perlu diketahui

- Data yang sudah ada masuk ke cabang pertama, bernama "Pusat". Namanya bisa diganti di menu Cabang.
- Toko dengan satu cabang tidak perlu mengubah apa pun; pilihan cabang baru muncul setelah cabang kedua ditambahkan.
- Harga beli rata-rata dihitung dari stok semua cabang, karena harga dipakai bersama.

### Saat memperbarui

- Buat backup dulu, lalu jalankan `laravel migrate`. Setelah itu buat backup baru, karena backup lama belum memuat data cabang.

## 0.4.0 - 2026-12-26

### Baru

- Shift per kasir: uang awal, uang masuk dan keluar laci, lalu selisih saat shift ditutup. Di Pengaturan, kasir bisa diwajibkan membuka shift sebelum mencatat penjualan.
- Tanggal kedaluwarsa per barang masuk, diisi saat membuat atau menerima pembelian, atau untuk stok yang sudah ada.
- Halaman Kedaluwarsa untuk melihat dan membuang barang yang lewat tanggal, dengan peringatan di Dashboard dan tanda di layar Kasir.

### Perlu diketahui

- Sisa stok per tanggal adalah perkiraan: barang dengan tanggal terlama dianggap terjual lebih dulu.
- Uang masuk dan keluar laci hanya memengaruhi shift, tidak masuk Tutup Kasir harian atau Arus Kas.

### Saat memperbarui

- Buat backup dulu, lalu jalankan `laravel migrate`.

## 0.3.0 - 2026-12-26

### Baru

- Barcode produk: pindai langsung di layar Kasir, dan cetak label dari halaman Produk.
- Kasbon pelanggan: metode bayar Kasbon, cicilan, daftar utang, dan pengingat WhatsApp.
- Harga grosir per produk, berlaku otomatis mulai jumlah tertentu.
- Struk bisa dikirim lewat WhatsApp dari layar Kasir dan detail transaksi.

### Diperbaiki

- Tutup kasir kini menghitung retur tunai dari penjualan hari sebelumnya dan pembayaran tunai ke supplier.
- Laporan metode bayar kini mengurangi tunai dengan retur tunai.
- Di HP, nomor pelanggan di halaman Kasbon tidak lagi menempel ke jumlah utangnya.

### Saat memperbarui

- Buat backup dulu, lalu jalankan `laravel migrate`.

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
