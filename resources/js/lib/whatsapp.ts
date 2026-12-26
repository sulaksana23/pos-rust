import { rupiah } from './format';

/** Turns a local number like 0812… into the 62812… form WhatsApp links need. */
function whatsappNumber(phone: string | null): string {
    const digits = (phone ?? '').replace(/\D/g, '');

    if (digits.startsWith('0')) return `62${digits.slice(1)}`;
    if (digits.startsWith('8')) return `62${digits}`;
    return digits;
}

/** Opens WhatsApp with the text filled in; without a number the sender picks the contact. */
export function whatsappUrl(phone: string | null, text: string): string {
    return `https://wa.me/${whatsappNumber(phone)}?text=${encodeURIComponent(text)}`;
}

type ReceiptText = {
    storeName: string;
    receiptNo: string;
    date: string;
    items: { name: string; qty: number; total: number }[];
    discount: number;
    tax: number;
    total: number;
    payments: { label: string; amount: number }[];
    change: number;
};

export function receiptMessage(receipt: ReceiptText): string {
    const lines = [
        `*${receipt.storeName}*`,
        `No. ${receipt.receiptNo}`,
        receipt.date,
        '',
        ...receipt.items.map((item) => `${item.qty}x ${item.name}: ${rupiah(item.total)}`),
        '',
    ];

    if (receipt.discount > 0) lines.push(`Diskon: -${rupiah(receipt.discount)}`);
    if (receipt.tax > 0) lines.push(`PPN: ${rupiah(receipt.tax)}`);
    lines.push(`*Total: ${rupiah(receipt.total)}*`);
    for (const payment of receipt.payments) lines.push(`${payment.label}: ${rupiah(payment.amount)}`);
    if (receipt.change > 0) lines.push(`Kembalian: ${rupiah(receipt.change)}`);
    lines.push('', 'Terima kasih sudah berbelanja!');

    return lines.join('\n');
}

export function debtReminder(storeName: string, customer: string, debt: number): string {
    return `Halo ${customer}, ini dari ${storeName}. Kami ingin mengingatkan sisa kasbon sebesar ${rupiah(debt)}. Terima kasih.`;
}
