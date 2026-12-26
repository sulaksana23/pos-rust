import { Head, Link, router, useForm, usePage } from '@inertiajs/react';
import { useState } from 'react';

import Icon from '../../components/Icon';
import Pagination from '../../components/Pagination';
import AppLayout from '../../layouts/AppLayout';
import type { Paginator, SharedProps } from '../../types';

type Transfer = {
    id: number;
    status: 'sent' | 'received' | 'cancelled';
    outgoing: boolean;
    from: string;
    to: string;
    user: string;
    note: string | null;
    created_at: string;
    items: { id: number; name: string; qty: number; qty_received: number | null }[];
};
type Row = { product_id: string; qty: string };

const emptyRow: Row = { product_id: '', qty: '' };
const inputClass =
    'h-9 w-full rounded-lg border border-slate-200 bg-white px-2.5 text-xs text-slate-800 outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15';
const labelClass = 'mb-1 block text-[11px] font-medium text-slate-600';

export default function Index({
    transfers,
    destinations,
    products,
    canSend,
}: {
    transfers: Paginator<Transfer>;
    destinations: { id: number; name: string }[];
    products: { id: number; label: string; stock: number }[];
    canSend: boolean;
}) {
    const { branch } = usePage<SharedProps>().props;
    const [destination, setDestination] = useState('');
    const [note, setNote] = useState('');
    const [rows, setRows] = useState<Row[]>([emptyRow]);
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [processing, setProcessing] = useState(false);

    const update = (index: number, patch: Partial<Row>) =>
        setRows(rows.map((row, current) => (current === index ? { ...row, ...patch } : row)));

    function submit(event: React.FormEvent) {
        event.preventDefault();
        setProcessing(true);
        router.post(
            '/stock-transfers',
            {
                to_branch_id: Number(destination),
                note: note || null,
                items: rows.map((row) => ({ product_id: Number(row.product_id), qty: Number(row.qty) })),
            },
            {
                preserveScroll: true,
                onError: (bag: Record<string, string>) => setErrors(bag),
                onSuccess: () => {
                    setErrors({});
                    setNote('');
                    setRows([emptyRow]);
                },
                onFinish: () => setProcessing(false),
            },
        );
    }

    return (
        <AppLayout title="Kirim Stok">
            <Head title="Kirim Stok" />

            <h2 className="flex items-center gap-2 text-[15px] font-semibold tracking-tight text-slate-900">
                <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-cyan-50 text-cyan-600">
                    <Icon name="arrows-right-left" className="h-4 w-4" />
                </span>
                Kirim Stok
            </h2>
            <p className="mt-0.5 text-xs text-slate-500">
                {canSend
                    ? `Stok keluar dari ${branch.name} saat dikirim, dan masuk ke cabang tujuan setelah dihitung di sana.`
                    : 'Hitung barang yang sampai, lalu terima agar masuk ke stok cabang ini.'}
            </p>

            <div className={`mt-3 grid items-start gap-3 ${canSend ? 'lg:grid-cols-[minmax(0,1fr)_400px]' : ''}`}>
                {!canSend ? null : destinations.length === 0 ? (
                    <div className="rounded-xl border border-slate-200 bg-white p-6 text-center text-xs text-slate-500 lg:order-2">
                        Baru ada satu cabang.{' '}
                        <Link href="/branches" className="font-semibold text-cyan-700 underline">
                            Tambah cabang
                        </Link>{' '}
                        dulu untuk mengirim stok.
                    </div>
                ) : (
                    <form
                        onSubmit={submit}
                        className="space-y-3 rounded-xl border border-slate-200 bg-white p-3.5 lg:order-2"
                    >
                        <div>
                            <label htmlFor="to_branch_id" className={labelClass}>
                                Cabang tujuan
                            </label>
                            <select
                                id="to_branch_id"
                                required
                                value={destination}
                                onChange={(event) => setDestination(event.target.value)}
                                className={inputClass}
                            >
                                <option value="">Pilih cabang</option>
                                {destinations.map((option) => (
                                    <option key={option.id} value={option.id}>
                                        {option.name}
                                    </option>
                                ))}
                            </select>
                            {errors.to_branch_id && (
                                <p className="mt-1 text-[11px] text-rose-600">{errors.to_branch_id}</p>
                            )}
                        </div>
                        <div className="space-y-2">
                            {rows.map((row, index) => {
                                const stock = products.find((product) => String(product.id) === row.product_id)?.stock;

                                return (
                                    <div key={index} className="flex items-center gap-2">
                                        <select
                                            aria-label="Produk"
                                            required
                                            value={row.product_id}
                                            onChange={(event) => update(index, { product_id: event.target.value })}
                                            className={`${inputClass} min-w-0 flex-1`}
                                        >
                                            <option value="">Pilih produk</option>
                                            {products.map((product) => (
                                                <option key={product.id} value={product.id}>
                                                    {product.label}, stok {product.stock}
                                                </option>
                                            ))}
                                        </select>
                                        <input
                                            type="number"
                                            aria-label="Jumlah"
                                            placeholder="Jumlah"
                                            required
                                            min={1}
                                            max={stock}
                                            value={row.qty}
                                            onChange={(event) => update(index, { qty: event.target.value })}
                                            className={`${inputClass} !w-20 shrink-0 tabular-nums`}
                                        />
                                        <button
                                            type="button"
                                            aria-label="Hapus baris"
                                            disabled={rows.length === 1}
                                            onClick={() => setRows(rows.filter((_, current) => current !== index))}
                                            className="flex h-8 w-6 shrink-0 items-center justify-center text-slate-400 transition hover:text-rose-600 disabled:opacity-30"
                                        >
                                            <Icon name="trash" className="h-3.5 w-3.5" />
                                        </button>
                                    </div>
                                );
                            })}
                            <button
                                type="button"
                                onClick={() => setRows([...rows, emptyRow])}
                                className="text-[11px] font-semibold text-cyan-700 hover:underline"
                            >
                                Tambah produk
                            </button>
                            {errors.items && <p className="text-[11px] text-rose-600">{errors.items}</p>}
                        </div>
                        <input
                            type="text"
                            aria-label="Catatan"
                            placeholder="Catatan (opsional)"
                            maxLength={255}
                            value={note}
                            onChange={(event) => setNote(event.target.value)}
                            className={inputClass}
                        />
                        <button
                            type="submit"
                            disabled={processing}
                            className="h-9 w-full rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700 disabled:opacity-60"
                        >
                            Kirim stok
                        </button>
                    </form>
                )}

                <div>
                    <ul className="divide-y divide-slate-100 overflow-hidden rounded-xl border border-slate-200 bg-white">
                        {transfers.data.map((transfer) => (
                            <TransferRow key={transfer.id} transfer={transfer} canSend={canSend} />
                        ))}
                        {transfers.data.length === 0 && (
                            <li className="px-4 py-10 text-center text-xs text-slate-400">Belum ada kiriman stok.</li>
                        )}
                    </ul>
                    <Pagination links={transfers.links} />
                </div>
            </div>
        </AppLayout>
    );
}

function itemLabel(item: Transfer['items'][number]): string {
    const short = item.qty_received !== null ? item.qty - item.qty_received : 0;

    return short > 0
        ? `${item.name} (${item.qty_received} dari ${item.qty}, kurang ${short})`
        : `${item.name} (${item.qty})`;
}

function TransferRow({ transfer, canSend }: { transfer: Transfer; canSend: boolean }) {
    const waiting = transfer.status === 'sent';
    const form = useForm({ received: Object.fromEntries(transfer.items.map((item) => [item.id, item.qty])) });
    const [label, tone] = {
        sent: ['Di jalan', 'bg-amber-50 text-amber-700'],
        received: ['Diterima', 'bg-emerald-50 text-emerald-700'],
        cancelled: ['Dibatalkan', 'bg-slate-100 text-slate-600'],
    }[transfer.status];

    function receive(event: React.FormEvent) {
        event.preventDefault();
        form.post(`/stock-transfers/${transfer.id}/receive`, { preserveScroll: true });
    }

    function cancel() {
        if (window.confirm('Batalkan kiriman ini? Stoknya kembali ke cabang ini.')) {
            router.post(`/stock-transfers/${transfer.id}/cancel`, {}, { preserveScroll: true });
        }
    }

    return (
        <li className="px-3.5 py-3 text-xs">
            <div className="flex items-start gap-3">
                <div className="min-w-0 flex-1">
                    <p className="font-medium text-slate-800">
                        {transfer.outgoing ? `Ke ${transfer.to}` : `Dari ${transfer.from}`}
                    </p>
                    <p className="text-slate-600">{transfer.items.map(itemLabel).join(', ')}</p>
                    <p className="mt-0.5 text-[11px] text-slate-500 tabular-nums">
                        {transfer.created_at}, {transfer.user}
                        {transfer.note && `, ${transfer.note}`}
                    </p>
                </div>
                <span className={`shrink-0 rounded-full px-2 py-0.5 text-[11px] font-semibold ${tone}`}>{label}</span>
            </div>

            {waiting && transfer.outgoing && canSend && (
                <button
                    type="button"
                    onClick={cancel}
                    className="mt-2 h-8 rounded-lg border border-slate-200 px-2.5 text-[11px] font-semibold text-slate-600 transition hover:bg-slate-50"
                >
                    Batalkan kiriman
                </button>
            )}

            {waiting && !transfer.outgoing && (
                <form onSubmit={receive} className="mt-3 rounded-lg border border-cyan-200 bg-cyan-50/50 p-3">
                    <p className="font-semibold text-slate-800">Hitung barang yang sampai</p>
                    <div className="mt-2 space-y-2">
                        {transfer.items.map((item) => (
                            <label key={item.id} className="flex items-center justify-between gap-3 text-slate-700">
                                <span className="min-w-0">
                                    {item.name} <span className="text-slate-500">(dikirim {item.qty})</span>
                                </span>
                                <input
                                    type="number"
                                    min={0}
                                    max={item.qty}
                                    required
                                    value={form.data.received[item.id]}
                                    onChange={(event) =>
                                        form.setData('received', {
                                            ...form.data.received,
                                            [item.id]: Number(event.target.value),
                                        })
                                    }
                                    className="h-8 w-20 shrink-0 rounded-lg border border-slate-200 bg-white px-2 tabular-nums"
                                />
                            </label>
                        ))}
                    </div>
                    {Object.values(form.errors).map((message) => (
                        <p key={message} className="mt-2 text-[11px] text-rose-600">
                            {message}
                        </p>
                    ))}
                    <button
                        type="submit"
                        disabled={form.processing}
                        className="mt-3 h-9 rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700 disabled:opacity-60"
                    >
                        Terima kiriman
                    </button>
                </form>
            )}
        </li>
    );
}
