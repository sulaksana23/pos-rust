# POS Rust

English | [Bahasa Indonesia](README.id.md)

[![CI](https://github.com/sulaksana23/pos-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/sulaksana23/pos-rust/actions/workflows/ci.yml)
[![Version](https://img.shields.io/badge/version-0.7.0-0891b2)](CHANGELOG.md)

A point of sale for cafes and restaurants: cashier, table QR ordering, kitchen board, stock, purchasing and reports. Built with Laravel for Rust, React and PostgreSQL. The interface is in Indonesian.

The PHP version is on the [`php-laravel` branch of pos](https://github.com/sulaksana23/pos/tree/php-laravel).

![Cashier screen with menu and basket](docs/images/kasir.png)

[Features](#features) | [Flow](#flow) | [Quick start](#quick-start) | [Technology](#technology) | [Current limits](#current-limits)

*Every name, sale and figure in these screenshots is sample data.*

## Features

### Cashier

Dine-in, takeaway and delivery, with options, notes, discounts, vouchers, member points and tax. Take cash, QRIS, transfer, card or a mix. Unpaid orders can be saved, moved to another table, merged or split.

![Receipt after payment](docs/images/struk.png)

### Starting from an empty shop

The dashboard lists the first steps until the first sale is recorded. Products can be brought in all at once from Excel as a CSV file, and the same file can be exported again to change many prices.

![First steps on the dashboard](docs/images/langkah-awal.png)

![Importing products from CSV](docs/images/impor-produk.png)

### Barcodes and wholesale prices

Scan a product with a USB or Bluetooth scanner to add it to the basket. Print barcode labels from the Products page. A wholesale price applies by itself once the basket reaches its quantity.

![Barcode label sheet](docs/images/label.png)

### Store credit (kasbon)

Put all or part of a sale on a customer's tab, record payments, and send a reminder or a receipt over WhatsApp. Only money that was actually paid counts in cash flow and cash closing.

![Customers with unpaid store credit](docs/images/kasbon.png)

### Table QR ordering

Customers scan the QR code on their table, choose items and options, and follow the order status. They pay at the counter.

![Menu, options and order status on a phone](docs/images/pesan-mandiri.png)

![Table QR card ready to print](docs/images/qr.png)

### Branches

Run several shops from one app. Stock, cash, tables and local time are kept per branch, while products and customers are shared. A branch can set its own price for a product. Stock sent to another branch enters only after that branch counts it, and any shortage is recorded.

![Report across every branch](docs/images/cabang.png)

![Sending stock to another branch](docs/images/kirim-stok.png)

### Cashier shifts

Each cashier opens a shift with a starting float and closes it with the cash they counted. The difference shows per person.

![A cashier shift in progress](docs/images/shift.png)

### Expiry dates

Record dates as goods arrive, see what has expired or soon will, and take it out of stock. The quantity left per date is an estimate that assumes the oldest goods sell first.

![Expired and soon to expire goods](docs/images/kedaluwarsa.png)

### Kitchen

Tickets move from queued to cooking, ready and done, and new orders appear by themselves.

![Kitchen ticket board](docs/images/dapur.png)

### Tables and reservations

See which tables are occupied or reserved, and record bookings.

![Tables with open orders and reservations](docs/images/meja.png)

### Dashboard and reports

Sales, profit, best sellers, cash flow and CSV export.

![Dashboard](docs/images/dashboard.png)

![Sales report](docs/images/laporan.png)

### Returns, exchanges and voids

Stock, vouchers and points adjust automatically.

![Sale detail with return, exchange and void](docs/images/detail.png)

### Purchasing and cash closing

Record supplier purchases and what you owe, then match the cash drawer each day.

![Daily cash closing](docs/images/tutup-kasir.png)

<details>
<summary>More screens</summary>

![Reservations](docs/images/reservasi.png)

![Products](docs/images/produk.png)

![Options and extras](docs/images/varian.png)

![Voucher](docs/images/voucher.png)

![Cash flow](docs/images/arus-kas.png)

![Purchases](docs/images/pembelian.png)

![Sign in](docs/images/login.png)

![Customers and points](docs/images/pelanggan.png)

![Categories](docs/images/kategori.png)

![Stock adjustments](docs/images/stok.png)

![Suppliers](docs/images/supplier.png)

![Operating expenses](docs/images/beban.png)

![Users](docs/images/pengguna.png)

![Store and printer settings](docs/images/pengaturan.png)

![Activity log](docs/images/log-aktivitas.png)

![Backup](docs/images/backup.png)

</details>

Also included: stock adjustments with CSV import and export, ESC/POS thermal printing, an activity log, scheduled backups, administrator and cashier roles, and home-screen install (PWA).

### Access

| Area | Administrator | Cashier |
| --- | --- | --- |
| Dashboard, cashier, open bills, reservations, kitchen | Yes | Yes |
| Customers and store credit payments | Yes | Yes |
| Branches | All, can switch | Their own |
| New branches, sending stock, branch prices | Yes | No |
| Receive stock sent to the branch | Yes | Yes |
| Cashier shifts | All | Own only |
| Sales history | All | Their own |
| Voids, returns and exchanges | Yes | No |
| Products, stock, expiry dates, suppliers and purchases | Yes | No |
| Reports, expenses and cash closing | Yes | No |
| Users, settings, log and backups | Yes | No |

## Flow

From scanning the table code to payment:

![Table ordering flow](docs/diagram/en/pesan-mandiri.png)

<details>
<summary>Sale at the counter</summary>

![Sale at the counter](docs/diagram/en/penjualan.png)

</details>

<details>
<summary>Kitchen ticket status</summary>

![Kitchen ticket status](docs/diagram/en/tiket-dapur.png)

</details>

<details>
<summary>Returns, exchanges and voids</summary>

![Returns, exchanges and voids](docs/diagram/en/retur-void.png)

</details>

<details>
<summary>Purchasing and cash closing</summary>

![Purchasing and cash closing](docs/diagram/en/pembelian-tutup-kasir.png)

</details>

<details>
<summary>Architecture</summary>

![Architecture](docs/diagram/en/arsitektur.png)

</details>

All diagrams can be edited in [draw.io](https://app.diagrams.net) with [pos-rust-en.drawio](docs/diagram/pos-rust-en.drawio).

## Quick start

You need Rust 1.99 or later, Node.js 22.18 or later, and PostgreSQL.

```sh
git clone https://github.com/sulaksana23/pos-rust.git
cd pos-rust
npm install
cp .env.example .env            # set DATABASE_URL
cargo run -- key:generate
cargo run -- migrate
cargo run -- db:seed            # sample data, for your own computer only
npm run dev                     # http://localhost:8000
```

Sign in with `admin@pos.test` and the password `password`.

> **Don't run `db:seed` on a live server.** It creates an administrator with the password shown here. Without sample data, the first account registered at `/register` becomes the administrator, then registration closes. To clear the sample data on your own computer, run `cargo run -- migrate:fresh`; it deletes everything.

| Command | What it does |
| --- | --- |
| `cargo run -- reverb:start` | Run live updates for the kitchen board |
| `cargo run -- schedule:work` | Run the scheduled daily backup |
| `cargo test` | Run the 206 tests; needs PostgreSQL |
| `cargo clippy --all-targets` | Check the Rust code |
| `npm run check` | Check frontend formatting and types |
| `npm run build` | Build the frontend for production |
| `cargo run -- pos:backup` | Create a backup |
| `cargo run -- pos:restore <file>` | Restore a backup; replaces all current data |

## Technology

| Part | Uses |
| --- | --- |
| Server | Rust, Laravel for Rust 0.5 |
| Interface | React, Inertia, TypeScript, Tailwind CSS |
| Database | PostgreSQL |
| Live updates | Reverb (WebSocket) |

| Folder | Contents |
| --- | --- |
| `src/actions/` | Business rules: sales, orders, kitchen, returns, reports |
| `src/http/handlers/` | Page and form handlers |
| `src/models/` | Database models |
| `resources/js/pages/` | React pages |
| `database/` | Migrations and sample data |
| `tests/` | Tests for each feature |

## Current limits

- **Time zone.** WIB, WITA or WIT. Each branch can use its own; left empty, it follows Pengaturan (Settings). WITA is the default; `POS_TIMEZONE` changes it.
- **WhatsApp** opens with the message filled in; staff press send themselves.
- **QRIS, transfer and card** payments are recorded by the cashier. No payment provider is connected yet.

## Licence

[MIT](LICENSE.md)
