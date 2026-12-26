import { Head, Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import Icon from '../../components/Icon';
import AppLayout from '../../layouts/AppLayout';
import { parseNumber, rupiah } from '../../lib/format';
import type { SharedProps } from '../../types';

type PurchaseDetail = {
    id: number;
    code: string;
    status: 'ordered' | 'received' | 'cancelled';
    status_label: string;
    ordered_at: string;
    due_date: string | null;
    note: string | null;
    total: number;
    paid_amount: number;
    outstanding: number;
    is_overdue: boolean;
    supplier: { id: number; name: string };
    created_by: string;
    received_by: string | null;
    received_at: string | null;
    items: {
        id: number;
        product_name: string;
        qty: number;
        cost: number;
        subtotal: number;
        expires_at: string | null;
    }[];
    payments: { paid_at: string; method_label: string; amount: number; cashier: string; note: string | null }[];
};

const statusClass: Record<PurchaseDetail['status'], string> = {
    ordered: 'border-amber-200 bg-amber-50 text-amber-700',
    received: 'border-emerald-200 bg-emerald-50 text-emerald-700',
    cancelled: 'border-slate-200 bg-slate-100 text-slate-500',
};

export default function Show({
    purchase,
    paymentMethods,
}: {
    purchase: PurchaseDetail;
    paymentMethods: { value: string; label: string }[];
}) {
    const { today } = usePage<SharedProps>().props;
    const [amount, setAmount] = useState(purchase.outstanding);
    const [paidAt, setPaidAt] = useState(today);
    const [method, setMethod] = useState('cash');
    const [note, setNote] = useState('');
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [processing, setProcessing] = useState(false);
    const [expires, setExpires] = useState<Record<number, string>>(
        Object.fromEntries(purchase.items.map((item) => [item.id, item.expires_at ?? ''])),
    );

    const inputClass =
        'h-9 w-full rounded-lg border border-slate-200 bg-white px-2.5 text-xs text-slate-800 outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15';
    const labelClass = 'mb-1 block text-[11px] font-medium text-slate-600';

    function receive() {
        const dates = Object.fromEntries(Object.entries(expires).map(([id, date]) => [id, date || null]));

        if (window.confirm('Terima barang? Stok produk akan bertambah.')) {
            router.post(`/purchases/${purchase.id}/receive`, { expires: dates }, { preserveScroll: true });
        }
    }

    function cancel() {
        if (window.confirm(`Batalkan pembelian ${purchase.code}?`)) {
            router.post(`/purchases/${purchase.id}/cancel`, {}, { preserveScroll: true });
        }
    }

    function pay(event: React.FormEvent) {
        event.preventDefault();
        setProcessing(true);
        router.post(
            `/purchases/${purchase.id}/payments`,
            { amount, paid_at: paidAt, payment_method: method, note: note || null },
            {
                preserveScroll: true,
                onError: (bag: Record<string, string>) => setErrors(bag),
                onSuccess: () => {
                    setErrors({});
                    setNote('');
                },
                onFinish: () => setProcessing(false),
            },
        );
    }

    return (
        <AppLayout title={`Pembelian ${purchase.code}`}>
            <Head title={`Pembelian ${purchase.code}`} />

            <div className="flex flex-wrap items-center justify-between gap-2.5">
                <div className="flex items-center gap-2">
                    <Link
                        href="/purchases"
                        className="flex h-8 w-8 items-center justify-center rounded-lg border border-slate-200 bg-white text-slate-500 transition hover:text-cyan-600"
                    >
                        <Icon name="arrow-left" className="h-4 w-4" />
                    </Link>
                    <div>
                        <h2 className="flex items-center gap-2 text-[15px] font-semibold tracking-tight text-slate-900">
                            {purchase.code}
                            <span
                                className={`rounded-full border px-2 py-0.5 text-[10px] font-semibold ${statusClass[purchase.status]}`}
                            >
                                {purchase.status_label}
                            </span>
                        </h2>
                        <p className="text-[11px] text-slate-500">
                            {purchase.supplier.name} · dipesan {purchase.ordered_at}
                            {purchase.due_date && ` · tempo ${purchase.due_date}`}
                            {purchase.is_overdue && <span className="font-semibold text-rose-600"> (terlambat)</span>}
                        </p>
                    </div>
                </div>

                {purchase.status === 'ordered' && (
                    <div className="flex gap-2">
                        <button
                            type="button"
                            onClick={receive}
                            className="inline-flex h-9 items-center gap-1.5 rounded-lg bg-emerald-600 px-3 text-xs font-semibold text-white transition hover:bg-emerald-700"
                        >
                            <Icon name="check" className="h-3.5 w-3.5" /> Terima Barang
                        </button>
                        {purchase.paid_amount === 0 && (
                            <button
                                type="button"
                                onClick={cancel}
                                className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-rose-200 px-3 text-xs font-semibold text-rose-600 transition hover:bg-rose-50"
                            >
                                Batalkan
                            </button>
                        )}
                    </div>
                )}
            </div>

            <div className="mt-3 grid gap-3 lg:grid-cols-[1fr_320px]">
                <div className="space-y-3">
                    <div className="overflow-hidden rounded-xl border border-slate-200 bg-white">
                        <table className="w-full text-xs">
                            <thead className="bg-slate-50 text-[11px] uppercase tracking-wide text-slate-500">
                                <tr>
                                    <th className="px-3 py-2 text-left">Produk</th>
                                    <th className="px-3 py-2 text-right">Qty</th>
                                    <th className="px-3 py-2 text-right">Harga beli</th>
                                    <th className="px-3 py-2 text-right">Subtotal</th>
                                </tr>
                            </thead>
                            <tbody className="divide-y divide-slate-100">
                                {purchase.items.map((item) => (
                                    <tr key={item.id}>
                                        <td className="px-3 py-2 font-medium text-slate-800">
                                            {item.product_name}
                                            {purchase.status === 'ordered' ? (
                                                <label className="mt-1 flex flex-wrap items-center gap-1.5 text-[11px] font-normal text-slate-500">
                                                    Kedaluwarsa
                                                    <input
                                                        type="date"
                                                        value={expires[item.id]}
                                                        onChange={(event) =>
                                                            setExpires({ ...expires, [item.id]: event.target.value })
                                                        }
                                                        className="h-7 rounded-md border border-slate-200 px-1.5 tabular-nums text-slate-700"
                                                    />
                                                </label>
                                            ) : (
                                                item.expires_at && (
                                                    <span className="block text-[11px] font-normal text-slate-500">
                                                        Kedaluwarsa {item.expires_at.split('-').reverse().join('/')}
                                                    </span>
                                                )
                                            )}
                                        </td>
                                        <td className="px-3 py-2 text-right tabular-nums text-slate-600">{item.qty}</td>
                                        <td className="px-3 py-2 text-right tabular-nums text-slate-600">
                                            {rupiah(item.cost)}
                                        </td>
                                        <td className="px-3 py-2 text-right tabular-nums font-medium text-slate-800">
                                            {rupiah(item.subtotal)}
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                            <tfoot className="bg-slate-50">
                                <tr>
                                    <td
                                        colSpan={3}
                                        className="px-3 py-2 text-right text-[11px] font-medium uppercase text-slate-500"
                                    >
                                        Total
                                    </td>
                                    <td className="px-3 py-2 text-right text-sm font-semibold tabular-nums text-slate-900">
                                        {rupiah(purchase.total)}
                                    </td>
                                </tr>
                            </tfoot>
                        </table>
                    </div>

                    {purchase.note && (
                        <p className="rounded-xl border border-slate-200 bg-white p-3 text-xs text-slate-600">
                            <span className="font-medium text-slate-700">Catatan:</span> {purchase.note}
                        </p>
                    )}

                    <div className="overflow-hidden rounded-xl border border-slate-200 bg-white">
                        <h3 className="border-b border-slate-100 px-3 py-2 text-[13px] font-semibold text-slate-800">
                            Riwayat Pembayaran
                        </h3>
                        {purchase.payments.length === 0 ? (
                            <p className="px-3 py-4 text-center text-xs text-slate-400">Belum ada pembayaran.</p>
                        ) : (
                            <table className="w-full text-xs">
                                <tbody className="divide-y divide-slate-100">
                                    {purchase.payments.map((payment, index) => (
                                        <tr key={index}>
                                            <td className="px-3 py-2 tabular-nums text-slate-600">{payment.paid_at}</td>
                                            <td className="px-3 py-2 text-slate-600">{payment.method_label}</td>
                                            <td className="px-3 py-2 text-slate-500">{payment.cashier}</td>
                                            <td className="px-3 py-2 text-slate-400">{payment.note ?? ''}</td>
                                            <td className="px-3 py-2 text-right tabular-nums font-medium text-emerald-700">
                                                {rupiah(payment.amount)}
                                            </td>
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                        )}
                    </div>
                </div>

                <div className="space-y-3">
                    <div className="rounded-xl border border-slate-200 bg-white p-3 text-xs">
                        <h3 className="text-[13px] font-semibold text-slate-800">Ringkasan</h3>
                        <dl className="mt-2 space-y-1.5">
                            <div className="flex justify-between">
                                <dt className="text-slate-500">Total</dt>
                                <dd className="tabular-nums font-medium text-slate-800">{rupiah(purchase.total)}</dd>
                            </div>
                            <div className="flex justify-between">
                                <dt className="text-slate-500">Dibayar</dt>
                                <dd className="tabular-nums font-medium text-emerald-700">
                                    {rupiah(purchase.paid_amount)}
                                </dd>
                            </div>
                            <div className="flex justify-between border-t border-slate-100 pt-1.5">
                                <dt className="font-medium text-slate-700">Sisa hutang</dt>
                                <dd className="tabular-nums font-semibold text-rose-600">
                                    {rupiah(purchase.outstanding)}
                                </dd>
                            </div>
                        </dl>
                        <p className="mt-2 text-[11px] text-slate-400">Dibuat oleh {purchase.created_by}</p>
                        {purchase.received_by && (
                            <p className="text-[11px] text-slate-400">
                                Diterima {purchase.received_by} · {purchase.received_at}
                            </p>
                        )}
                    </div>

                    {purchase.status !== 'cancelled' && purchase.outstanding > 0 && (
                        <form onSubmit={pay} className="rounded-xl border border-slate-200 bg-white p-3">
                            <h3 className="text-[13px] font-semibold text-slate-800">Catat Pembayaran</h3>
                            <div className="mt-2 space-y-2">
                                <div>
                                    <label htmlFor="amount" className={labelClass}>
                                        Jumlah
                                    </label>
                                    <input
                                        id="amount"
                                        type="text"
                                        inputMode="numeric"
                                        value={amount}
                                        onChange={(event) => setAmount(parseNumber(event.target.value))}
                                        className={`${inputClass} tabular-nums`}
                                        required
                                    />
                                    {errors.amount && <p className="mt-1 text-[11px] text-rose-600">{errors.amount}</p>}
                                </div>
                                <div>
                                    <label htmlFor="paid_at" className={labelClass}>
                                        Tanggal
                                    </label>
                                    <input
                                        id="paid_at"
                                        type="date"
                                        value={paidAt}
                                        onChange={(event) => setPaidAt(event.target.value)}
                                        className={`${inputClass} tabular-nums`}
                                        required
                                    />
                                    {errors.paid_at && (
                                        <p className="mt-1 text-[11px] text-rose-600">{errors.paid_at}</p>
                                    )}
                                </div>
                                <div>
                                    <label htmlFor="payment_method" className={labelClass}>
                                        Metode
                                    </label>
                                    <select
                                        id="payment_method"
                                        value={method}
                                        onChange={(event) => setMethod(event.target.value)}
                                        className={inputClass}
                                    >
                                        {paymentMethods.map((option) => (
                                            <option key={option.value} value={option.value}>
                                                {option.label}
                                            </option>
                                        ))}
                                    </select>
                                </div>
                                <div>
                                    <label htmlFor="payment_note" className={labelClass}>
                                        Catatan
                                    </label>
                                    <input
                                        id="payment_note"
                                        type="text"
                                        value={note}
                                        onChange={(event) => setNote(event.target.value)}
                                        className={inputClass}
                                    />
                                </div>
                            </div>
                            <button
                                type="submit"
                                disabled={processing}
                                className="mt-3 inline-flex h-9 w-full items-center justify-center gap-1.5 rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700 disabled:opacity-60"
                            >
                                <Icon name="wallet" className="h-3.5 w-3.5" /> Simpan Pembayaran
                            </button>
                        </form>
                    )}
                </div>
            </div>
        </AppLayout>
    );
}
