# POS Rust

[English](README.md) | Bahasa Indonesia

[![CI](https://github.com/sulaksana23/pos-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/sulaksana23/pos-rust/actions/workflows/ci.yml)
[![Versi](https://img.shields.io/badge/versi-0.7.0-0891b2)](CHANGELOG.md)

Aplikasi kasir untuk kafe dan restoran: kasir, pesan mandiri lewat QR meja, layar dapur, stok, pembelian, dan laporan. Dibuat dengan Laravel for Rust, React, dan PostgreSQL.

Versi PHP ada di [cabang `php-laravel` pada repositori pos](https://github.com/sulaksana23/pos/tree/php-laravel).

![Layar kasir dengan menu dan keranjang](docs/images/kasir.png)

[Fitur](#fitur) | [Alur](#alur) | [Mulai cepat](#mulai-cepat) | [Teknologi](#teknologi) | [Batas saat ini](#batas-saat-ini)

*Semua nama, transaksi, dan angka di tangkapan layar adalah data contoh.*

## Fitur

### Kasir

Dine-in, takeaway, dan delivery, dengan varian, catatan, diskon, voucher, poin member, dan PPN. Pembayaran bisa tunai, QRIS, transfer, kartu, atau gabungan. Pesanan yang belum dibayar bisa disimpan, dipindah meja, digabung, atau dipisah.

![Struk setelah pembayaran](docs/images/struk.png)

### Mulai dari toko kosong

Dashboard menampilkan langkah awal sampai penjualan pertama tercatat. Produk bisa dimasukkan sekaligus dari Excel lewat CSV, dan file yang sama bisa diekspor lagi untuk mengubah harga banyak barang.

![Langkah awal di Dashboard](docs/images/langkah-awal.png)

![Impor produk dari CSV](docs/images/impor-produk.png)

### Barcode dan harga grosir

Pindai barang dengan alat pemindai USB atau Bluetooth untuk memasukkannya ke keranjang. Label barcode dicetak dari halaman Produk. Harga grosir berlaku sendiri begitu jumlahnya tercapai.

![Lembar label barcode](docs/images/label.png)

### Kasbon

Catat sebagian atau seluruh belanja sebagai kasbon pelanggan, terima cicilannya, lalu kirim pengingat atau struk lewat WhatsApp. Hanya uang yang sudah dibayar yang masuk arus kas dan tutup kasir.

![Pelanggan yang masih punya kasbon](docs/images/kasbon.png)

### Pesan mandiri lewat QR

Pelanggan memindai QR di meja, memilih menu dan varian, lalu memantau status pesanannya. Pembayaran tetap di kasir.

![Menu, pilihan varian, dan status pesanan di ponsel](docs/images/pesan-mandiri.png)

![Kartu QR meja siap cetak](docs/images/qr.png)

### Cabang

Kelola beberapa toko dari satu aplikasi. Stok, kas, meja, dan jam toko terpisah per cabang, sedangkan produk dan pelanggan dipakai bersama. Harga produk bisa berbeda per cabang. Kiriman stok baru masuk setelah cabang tujuan menghitung barangnya, dan kekurangannya tercatat.

![Laporan semua cabang](docs/images/cabang.png)

![Kirim stok antarcabang](docs/images/kirim-stok.png)

### Shift kasir

Setiap kasir membuka shift dengan uang awal dan menutupnya dengan uang yang dihitung. Selisihnya langsung terlihat per orang.

![Shift kasir yang sedang berjalan](docs/images/shift.png)

### Kedaluwarsa

Catat tanggal saat barang datang, lihat yang sudah atau hampir lewat, dan keluarkan dari stok. Sisa per tanggal adalah perkiraan dengan anggapan barang terlama terjual lebih dulu.

![Barang yang sudah dan hampir kedaluwarsa](docs/images/kedaluwarsa.png)

### Dapur

Tiket bergerak dari antri, dimasak, siap, sampai selesai, dan muncul sendiri saat ada pesanan baru.

![Papan tiket dapur](docs/images/dapur.png)

### Meja dan reservasi

Lihat meja yang terisi atau dipesan, dan catat reservasi.

![Daftar meja dengan pesanan dan reservasi](docs/images/meja.png)

### Dashboard dan laporan

Penjualan, laba, produk terlaris, arus kas, dan ekspor CSV.

![Dashboard](docs/images/dashboard.png)

![Laporan penjualan](docs/images/laporan.png)

### Retur, tukar, dan void

Stok, voucher, dan poin disesuaikan otomatis.

![Detail transaksi dengan retur, tukar, dan void](docs/images/detail.png)

### Pembelian dan tutup kasir

Catat pembelian ke supplier dan hutangnya, lalu cocokkan uang di laci setiap hari.

![Tutup kasir harian](docs/images/tutup-kasir.png)

<details>
<summary>Layar lainnya</summary>

![Reservasi](docs/images/reservasi.png)

![Produk](docs/images/produk.png)

![Varian dan tambahan](docs/images/varian.png)

![Voucher](docs/images/voucher.png)

![Arus kas](docs/images/arus-kas.png)

![Pembelian](docs/images/pembelian.png)

![Halaman masuk](docs/images/login.png)

![Pelanggan dan poin](docs/images/pelanggan.png)

![Kategori](docs/images/kategori.png)

![Penyesuaian stok](docs/images/stok.png)

![Supplier](docs/images/supplier.png)

![Beban operasional](docs/images/beban.png)

![Pengguna](docs/images/pengguna.png)

![Pengaturan toko dan printer](docs/images/pengaturan.png)

![Log aktivitas](docs/images/log-aktivitas.png)

![Backup](docs/images/backup.png)

</details>

Tersedia juga: penyesuaian stok dengan impor dan ekspor CSV, printer termal ESC/POS, log aktivitas, backup terjadwal, pengguna dengan peran admin dan kasir, serta pemasangan ke layar utama (PWA).

### Hak akses

| Bagian | Admin | Kasir |
| --- | --- | --- |
| Dashboard, kasir, pesanan terbuka, reservasi, dapur | Ya | Ya |
| Pelanggan dan pembayaran kasbon | Ya | Ya |
| Cabang | Semua, bisa berpindah | Cabangnya sendiri |
| Cabang baru, kirim stok, harga per cabang | Ya | Tidak |
| Terima kiriman stok | Ya | Ya |
| Shift kasir | Semua | Miliknya sendiri |
| Riwayat transaksi | Semua | Miliknya sendiri |
| Void, retur, dan tukar barang | Ya | Tidak |
| Produk, stok, kedaluwarsa, supplier, dan pembelian | Ya | Tidak |
| Laporan, beban, dan tutup kasir | Ya | Tidak |
| Pengguna, pengaturan, log, dan backup | Ya | Tidak |

## Alur

Pesan mandiri dari meja sampai dibayar:

![Alur pesan mandiri](docs/diagram/id/pesan-mandiri.png)

<details>
<summary>Penjualan di kasir</summary>

![Penjualan di kasir](docs/diagram/id/penjualan.png)

</details>

<details>
<summary>Status tiket dapur</summary>

![Status tiket dapur](docs/diagram/id/tiket-dapur.png)

</details>

<details>
<summary>Retur, tukar, dan void</summary>

![Retur, tukar, dan void](docs/diagram/id/retur-void.png)

</details>

<details>
<summary>Pembelian dan tutup kasir</summary>

![Pembelian dan tutup kasir](docs/diagram/id/pembelian-tutup-kasir.png)

</details>

<details>
<summary>Arsitektur</summary>

![Arsitektur](docs/diagram/id/arsitektur.png)

</details>

Semua diagram bisa diedit di [draw.io](https://app.diagrams.net) lewat [pos-rust.drawio](docs/diagram/pos-rust.drawio).

## Mulai cepat

Perlu Rust 1.99 atau lebih baru, Node.js 22.18 atau lebih baru, dan PostgreSQL.

```sh
git clone https://github.com/sulaksana23/pos-rust.git
cd pos-rust
npm install
cp .env.example .env            # sesuaikan DATABASE_URL
cargo run -- key:generate
cargo run -- migrate
cargo run -- db:seed            # data contoh, hanya untuk komputer sendiri
npm run dev                     # http://localhost:8000
```

Masuk dengan `admin@pos.test` dan kata sandi `password`.

> **Jangan jalankan `db:seed` di server sungguhan.** Perintah itu membuat akun admin dengan kata sandi yang tertulis di sini. Tanpa data contoh, akun pertama yang mendaftar di `/register` menjadi admin, lalu pendaftaran tertutup. Untuk mengosongkan data contoh di komputer sendiri, jalankan `cargo run -- migrate:fresh`; perintah ini menghapus semua data.

| Perintah | Fungsi |
| --- | --- |
| `cargo run -- reverb:start` | Menjalankan kabar langsung untuk layar dapur |
| `cargo run -- schedule:work` | Menjalankan backup harian terjadwal |
| `cargo test` | Menjalankan 206 tes; perlu PostgreSQL |
| `cargo clippy --all-targets` | Memeriksa kode Rust |
| `npm run check` | Memeriksa format dan tipe tampilan |
| `npm run build` | Membangun tampilan untuk produksi |
| `cargo run -- pos:backup` | Membuat backup |
| `cargo run -- pos:restore <file>` | Memulihkan backup; mengganti semua data saat ini |

## Teknologi

| Bagian | Dipakai |
| --- | --- |
| Server | Rust, Laravel for Rust 0.5 |
| Tampilan | React, Inertia, TypeScript, Tailwind CSS |
| Basis data | PostgreSQL |
| Kabar langsung | Reverb (WebSocket) |

| Folder | Isi |
| --- | --- |
| `src/actions/` | Aturan bisnis: penjualan, pesanan, dapur, retur, laporan |
| `src/http/handlers/` | Penanganan halaman dan formulir |
| `src/models/` | Model basis data |
| `resources/js/pages/` | Halaman React |
| `database/` | Migrasi dan data contoh |
| `tests/` | Tes tiap fitur |

## Batas saat ini

- **Zona waktu.** Pilihannya WIB, WITA, dan WIT. Setiap cabang bisa memakai zonanya sendiri; bila kosong, mengikuti menu Pengaturan. Bawaannya WITA dan bisa diganti lewat `POS_TIMEZONE`.
- **WhatsApp** terbuka dengan pesan yang sudah terisi; petugas menekan kirim sendiri.
- **QRIS, transfer, dan kartu** dicatat manual oleh kasir. Belum ada sambungan ke penyedia pembayaran.

## Lisensi

[MIT](LICENSE.md)
