//! Direct ESC/POS printing to a network thermal printer (usually port 9100).

use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

use crate::models::{KitchenTicket, OpenBill, PaymentMethod, Setting, Transaction, TransactionReturn, User};
use crate::support::clock::StoreClock;
use crate::support::money;

/// How long to wait for the printer to accept a TCP connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

fn error_text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// ESC/POS byte builder sized for the configured paper width.
struct Printer {
    buf: Vec<u8>,
    width: usize,
}

impl Printer {
    fn new(width: usize) -> Self {
        let mut printer = Self { buf: Vec::new(), width };
        printer.buf.extend_from_slice(b"\x1b@");
        printer
    }

    fn text(&mut self, text: &str) {
        self.buf.extend_from_slice(text.as_bytes());
    }

    fn center(&mut self) {
        self.buf.extend_from_slice(b"\x1ba\x01");
    }

    fn left(&mut self) {
        self.buf.extend_from_slice(b"\x1ba\x00");
    }

    fn emphasis(&mut self, on: bool) {
        self.buf.extend_from_slice(if on { b"\x1bE\x01" } else { b"\x1bE\x00" });
    }

    /// ESC ! n: 0x08 emphasized, 0x10 double height, 0x20 double width.
    fn mode(&mut self, mode: u8) {
        self.buf.extend_from_slice(&[0x1b, b'!', mode]);
    }

    fn separator(&mut self) {
        let line = format!("{}\n", "-".repeat(self.width));
        self.text(&line);
    }

    /// One row with the label on the left and the value right-aligned.
    fn row(&mut self, label: &str, value: &str) {
        let label = clean(label);
        let value = clean(value);
        let value_len = value.chars().count();
        let width = self.width;

        if width <= value_len + 1 {
            self.wrap(&label);
            self.wrap(&value);
            return;
        }

        let space = width - value_len - 1;
        let label: String = if label.chars().count() > space {
            label.chars().take(space).collect()
        } else {
            label
        };
        let label_len = label.chars().count();
        let padding = width - value_len - label_len;
        let line = format!("{}{}{}\n", label, " ".repeat(padding), value);
        self.text(&line);
    }

    fn wrap(&mut self, text: &str) {
        let text = clean(text);

        for line in wrap_text(&text, self.width) {
            self.text(&line);
            self.text("\n");
        }
    }

    fn finish(mut self) -> Vec<u8> {
        self.buf.extend_from_slice(b"\x1bd\x02");
        self.buf.extend_from_slice(b"\x1dVA\x00");
        self.buf
    }
}

/// Word wraps like PHP's wordwrap($text, $width, "\n", true).
fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();

    for paragraph in text.split('\n') {
        let mut current = String::new();

        for word in paragraph.split(' ') {
            let word_len = word.chars().count();

            if word_len > width {
                if !current.is_empty() {
                    lines.push(std::mem::take(&mut current));
                }

                let chars: Vec<char> = word.chars().collect();

                for chunk in chars.chunks(width.max(1)) {
                    let part: String = chunk.iter().collect();

                    if part.chars().count() == width {
                        lines.push(part);
                    } else {
                        current = part;
                    }
                }

                continue;
            }

            let current_len = current.chars().count();

            if current.is_empty() {
                current.push_str(word);
            } else if current_len + 1 + word_len <= width {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(std::mem::take(&mut current));
                current.push_str(word);
            }
        }

        lines.push(current);
    }

    lines
}

/// Keeps text ASCII so the printer's default code page renders it cleanly.
fn clean(text: &str) -> String {
    let mut cleaned = String::with_capacity(text.len());

    for character in text.replace(['·', '—', '–', '→'], "-").chars() {
        if character.is_ascii() {
            cleaned.push(character);
        } else if character == 'é' || character == 'è' {
            cleaned.push('e');
        } else if character == 'ü' {
            cleaned.push('u');
        } else if character == 'ö' {
            cleaned.push('o');
        } else if character == 'á' || character == 'à' {
            cleaned.push('a');
        } else if character == 'ñ' {
            cleaned.push('n');
        } else if character == 'ç' {
            cleaned.push('c');
        }
    }

    cleaned
}

fn tax_rate_label(transaction: &Transaction) -> String {
    transaction.tax_rate.normalized().to_string().replace('.', ",")
}

async fn send(bytes: Vec<u8>) -> Result<(), String> {
    if !Setting::printer_enabled().await.map_err(error_text)? {
        return Err("Printer thermal belum diaktifkan di Pengaturan Toko.".to_owned());
    }

    let host = Setting::printer_host().await.map_err(error_text)?;

    if host.is_empty() {
        return Err("Alamat IP printer thermal belum diisi di Pengaturan Toko.".to_owned());
    }

    let port = Setting::printer_port().await.map_err(error_text)?;
    let target = format!("{host}:{port}");

    let mut stream = match tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(&target)).await {
        Ok(Ok(stream)) => stream,
        _ => {
            return Err(format!(
                "Printer {host}:{port} tidak dapat dihubungi. Pastikan printer menyala dan terhubung ke jaringan yang sama."
            ));
        }
    };

    stream
        .write_all(&bytes)
        .await
        .map_err(|error| format!("Gagal mengirim data ke printer thermal: {error}"))?;
    let _ = stream.flush().await;
    let _ = stream.shutdown().await;

    Ok(())
}

/// Prints the sales receipt of a transaction.
pub async fn print_receipt(transaction_id: u64) -> Result<(), String> {
    let clock = StoreClock::load().await.map_err(error_text)?;
    let width = Setting::printer_line_chars().await.map_err(error_text)?;

    let Some(transaction) = Transaction::query()
        .filter(Transaction::id.eq(transaction_id))
        .with((
            Transaction::user,
            Transaction::items,
            Transaction::payments,
            Transaction::customer,
        ))
        .first()
        .await
        .map_err(error_text)?
    else {
        return Err("Transaksi tidak ditemukan.".to_owned());
    };

    let returned_total: i64 = TransactionReturn::query()
        .filter(TransactionReturn::transaction_id.eq(transaction.id))
        .sum(TransactionReturn::refund_total)
        .await
        .map_err(error_text)?
        .unwrap_or(0);

    let exchange_of_receipt = match transaction.exchange_of_transaction_id {
        Some(id) => Transaction::query()
            .filter(Transaction::id.eq(id))
            .first()
            .await
            .map_err(error_text)?
            .map(|original| original.receipt_no),
        None => None,
    };

    let store_name = Setting::store_name().await.map_err(error_text)?;
    let address = Setting::get("store_address")
        .await
        .map_err(error_text)?
        .unwrap_or_default();
    let phone = Setting::get("store_phone")
        .await
        .map_err(error_text)?
        .unwrap_or_default();
    let footer = Setting::get("receipt_footer")
        .await
        .map_err(error_text)?
        .unwrap_or_default();
    let footer = if footer.trim().is_empty() {
        "Terima kasih sudah berbelanja!".to_owned()
    } else {
        footer
    };

    let mut printer = Printer::new(width);

    printer.center();
    printer.mode(0x18);
    printer.text(&format!("{}\n", clean(&store_name)));
    printer.mode(0);

    for line in [address.trim(), phone.trim()] {
        if !line.is_empty() {
            printer.wrap(line);
        }
    }

    printer.text("Struk Pembayaran\n");
    printer.left();
    printer.separator();

    printer.row("No. Struk", &transaction.receipt_no);
    printer.row("Tanggal", &clock.stamp(transaction.created_at));
    printer.row("Kasir", &transaction.user.name);
    printer.row("Metode", transaction.payment_method.label());
    printer.row("Tipe", &transaction.order_label());

    if let Some(note) = transaction.order_note.as_deref().filter(|note| !note.is_empty()) {
        printer.wrap(&format!("Catatan: {note}"));
    }

    if let Some(receipt_no) = exchange_of_receipt.as_deref() {
        printer.row("Tukar dari", receipt_no);
    }

    if transaction.is_voided() {
        printer.center();
        printer.mode(0x38);
        printer.text("DIBATALKAN\n");
        printer.mode(0);

        let voided_at = transaction.voided_at.map(|at| clock.stamp(at)).unwrap_or_default();
        let reason = transaction.void_reason.clone().unwrap_or_default();
        printer.wrap(format!("{voided_at} - {reason}").trim());
        printer.left();
    }

    printer.separator();

    for item in &transaction.items {
        printer.emphasis(true);
        printer.wrap(&item.product_name);
        printer.emphasis(false);

        if let Some(summary) = item.modifier_summary() {
            printer.wrap(&format!("  + {summary}"));
        }

        printer.row(
            &format!("  {} x {}", item.qty, money::rupiah(item.price)),
            &money::rupiah(item.subtotal),
        );

        if item.discount > 0 {
            printer.row("  Diskon item", &format!("- {}", money::rupiah(item.discount)));
        }

        if let Some(note) = item.note.as_deref().filter(|note| !note.is_empty()) {
            printer.wrap(&format!("  Catatan: {note}"));
        }
    }

    printer.separator();

    printer.row("Subtotal", &money::rupiah(transaction.subtotal));

    if transaction.discount > 0 {
        printer.row("Diskon", &format!("- {}", money::rupiah(transaction.discount)));
    }

    if let Some(code) = transaction.voucher_code.as_deref() {
        printer.row(
            &format!("Voucher {code}"),
            &format!("- {}", money::rupiah(transaction.voucher_discount)),
        );
    }

    if transaction.points_redeemed > 0 {
        printer.row(
            &format!("Poin ditukar ({})", transaction.points_redeemed),
            &format!("- {}", money::rupiah(transaction.points_discount)),
        );
    }

    if transaction.tax > 0 {
        printer.row(
            &format!("PPN {}%", tax_rate_label(&transaction)),
            &money::rupiah(transaction.tax),
        );
    }

    printer.emphasis(true);
    printer.row("TOTAL", &money::rupiah(transaction.total));
    printer.emphasis(false);

    if returned_total > 0 {
        printer.row("Retur", &format!("- {}", money::rupiah(returned_total)));
    }

    if transaction.payments.len() > 1 {
        for payment in &transaction.payments {
            printer.row(payment.method.label(), &money::rupiah(payment.amount));
        }

        if transaction.change > 0 {
            printer.row("Kembalian", &money::rupiah(transaction.change));
        }
    } else {
        let label = match transaction.payment_method {
            PaymentMethod::Cash => "Tunai",
            PaymentMethod::Credit => "Kasbon",
            _ => "Dibayar",
        };
        printer.row(label, &money::rupiah(transaction.cash));

        if transaction.payment_method == PaymentMethod::Cash {
            printer.row("Kembalian", &money::rupiah(transaction.change));
        }
    }

    if let Some(customer) = transaction.customer.as_ref() {
        printer.separator();
        printer.row("Member", &customer.name);

        if transaction.points_earned > 0 {
            printer.row("Poin didapat", &format!("+{}", transaction.points_earned));
        }

        printer.row("Saldo poin", &customer.points.to_string());

        if customer.debt > 0 {
            printer.row("Sisa kasbon", &money::rupiah(customer.debt));
        }
    }

    printer.separator();
    printer.center();
    printer.wrap(&footer);
    printer.wrap("Barang yang sudah dibeli tidak dapat ditukar tanpa struk.");
    printer.left();

    send(printer.finish()).await
}

/// Prints the kitchen ticket of an order.
pub async fn print_kitchen_ticket(ticket_id: u64) -> Result<(), String> {
    let clock = StoreClock::load().await.map_err(error_text)?;
    let width = Setting::printer_line_chars().await.map_err(error_text)?;

    let Some(ticket) = KitchenTicket::query()
        .filter(KitchenTicket::id.eq(ticket_id))
        .with(KitchenTicket::items)
        .first()
        .await
        .map_err(error_text)?
    else {
        return Err("Tiket dapur tidak ditemukan.".to_owned());
    };

    let store_name = Setting::store_name().await.map_err(error_text)?;

    let cashier = match ticket.user_id {
        Some(user_id) => User::query()
            .filter(User::id.eq(user_id))
            .first()
            .await
            .map_err(error_text)?
            .map(|user| user.name),
        None => None,
    };

    let receipt_no = match ticket.transaction_id {
        Some(transaction_id) => Transaction::query()
            .filter(Transaction::id.eq(transaction_id))
            .first()
            .await
            .map_err(error_text)?
            .map(|transaction| transaction.receipt_no),
        None => None,
    };

    let bill_code = match ticket.open_bill_id {
        Some(bill_id) => OpenBill::query()
            .filter(OpenBill::id.eq(bill_id))
            .first()
            .await
            .map_err(error_text)?
            .map(|bill| bill.code),
        None => None,
    };

    let mut printer = Printer::new(width);

    printer.center();
    printer.text(&format!("{}\n", clean(&store_name)));
    printer.mode(0x38);
    printer.text("TIKET DAPUR\n");
    printer.text(&format!("{}\n", clean(&ticket.ticket_no)));
    printer.mode(0);
    printer.left();
    printer.separator();

    printer.row("Waktu", &clock.stamp(ticket.created_at));
    printer.emphasis(true);
    printer.wrap(&format!("Pesanan: {}", ticket.order_label()));
    printer.emphasis(false);
    printer.row("Kasir", cashier.as_deref().unwrap_or("-"));

    if let Some(receipt_no) = receipt_no.as_deref() {
        printer.row("Struk", receipt_no);
    } else if let Some(bill_code) = bill_code.as_deref() {
        printer.row("Bill", bill_code);
    }

    printer.separator();

    for item in &ticket.items {
        printer.mode(0x10);
        printer.wrap(&format!("{}x {}", item.qty, item.product_name));
        printer.mode(0);

        if let Some(modifiers) = item.modifiers.as_ref().filter(|modifiers| !modifiers.is_empty()) {
            let names: Vec<&str> = modifiers.iter().map(|modifier| modifier.name.as_str()).collect();
            printer.emphasis(true);
            printer.wrap(&format!("   + {}", names.join(", ")));
            printer.emphasis(false);
        }

        if let Some(note) = item.note.as_deref().filter(|note| !note.is_empty()) {
            printer.wrap(&format!("   CATATAN: {note}"));
        }
    }

    if let Some(note) = ticket.note.as_deref().filter(|note| !note.is_empty()) {
        printer.separator();
        printer.emphasis(true);
        printer.wrap(&format!("CATATAN PESANAN: {note}"));
        printer.emphasis(false);
    }

    printer.separator();
    printer.center();
    printer.emphasis(true);
    let total_items: i64 = ticket.items.iter().map(|item| item.qty).sum();
    printer.text(&format!("{total_items} item\n"));
    printer.emphasis(false);
    printer.left();

    send(printer.finish()).await
}

/// Auto prints a new kitchen ticket when the setting is on; printer trouble never breaks the sale.
pub async fn auto_print_kitchen_ticket(ticket_id: u64) {
    if !matches!(Setting::printer_enabled().await, Ok(true))
        || !matches!(Setting::printer_auto_kitchen().await, Ok(true))
    {
        return;
    }

    if let Err(error) = print_kitchen_ticket(ticket_id).await {
        tracing::warn!(%error, ticket_id, "Gagal mencetak tiket dapur otomatis");
    }
}
