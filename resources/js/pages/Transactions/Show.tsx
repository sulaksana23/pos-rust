import { Head, Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import Icon from '../../components/Icon';
import AppLayout from '../../layouts/AppLayout';
import { rupiah } from '../../lib/format';
import { receiptMessage, whatsappUrl } from '../../lib/whatsapp';
import type { SharedProps } from '../../types';

type Item = {
    id: number;
    product_name: string;
    product_category: string | null;
    price: number;
    qty: number;
    subtotal: number;
    discount: number;
    note: string | null;
    modifiers: string | null;
    net_subtotal: number;
    returned_qty: number;
    remaining_qty: number;
};
type Payment = { method_label: string; amount: number };
type ReturnItem = {
    transaction_item_id: number;
    product_name: string;
    qty: number;
    price: number;
    subtotal: number;
    discount_share: number;
};
type TransactionReturn = {
    id: number;
    reason: string;
    cashier: string;
    created_at: string;
    gross_amount: number;
    discount_share: number;
    tax_share: number;
    refund_total: number;
    debt_reduction: number;
    cost_total: number;
    items: ReturnItem[];
};
type Transaction = {
    id: number;
    receipt_no: string;
    created_at: string;
    cashier: string;
    subtotal: number;
    discount: number;
    tax_rate: number;
    tax: number;
    total: number;
    cash: number;
    change: number;
    payment_method: string;
    payment_method_label: string;
    order_label: string;
    order_note: string | null;
    table_number: string | null;
    customer_name: string | null;
    customer_phone: string | null;
    points_earned: number;
    points_redeemed: number;
    points_discount: number;
    voucher_code: string | null;
    voucher_discount: number;
    receipt_url: string;
    status: 'completed' | 'voided';
    voided_at: string | null;
    void_reason: string | null;
    exchange_of: { id: number; receipt_no: string } | null;
    exchanges: { id: number; receipt_no: string }[];
    can_void: boolean;
    can_return: boolean;
    returned_total: number;
    is_fully_returned: boolean;
    items: Item[];
    payments: Payment[];
    returns: TransactionReturn[];
};
type ExchangeProduct = { id: number; sku: string; name: string; price: number; stock: number };
type PayloadValue = string | number | null | PayloadValue[] | { [key: string]: PayloadValue };

const input =
    'h-8 w-full rounded-md border border-slate-200 bg-white px-2 text-[12px] text-slate-700 outline-none focus:border-cyan-500';

export default function Show({
    transaction,
    exchangeProducts,
    printerEnabled,
}: {
    transaction: Transaction;
    exchangeProducts: ExchangeProduct[];
    printerEnabled: boolean;
}) {
    const { storeName } = usePage<SharedProps>().props;
    const isAdmin = exchangeProducts.length > 0;
    const [voidReason, setVoidReason] = useState('');
    const [returnReason, setReturnReason] = useState('');
    const [returnQty, setReturnQty] = useState<Record<number, number>>({});
    const [exchangeReason, setExchangeReason] = useState('');
    const [exchangeQty, setExchangeQty] = useState<Record<number, number>>({});
    const [replacement, setReplacement] = useState<{ product_id: number; qty: number }[]>([
        { product_id: exchangeProducts[0]?.id ?? 0, qty: 1 },
    ]);
    const [paymentMethod, setPaymentMethod] = useState('cash');
    const [cash, setCash] = useState('');
    const [busy, setBusy] = useState(false);

    function post(url: string, data: Record<string, PayloadValue>, onSuccess?: () => void) {
        setBusy(true);
        router.post(url, data, {
            preserveScroll: true,
            onSuccess: () => {
                onSuccess?.();
            },
            onFinish: () => setBusy(false),
        });
    }

    function voidSale(event: React.FormEvent) {
        event.preventDefault();
        if (!window.confirm(`Batalkan (void) transaksi ${transaction.receipt_no}? Stok akan dikembalikan.`)) return;
        post(`/transactions/${transaction.id}/void`, { reason: voidReason }, () => setVoidReason(''));
    }

    function submitReturn(event: React.FormEvent) {
        event.preventDefault();
        const items: Record<string, number> = {};
        for (const item of transaction.items) {
            const qty = returnQty[item.id] ?? 0;
            if (qty > 0) items[String(item.id)] = qty;
        }
        post(`/transactions/${transaction.id}/returns`, { reason: returnReason, items }, () => {
            setReturnReason('');
            setReturnQty({});
        });
    }

    function submitExchange(event: React.FormEvent) {
        event.preventDefault();
        const items: Record<string, number> = {};
        for (const item of transaction.items) {
            const qty = exchangeQty[item.id] ?? 0;
            if (qty > 0) items[String(item.id)] = qty;
        }
        post(`/transactions/${transaction.id}/exchange`, {
            reason: exchangeReason,
            items,
            replacement: replacement.filter((line) => line.product_id > 0 && line.qty > 0),
            payment_method: paymentMethod,
            cash: paymentMethod === 'cash' ? Number(cash || 0) : null,
        });
    }

    const whatsapp = whatsappUrl(
        transaction.customer_phone,
        receiptMessage({
            storeName,
            receiptNo: transaction.receipt_no,
            date: transaction.created_at,
            items: transaction.items.map((item) => ({
                name: item.product_name,
                qty: item.qty,
                total: item.subtotal,
            })),
            discount: transaction.discount,
            tax: transaction.tax,
            total: transaction.total,
            payments: transaction.payments.map((payment) => ({ label: payment.method_label, amount: payment.amount })),
            change: transaction.change,
        }),
    );
    const returnable = transaction.items.filter((item) => item.remaining_qty > 0);

    return (
        <AppLayout title={`Transaksi ${transaction.receipt_no}`}>
            <Head title={`Transaksi ${transaction.receipt_no}`} />

            <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
                <div>
                    <h2 className="flex items-center gap-2 text-[15px] font-semibold tracking-tight text-slate-900">
                        <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-cyan-50 text-cyan-600">
                            <Icon name="receipt" className="h-4 w-4" />
                        </span>
                        <span className="font-mono">{transaction.receipt_no}</span>
                        {transaction.status === 'voided' && (
                            <span className="rounded-full bg-rose-50 px-2 py-0.5 text-[10px] font-semibold text-rose-700">
                                Dibatalkan
                            </span>
                        )}
                    </h2>
                    <p className="mt-0.5 text-xs text-slate-500">
                        {transaction.created_at} · Kasir {transaction.cashier} · {transaction.order_label}
                    </p>
                    {transaction.order_note && (
                        <p className="mt-0.5 text-[11px] text-slate-400">Catatan: {transaction.order_note}</p>
                    )}
                    {transaction.voided_at && (
                        <p className="mt-0.5 text-[11px] text-rose-600">
                            Void {transaction.voided_at}: {transaction.void_reason}
                        </p>
                    )}
                    {transaction.exchange_of && (
                        <p className="mt-0.5 text-[11px] text-slate-500">
                            Tukar barang dari{' '}
                            <Link
                                href={`/transactions/${transaction.exchange_of.id}`}
                                className="font-semibold text-cyan-700"
                            >
                                {transaction.exchange_of.receipt_no}
                            </Link>
                        </p>
                    )}
                    {transaction.exchanges.length > 0 && (
                        <p className="mt-0.5 text-[11px] text-slate-500">
                            Ditukar menjadi:{' '}
                            {transaction.exchanges.map((exchange, index) => (
                                <span key={exchange.id}>
                                    {index > 0 && ', '}
                                    <Link href={`/transactions/${exchange.id}`} className="font-semibold text-cyan-700">
                                        {exchange.receipt_no}
                                    </Link>
                                </span>
                            ))}
                        </p>
                    )}
                </div>

                <div className="flex flex-wrap items-center gap-2">
                    <Link
                        href="/transactions"
                        className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 text-xs font-semibold text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                    >
                        <Icon name="arrow-left" className="h-3.5 w-3.5" /> Kembali
                    </Link>
                    {printerEnabled && (
                        <button
                            type="button"
                            onClick={() =>
                                router.post(
                                    `/transactions/${transaction.id}/print-thermal`,
                                    {},
                                    { preserveScroll: true },
                                )
                            }
                            className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 text-xs font-semibold text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                        >
                            <Icon name="printer" className="h-3.5 w-3.5" /> Cetak ke Printer
                        </button>
                    )}
                    {transaction.status !== 'voided' && (
                        <a
                            href={whatsapp}
                            target="_blank"
                            rel="noopener"
                            className="inline-flex h-9 items-center rounded-lg border border-emerald-200 bg-emerald-50 px-3 text-xs font-semibold text-emerald-700 transition hover:bg-emerald-100"
                        >
                            Kirim WA
                        </a>
                    )}
                    <a
                        href={`/transactions/${transaction.id}/receipt`}
                        target="_blank"
                        rel="noopener"
                        className="inline-flex h-9 items-center gap-1.5 rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700"
                    >
                        <Icon name="printer" className="h-3.5 w-3.5" /> Cetak Struk
                    </a>
                </div>
            </div>

            <div className="grid gap-3 lg:grid-cols-[minmax(0,1fr)_320px]">
                <div className="space-y-3">
                    <div className="overflow-hidden rounded-xl border border-slate-200 bg-white">
                        <table className="w-full text-left text-xs">
                            <thead className="border-b border-slate-100 bg-slate-50/50">
                                <tr>
                                    <th className="px-3 py-2 text-[11px] font-semibold text-slate-500">Produk</th>
                                    <th className="px-3 py-2 text-right text-[11px] font-semibold text-slate-500">
                                        Harga
                                    </th>
                                    <th className="px-3 py-2 text-center text-[11px] font-semibold text-slate-500">
                                        Qty
                                    </th>
                                    <th className="px-3 py-2 text-right text-[11px] font-semibold text-slate-500">
                                        Diskon
                                    </th>
                                    <th className="px-3 py-2 text-right text-[11px] font-semibold text-slate-500">
                                        Netto
                                    </th>
                                </tr>
                            </thead>
                            <tbody className="divide-y divide-slate-100 text-slate-600">
                                {transaction.items.map((item) => (
                                    <tr key={item.id}>
                                        <td className="px-3 py-2">
                                            <p className="font-medium text-slate-800">{item.product_name}</p>
                                            {item.product_category && (
                                                <p className="text-[10px] text-slate-400">{item.product_category}</p>
                                            )}
                                            {item.modifiers && (
                                                <p className="text-[10px] text-cyan-700">{item.modifiers}</p>
                                            )}
                                            {item.note && (
                                                <p className="text-[10px] text-slate-400">Catatan: {item.note}</p>
                                            )}
                                            {item.returned_qty > 0 && (
                                                <p className="text-[10px] font-semibold text-amber-600">
                                                    Sudah diretur {item.returned_qty}/{item.qty}
                                                </p>
                                            )}
                                        </td>
                                        <td className="px-3 py-2 text-right tabular-nums">{rupiah(item.price)}</td>
                                        <td className="px-3 py-2 text-center tabular-nums">{item.qty}</td>
                                        <td className="px-3 py-2 text-right tabular-nums">
                                            {item.discount > 0 ? `- ${rupiah(item.discount)}` : '—'}
                                        </td>
                                        <td className="px-3 py-2 text-right font-semibold text-slate-800 tabular-nums">
                                            {rupiah(item.net_subtotal)}
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>

                    {transaction.returns.length > 0 && (
                        <div className="rounded-xl border border-slate-200 bg-white p-3.5">
                            <h3 className="mb-2 text-xs font-semibold text-slate-700">Riwayat Retur</h3>
                            <div className="space-y-2">
                                {transaction.returns.map((transactionReturn) => (
                                    <div
                                        key={transactionReturn.id}
                                        className="rounded-lg bg-slate-50 p-2.5 text-[11px]"
                                    >
                                        <div className="flex flex-wrap justify-between gap-2">
                                            <span className="font-semibold text-slate-800">
                                                {transactionReturn.created_at} · {transactionReturn.cashier}
                                            </span>
                                            <span className="font-semibold text-rose-600 tabular-nums">
                                                Refund {rupiah(transactionReturn.refund_total)}
                                            </span>
                                        </div>
                                        <p className="mt-0.5 text-slate-500">Alasan: {transactionReturn.reason}</p>
                                        <ul className="mt-1 space-y-0.5 text-slate-600">
                                            {transactionReturn.items.map((item) => (
                                                <li key={item.transaction_item_id}>
                                                    {item.qty}× {item.product_name} · {rupiah(item.subtotal)}
                                                </li>
                                            ))}
                                        </ul>
                                        <p className="mt-0.5 text-[10px] text-slate-400 tabular-nums">
                                            Kotor {rupiah(transactionReturn.gross_amount)} · Diskon{' '}
                                            {rupiah(transactionReturn.discount_share)} · Pajak{' '}
                                            {rupiah(transactionReturn.tax_share)}
                                        </p>
                                    </div>
                                ))}
                            </div>
                        </div>
                    )}

                    {isAdmin && transaction.status !== 'voided' && (
                        <div className="grid gap-3 md:grid-cols-2">
                            {transaction.can_return && returnable.length > 0 && (
                                <form
                                    onSubmit={submitReturn}
                                    className="rounded-xl border border-slate-200 bg-white p-3.5"
                                >
                                    <h3 className="text-xs font-semibold text-slate-700">Retur Barang</h3>
                                    <div className="mt-2 space-y-1.5">
                                        {returnable.map((item) => (
                                            <div
                                                key={item.id}
                                                className="flex items-center justify-between gap-2 text-[11px]"
                                            >
                                                <span className="min-w-0 truncate text-slate-600">
                                                    {item.product_name} (sisa {item.remaining_qty})
                                                </span>
                                                <input
                                                    type="number"
                                                    min={0}
                                                    max={item.remaining_qty}
                                                    value={returnQty[item.id] ?? 0}
                                                    onChange={(event) =>
                                                        setReturnQty({
                                                            ...returnQty,
                                                            [item.id]: Number(event.target.value),
                                                        })
                                                    }
                                                    className="h-7 w-16 rounded border border-slate-200 px-1 text-right text-[11px]"
                                                />
                                            </div>
                                        ))}
                                    </div>
                                    <input
                                        value={returnReason}
                                        onChange={(event) => setReturnReason(event.target.value)}
                                        placeholder="Alasan retur"
                                        required
                                        className={`${input} mt-2`}
                                    />
                                    <button
                                        type="submit"
                                        disabled={busy}
                                        className="mt-2 h-8 w-full rounded-lg bg-amber-500 text-xs font-semibold text-white hover:bg-amber-600 disabled:opacity-50"
                                    >
                                        Catat Retur
                                    </button>
                                </form>
                            )}

                            {transaction.can_return && returnable.length > 0 && (
                                <form
                                    onSubmit={submitExchange}
                                    className="rounded-xl border border-slate-200 bg-white p-3.5"
                                >
                                    <h3 className="text-xs font-semibold text-slate-700">Tukar Barang</h3>
                                    <div className="mt-2 space-y-1.5">
                                        {returnable.map((item) => (
                                            <div
                                                key={item.id}
                                                className="flex items-center justify-between gap-2 text-[11px]"
                                            >
                                                <span className="min-w-0 truncate text-slate-600">
                                                    Retur {item.product_name}
                                                </span>
                                                <input
                                                    type="number"
                                                    min={0}
                                                    max={item.remaining_qty}
                                                    value={exchangeQty[item.id] ?? 0}
                                                    onChange={(event) =>
                                                        setExchangeQty({
                                                            ...exchangeQty,
                                                            [item.id]: Number(event.target.value),
                                                        })
                                                    }
                                                    className="h-7 w-16 rounded border border-slate-200 px-1 text-right text-[11px]"
                                                />
                                            </div>
                                        ))}
                                    </div>
                                    <p className="mt-2 text-[10px] font-semibold text-slate-500">Barang pengganti</p>
                                    <div className="mt-1 space-y-1.5">
                                        {replacement.map((line, index) => (
                                            <div key={index} className="flex items-center gap-1.5">
                                                <select
                                                    value={line.product_id}
                                                    onChange={(event) => {
                                                        const next = [...replacement];
                                                        next[index] = {
                                                            ...next[index],
                                                            product_id: Number(event.target.value),
                                                        };
                                                        setReplacement(next);
                                                    }}
                                                    className={`${input} flex-1`}
                                                >
                                                    {exchangeProducts.map((product) => (
                                                        <option key={product.id} value={product.id}>
                                                            {product.name} · {rupiah(product.price)}
                                                        </option>
                                                    ))}
                                                </select>
                                                <input
                                                    type="number"
                                                    min={1}
                                                    value={line.qty}
                                                    onChange={(event) => {
                                                        const next = [...replacement];
                                                        next[index] = {
                                                            ...next[index],
                                                            qty: Number(event.target.value),
                                                        };
                                                        setReplacement(next);
                                                    }}
                                                    className="h-8 w-14 rounded border border-slate-200 px-1 text-right text-[11px]"
                                                />
                                                {replacement.length > 1 && (
                                                    <button
                                                        type="button"
                                                        onClick={() =>
                                                            setReplacement(replacement.filter((_, i) => i !== index))
                                                        }
                                                        className="text-slate-400 hover:text-rose-600"
                                                    >
                                                        ×
                                                    </button>
                                                )}
                                            </div>
                                        ))}
                                    </div>
                                    <button
                                        type="button"
                                        onClick={() =>
                                            setReplacement([
                                                ...replacement,
                                                { product_id: exchangeProducts[0]?.id ?? 0, qty: 1 },
                                            ])
                                        }
                                        className="mt-1.5 text-[11px] font-semibold text-cyan-700"
                                    >
                                        + Tambah barang
                                    </button>
                                    <div className="mt-2 grid grid-cols-2 gap-1.5">
                                        <select
                                            value={paymentMethod}
                                            onChange={(event) => setPaymentMethod(event.target.value)}
                                            className={input}
                                        >
                                            <option value="cash">Tunai</option>
                                            <option value="qris">QRIS</option>
                                            <option value="transfer">Transfer</option>
                                            <option value="card">Kartu</option>
                                        </select>
                                        {paymentMethod === 'cash' && (
                                            <input
                                                type="number"
                                                min={0}
                                                value={cash}
                                                onChange={(event) => setCash(event.target.value)}
                                                placeholder="Uang tunai"
                                                required
                                                className={input}
                                            />
                                        )}
                                    </div>
                                    <input
                                        value={exchangeReason}
                                        onChange={(event) => setExchangeReason(event.target.value)}
                                        placeholder="Alasan tukar barang"
                                        required
                                        className={`${input} mt-1.5`}
                                    />
                                    <button
                                        type="submit"
                                        disabled={busy}
                                        className="mt-2 h-8 w-full rounded-lg bg-cyan-600 text-xs font-semibold text-white hover:bg-cyan-700 disabled:opacity-50"
                                    >
                                        Proses Tukar Barang
                                    </button>
                                </form>
                            )}

                            {transaction.can_void && (
                                <form
                                    onSubmit={voidSale}
                                    className="rounded-xl border border-rose-200 bg-rose-50/40 p-3.5 md:col-span-2"
                                >
                                    <h3 className="text-xs font-semibold text-rose-700">Batalkan Transaksi (Void)</h3>
                                    <p className="mt-0.5 text-[11px] text-slate-500">
                                        Stok, kuota voucher, dan poin pelanggan dikembalikan. Hanya bisa selama belum
                                        ada retur.
                                    </p>
                                    <div className="mt-2 flex gap-2">
                                        <input
                                            value={voidReason}
                                            onChange={(event) => setVoidReason(event.target.value)}
                                            placeholder="Alasan pembatalan"
                                            required
                                            className={input}
                                        />
                                        <button
                                            type="submit"
                                            disabled={busy}
                                            className="h-8 shrink-0 rounded-lg bg-rose-600 px-3 text-xs font-semibold text-white hover:bg-rose-700 disabled:opacity-50"
                                        >
                                            Void
                                        </button>
                                    </div>
                                </form>
                            )}
                        </div>
                    )}
                </div>

                <div className="space-y-3">
                    <div className="rounded-xl border border-slate-200 bg-white p-3.5">
                        <h3 className="mb-2 text-xs font-semibold text-slate-700">Ringkasan Pembayaran</h3>
                        <div className="space-y-1 text-xs text-slate-600">
                            <div className="flex justify-between">
                                <span>Subtotal</span>
                                <span className="tabular-nums">{rupiah(transaction.subtotal)}</span>
                            </div>
                            {transaction.discount > 0 && (
                                <div className="flex justify-between text-rose-600">
                                    <span>Diskon</span>
                                    <span className="tabular-nums">- {rupiah(transaction.discount)}</span>
                                </div>
                            )}
                            {transaction.voucher_discount > 0 && (
                                <div className="flex justify-between text-violet-700">
                                    <span>Voucher {transaction.voucher_code}</span>
                                    <span className="tabular-nums">- {rupiah(transaction.voucher_discount)}</span>
                                </div>
                            )}
                            {transaction.points_discount > 0 && (
                                <div className="flex justify-between text-cyan-700">
                                    <span>Tukar {transaction.points_redeemed} poin</span>
                                    <span className="tabular-nums">- {rupiah(transaction.points_discount)}</span>
                                </div>
                            )}
                            {transaction.tax > 0 && (
                                <div className="flex justify-between">
                                    <span>PPN {transaction.tax_rate}%</span>
                                    <span className="tabular-nums">{rupiah(transaction.tax)}</span>
                                </div>
                            )}
                            <div className="flex justify-between border-t border-slate-100 pt-1 text-[13px] font-semibold text-slate-900">
                                <span>Total</span>
                                <span className="tabular-nums">{rupiah(transaction.total)}</span>
                            </div>

                            {transaction.payments.length > 1 ? (
                                transaction.payments.map((payment, index) => (
                                    <div key={index} className="flex justify-between">
                                        <span>{payment.method_label}</span>
                                        <span className="tabular-nums">{rupiah(payment.amount)}</span>
                                    </div>
                                ))
                            ) : (
                                <div className="flex justify-between">
                                    <span>{transaction.payment_method_label}</span>
                                    <span className="tabular-nums">{rupiah(transaction.cash)}</span>
                                </div>
                            )}

                            {transaction.change > 0 && (
                                <div className="flex justify-between font-semibold text-emerald-700">
                                    <span>Kembalian</span>
                                    <span className="tabular-nums">{rupiah(transaction.change)}</span>
                                </div>
                            )}

                            {transaction.returned_total > 0 && (
                                <div className="flex justify-between border-t border-slate-100 pt-1 font-semibold text-amber-700">
                                    <span>Sudah diretur</span>
                                    <span className="tabular-nums">{rupiah(transaction.returned_total)}</span>
                                </div>
                            )}
                        </div>
                    </div>

                    <div className="rounded-xl border border-slate-200 bg-white p-3.5 text-xs text-slate-600">
                        <div className="flex justify-between">
                            <span>Metode</span>
                            <span className="font-semibold text-slate-800">{transaction.payment_method_label}</span>
                        </div>
                        <div className="mt-1 flex justify-between">
                            <span>Status</span>
                            {transaction.status === 'voided' ? (
                                <span className="rounded-full bg-rose-50 px-2 py-0.5 text-[10px] font-semibold text-rose-700">
                                    Dibatalkan
                                </span>
                            ) : transaction.is_fully_returned ? (
                                <span className="rounded-full bg-amber-50 px-2 py-0.5 text-[10px] font-semibold text-amber-700">
                                    Retur penuh
                                </span>
                            ) : (
                                <span className="rounded-full bg-emerald-50 px-2 py-0.5 text-[10px] font-semibold text-emerald-700">
                                    Lunas
                                </span>
                            )}
                        </div>
                    </div>
                </div>
            </div>
        </AppLayout>
    );
}
