use std::collections::HashMap;

use laravel::db::seeder;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::ToSpan;

use crate::actions::kitchen;
use crate::models::{
    Category, DiningTable, Expense, ExpenseCategory, KitchenStatus, Modifier, ModifierGroup, OpenBill, OpenBillItem,
    OrderType, PaymentMethod, Product, ReservationStatus, Role, TableReservation, Transaction, TransactionPayment,
    TransactionStatus, User,
};
use crate::support::clock::StoreClock;

type ReservationSeed = (
    &'static str,
    &'static str,
    &'static str,
    i64,
    (i8, i8),
    Option<&'static str>,
    ReservationStatus,
    bool,
);
type OpenBillSeed<'a> = (
    &'a str,
    Option<&'a str>,
    Option<&'a str>,
    &'a [(&'a str, i64, Option<&'a str>)],
);

/// Keeps the demo accounts and sample catalog in place, so seeding twice is safe.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let admin = User::update_or_create(
        User::email.eq("admin@pos.test"),
        create!(User {
            name: "Admin Toko",
            password: "password",
            role: Role::Admin,
            ..
        }),
    )
    .await?;

    seed_categories().await?;
    seed_products().await?;
    seed_modifier_groups().await?;
    seed_expenses(admin.id).await?;
    seed_tables().await?;
    seed_reservations(admin.id).await?;
    seed_transactions(admin.id).await?;
    seed_open_bills(admin.id).await
}

/// Ten sample tables so the cashier table picker and QR printing start out populated.
async fn seed_tables() -> laravel::Result<()> {
    if DiningTable::query().exists().await? {
        return Ok(());
    }

    let capacities = [2, 2, 4, 4, 4, 4, 6, 6, 8, 8];

    for (index, capacity) in capacities.iter().enumerate() {
        let number = (index + 1).to_string();

        create!(DiningTable {
            number: &number,
            capacity: Some(*capacity),
            is_active: true,
            public_token: Some(DiningTable::new_token()),
        })
        .await?;
    }

    Ok(())
}

/// Three reservations for today so the reservations page is not empty.
async fn seed_reservations(user_id: u64) -> laravel::Result<()> {
    let clock = StoreClock::load().await?;
    if TableReservation::query().exists().await? {
        return Ok(());
    }

    let tables: Vec<DiningTable> = DiningTable::query()
        .filter(DiningTable::active())
        .order_by(DiningTable::number)
        .get()
        .await?;
    let today = clock.today();
    let now = laravel::now().timestamp();

    let samples: [ReservationSeed; 3] = [
        (
            "2",
            "Siti Rahma",
            "081234567801",
            2,
            (12, 0),
            Some("Dekat jendela"),
            ReservationStatus::Seated,
            true,
        ),
        (
            "5",
            "Budi Santoso",
            "081234567802",
            4,
            (19, 0),
            None,
            ReservationStatus::Booked,
            false,
        ),
        (
            "7",
            "Andi Wijaya",
            "081234567803",
            6,
            (20, 30),
            Some("Ada perayaan ulang tahun"),
            ReservationStatus::Booked,
            false,
        ),
    ];

    for (number, name, phone, party_size, (hour, minute), note, status, seated) in samples {
        let Some(table) = tables.iter().find(|table| table.number == number) else {
            continue;
        };

        create!(TableReservation {
            dining_table_id: Some(table.id),
            table_number: &table.number,
            customer_name: name,
            customer_phone: Some(phone),
            party_size,
            reserved_at: today.at(hour, minute, 0, 0),
            note,
            status,
            seated_at: seated.then_some(now),
            user_id: Some(user_id),
        })
        .await?;
    }

    Ok(())
}

/// Sample transactions across the last seven days so the dashboard and reports are populated.
async fn seed_transactions(user_id: u64) -> laravel::Result<()> {
    let clock = StoreClock::load().await?;
    let products: Vec<Product> = Product::query()
        .filter(Product::active() & Product::stock.gt(0))
        .order_by(Product::id)
        .get()
        .await?;

    if products.is_empty() {
        return Ok(());
    }

    let mut stock: HashMap<u64, i64> = products.iter().map(|product| (product.id, product.stock)).collect();
    let today = clock.today();
    let methods = [
        PaymentMethod::Cash,
        PaymentMethod::Cash,
        PaymentMethod::Qris,
        PaymentMethod::Transfer,
        PaymentMethod::Card,
    ];
    let order_types = [
        OrderType::DineIn,
        OrderType::DineIn,
        OrderType::DineIn,
        OrderType::Takeaway,
        OrderType::Delivery,
    ];
    let names = ["Budi", "Sari", "Made", "Ketut", "Ayu"];
    let mut seed: u64 = 42;

    for days_ago in (0..=6i64).rev() {
        let date = today.minus(days_ago.days());
        let prefix = format!("TRX-{}-", date.format("%Y%m%d"));
        let receipts: Vec<String> = Transaction::query()
            .filter(Transaction::receipt_no.starts_with(&prefix))
            .pluck(Transaction::receipt_no)
            .await?;
        let existing = receipts.len() as i64;
        let target = if days_ago == 0 { 4 } else { 5 };

        if existing >= target {
            continue;
        }

        let mut next_sequence = receipts
            .iter()
            .filter_map(|receipt_no| receipt_no[prefix.len()..].parse::<u32>().ok())
            .max()
            .unwrap_or(0)
            + 1;

        for _ in (existing + 1)..=target {
            let mut lines: Vec<(&Product, i64)> = Vec::new();
            let wanted = 1 + roll(&mut seed) % 3;

            for _ in 0..wanted {
                let product = &products[(roll(&mut seed) as usize) % products.len()];

                if lines.iter().any(|(picked, _)| picked.id == product.id) {
                    continue;
                }

                let available = stock[&product.id];

                if available < 1 {
                    continue;
                }

                let qty = 1 + (roll(&mut seed) % available.min(4) as u64) as i64;
                lines.push((product, qty));
            }

            let total: i64 = lines.iter().map(|(product, qty)| product.price * qty).sum();

            if total == 0 {
                continue;
            }

            let order_type = order_types[(roll(&mut seed) as usize) % order_types.len()];
            let payment_method = methods[(roll(&mut seed) as usize) % methods.len()];
            let cash = if payment_method == PaymentMethod::Cash {
                (total + 4_999) / 5_000 * 5_000 + [0, 0, 5_000, 10_000][(roll(&mut seed) as usize) % 4]
            } else {
                total
            };
            let hour = (8 + roll(&mut seed) % 13) as i8;
            let minute = (roll(&mut seed) % 60) as i8;
            let created_at = clock.start_of(date)?.plus(hour.hours().minutes(minute));
            let receipt_no = format!("{prefix}{next_sequence:04}");
            next_sequence += 1;
            let table_number = (order_type == OrderType::DineIn).then(|| (1 + roll(&mut seed) % 10).to_string());
            let customer_name =
                (order_type == OrderType::Delivery).then(|| names[(roll(&mut seed) as usize) % 5].to_owned());
            let order_note = roll(&mut seed).is_multiple_of(6).then(|| "Tanpa sambal".to_owned());

            let transaction = create!(Transaction {
                receipt_no: &receipt_no,
                user_id,
                subtotal: total,
                total,
                cash,
                change: cash - total,
                payment_method,
                order_type,
                table_number,
                customer_name,
                order_note,
                status: TransactionStatus::Completed,
                created_at,
                updated_at: created_at,
            })
            .await?;

            create!(TransactionPayment {
                transaction_id: transaction.id,
                method: payment_method,
                amount: cash,
            })
            .await?;

            for (product, qty) in lines {
                create!(transaction.items() {
                    product_id: product.id,
                    product_name: &product.name,
                    product_category: product.category.clone(),
                    price: product.price,
                    cost: product.cost,
                    qty,
                    subtotal: product.price * qty,
                })
                .await?;

                *stock.get_mut(&product.id).unwrap() -= qty;

                update!(Product::query().filter(Product::id.eq(product.id)) { stock -= qty }).await?;
            }
        }
    }

    Ok(())
}

/// Two open orders with kitchen tickets so the cashier and kitchen screens have live data.
async fn seed_open_bills(user_id: u64) -> laravel::Result<()> {
    if OpenBill::query().exists().await? {
        return Ok(());
    }

    let products: Vec<Product> = Product::query().filter(Product::active()).get().await?;

    let samples: [OpenBillSeed; 2] = [
        (
            "5",
            None,
            Some("Satu tanpa gula"),
            &[("KP-001", 2, Some("Tanpa gula")), ("MK-001", 1, None)],
        ),
        (
            "9",
            Some("Budi"),
            None,
            &[
                ("KP-003", 1, Some("Extra shot")),
                ("MK-003", 1, None),
                ("AT-001", 2, None),
            ],
        ),
    ];

    for (table_number, customer_name, note, items) in samples {
        let bill = create!(OpenBill {
            code: OpenBill::next_code().await?,
            order_type: OrderType::DineIn,
            table_number: Some(table_number.to_owned()),
            customer_name: customer_name.map(str::to_owned),
            note: note.map(str::to_owned),
            user_id: Some(user_id),
        })
        .await?;

        for (sku, qty, item_note) in items {
            let Some(product) = products.iter().find(|product| product.sku == *sku) else {
                continue;
            };

            create!(OpenBillItem {
                open_bill_id: bill.id,
                product_id: product.id,
                product_name: &product.name,
                product_category: product.category.clone(),
                price: product.price,
                qty: *qty,
                discount: 0,
                note: item_note.map(str::to_owned),
            })
            .await?;
        }
    }

    let bills: Vec<OpenBill> = OpenBill::query().order_by(OpenBill::id).get().await?;
    let mut first_ticket = true;

    for bill in bills {
        if let Some(mut ticket) = kitchen::sync_for_open_bill(&bill).await?
            && first_ticket
        {
            ticket.transition_to(KitchenStatus::Cooking).await?;
            first_ticket = false;
        }
    }

    Ok(())
}

fn roll(seed: &mut u64) -> u64 {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *seed >> 33
}

/// Sample operating expenses so profit and cash flow reports start out populated.
async fn seed_expenses(user_id: u64) -> laravel::Result<()> {
    let clock = StoreClock::load().await?;
    if Expense::query().exists().await? {
        return Ok(());
    }

    let samples = [
        (
            6,
            ExpenseCategory::Listrik,
            "Token listrik",
            200_000,
            PaymentMethod::Qris,
        ),
        (
            5,
            ExpenseCategory::Bahan,
            "Belanja bahan baku",
            350_000,
            PaymentMethod::Transfer,
        ),
        (
            3,
            ExpenseCategory::Transport,
            "Ongkos kirim supplier",
            75_000,
            PaymentMethod::Cash,
        ),
        (
            1,
            ExpenseCategory::Perlengkapan,
            "Gelas & sedotan",
            120_000,
            PaymentMethod::Cash,
        ),
        (
            0,
            ExpenseCategory::Lainnya,
            "Kebersihan toko",
            50_000,
            PaymentMethod::Cash,
        ),
    ];

    let today = clock.today();

    for (days_ago, category, description, amount, payment_method) in samples {
        create!(Expense {
            date: today.minus(days_ago.days()),
            category,
            description,
            amount,
            payment_method,
            user_id,
        })
        .await?;
    }

    Ok(())
}

async fn seed_categories() -> laravel::Result<()> {
    for name in ["Minuman", "Makanan", "Camilan"] {
        Category::first_or_create(Category::name.eq(name), create!(Category { .. })).await?;
    }

    Ok(())
}

async fn seed_products() -> laravel::Result<()> {
    let catalog = [
        (
            "KP-001",
            "Kopi Susu Gula Aren",
            "Minuman",
            18_000,
            9_000,
            40,
            10,
            "/images/products/kopi-susu.svg",
        ),
        (
            "KP-002",
            "Americano",
            "Minuman",
            15_000,
            6_000,
            35,
            10,
            "/images/products/americano.svg",
        ),
        (
            "KP-003",
            "Matcha Latte",
            "Minuman",
            22_000,
            11_000,
            25,
            8,
            "/images/products/matcha-latte.svg",
        ),
        (
            "MK-001",
            "Croissant Butter",
            "Makanan",
            20_000,
            10_000,
            18,
            5,
            "/images/products/croissant.svg",
        ),
        (
            "MK-002",
            "Roti Bakar Cokelat",
            "Makanan",
            16_000,
            7_000,
            22,
            5,
            "/images/products/roti-bakar.svg",
        ),
        (
            "MK-003",
            "Kentang Goreng",
            "Makanan",
            17_000,
            8_000,
            30,
            8,
            "/images/products/kentang-goreng.svg",
        ),
        (
            "AT-001",
            "Air Mineral 600ml",
            "Minuman",
            5_000,
            2_500,
            60,
            15,
            "/images/products/air-mineral.svg",
        ),
        (
            "SN-001",
            "Keripik Singkong",
            "Camilan",
            12_000,
            6_000,
            4,
            5,
            "/images/products/keripik-singkong.svg",
        ),
    ];

    for (sku, name, category, price, cost, stock, stock_alert, image) in catalog {
        let product = Product::update_or_create(
            Product::sku.eq(sku),
            create!(Product {
                name,
                category,
                image: Some(image),
                price,
                cost,
                stock,
                stock_alert,
                ..
            }),
        )
        .await?;

        if product.image.as_deref() != Some(image) {
            update!(Product::query().filter(Product::id.eq(product.id)) { image: Some(image) }).await?;
        }
    }

    Ok(())
}

type ModifierSeed = (
    &'static str,
    bool,
    bool,
    &'static [(&'static str, i64)],
    &'static [&'static str],
);

async fn seed_modifier_groups() -> laravel::Result<()> {
    let groups: [ModifierSeed; 4] = [
        (
            "Ukuran",
            false,
            true,
            &[("Regular", 0), ("Large", 5_000)],
            &["KP-001", "KP-002", "KP-003"],
        ),
        (
            "Gula",
            false,
            false,
            &[("Normal", 0), ("Less Sugar", 0), ("Tanpa Gula", 0)],
            &["KP-001", "KP-003"],
        ),
        (
            "Tambahan Kopi",
            true,
            false,
            &[("Extra Shot", 6_000), ("Oat Milk", 7_000)],
            &["KP-001", "KP-002"],
        ),
        (
            "Topping",
            true,
            false,
            &[("Keju", 4_000), ("Saus Sambal", 0)],
            &["MK-002", "MK-003"],
        ),
    ];

    for (name, is_multiple, is_required, options, skus) in groups {
        let group = ModifierGroup::update_or_create(
            ModifierGroup::name.eq(name),
            create!(ModifierGroup {
                is_multiple,
                is_required,
                is_active: true,
                ..
            }),
        )
        .await?;

        for (index, (option_name, price)) in options.iter().enumerate() {
            Modifier::update_or_create(
                Modifier::modifier_group_id.eq(group.id) & Modifier::name.eq(*option_name),
                create!(Modifier {
                    price: *price,
                    is_active: true,
                    sort_order: index as i64,
                    ..
                }),
            )
            .await?;
        }

        let skus: Vec<&str> = skus.to_vec();
        let product_ids: Vec<u64> = Product::query()
            .filter(Product::sku.is_in(skus))
            .pluck(Product::id)
            .await?;
        group.products().attach_missing(&product_ids).await?;
    }

    Ok(())
}
