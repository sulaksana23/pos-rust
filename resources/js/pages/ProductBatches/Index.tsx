import { Head, router, useForm } from '@inertiajs/react';
import { useState } from 'react';

import Icon from '../../components/Icon';
import AppLayout from '../../layouts/AppLayout';
import { rupiah } from '../../lib/format';

type Batch = {
    id: number;
    product_name: string;
    product_sku: string;
    expires_at: string;
    days_left: number;
    qty: number;
    loss: number;
};

const inputClass =
    'h-9 w-full rounded-lg border border-slate-200 bg-white px-2.5 text-xs text-slate-800 outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15';
const labelClass = 'mb-1 block text-[11px] font-medium text-slate-600';

function daysLabel(days: number): string {
    if (days < 0) return `Lewat ${-days} hari`;

    return days === 0 ? 'Hari ini' : `${days} hari lagi`;
}

export default function Index({
    batches,
    products,
    warningDays,
}: {
    batches: Batch[];
    products: { id: number; label: string }[];
    warningDays: number;
}) {
    const expired = batches.filter((batch) => batch.days_left < 0);
    const soon = batches.filter((batch) => batch.days_left >= 0 && batch.days_left <= warningDays);
    const views = {
        attention: { label: 'Perlu perhatian', rows: [...expired, ...soon] },
        all: { label: 'Semua', rows: batches },
    };
    const [view, setView] = useState<keyof typeof views>('attention');
    const rows = views[view].rows;
    const loss = expired.reduce((sum, batch) => sum + batch.loss, 0);

    return (
        <AppLayout title="Kedaluwarsa">
            <Head title="Kedaluwarsa" />

            <div className="flex flex-wrap items-end justify-between gap-2.5">
                <div>
                    <h2 className="flex items-center gap-2 text-[15px] font-semibold tracking-tight text-slate-900">
                        <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-cyan-50 text-cyan-600">
                            <Icon name="calendar-days" className="h-4 w-4" />
                        </span>
                        Kedaluwarsa
                    </h2>
                    <p className="mt-0.5 max-w-xl text-xs text-slate-500">
                        Sisa per tanggal adalah perkiraan: barang dengan tanggal terlama dianggap terjual lebih dulu.
                        Cocokkan dengan rak sebelum membuang.
                    </p>
                </div>
                <div className="sm:text-right">
                    <p className="text-[13px] font-semibold text-rose-700">{expired.length} sudah lewat</p>
                    <p className="text-[11px] text-slate-500">
                        Modal {rupiah(loss)}. {soon.length} lagi dalam {warningDays} hari.
                    </p>
                </div>
            </div>

            <div className="mt-3 grid items-start gap-3 lg:grid-cols-[minmax(0,1fr)_300px]">
                <div>
                    <div className="mb-2 flex gap-1.5">
                        {(Object.keys(views) as (keyof typeof views)[]).map((key) => (
                            <button
                                key={key}
                                type="button"
                                aria-pressed={view === key}
                                onClick={() => setView(key)}
                                className={`rounded-full border px-2.5 py-1 text-[11px] font-medium transition ${view === key ? 'border-cyan-500 bg-cyan-50 text-cyan-700' : 'border-slate-200 bg-white text-slate-500 hover:border-slate-300'}`}
                            >
                                {views[key].label} ({views[key].rows.length})
                            </button>
                        ))}
                    </div>
                    <ul className="divide-y divide-slate-100 overflow-hidden rounded-xl border border-slate-200 bg-white">
                        {rows.map((batch) => (
                            <BatchRow key={batch.id} batch={batch} warningDays={warningDays} />
                        ))}
                        {rows.length === 0 && (
                            <li className="px-4 py-10 text-center text-xs text-slate-400">
                                {batches.length === 0
                                    ? 'Belum ada tanggal kedaluwarsa. Isi saat membuat atau menerima pembelian, atau lewat formulir di halaman ini.'
                                    : `Tidak ada yang kedaluwarsa dalam ${warningDays} hari.`}
                            </li>
                        )}
                    </ul>
                </div>

                <DateForm products={products} />
            </div>
        </AppLayout>
    );
}

function BatchRow({ batch, warningDays }: { batch: Batch; warningDays: number }) {
    const [discarding, setDiscarding] = useState(false);
    const form = useForm({ qty: batch.qty });
    const tone =
        batch.days_left < 0
            ? 'bg-rose-50 text-rose-700'
            : batch.days_left <= warningDays
              ? 'bg-amber-50 text-amber-700'
              : 'bg-slate-100 text-slate-600';

    function discard(event: React.FormEvent) {
        event.preventDefault();
        form.post(`/expiry/${batch.id}/discard`, { preserveScroll: true, onSuccess: () => setDiscarding(false) });
    }

    function forget() {
        if (window.confirm(`Hapus catatan tanggal ${batch.product_name}? Stok tidak berubah.`)) {
            router.delete(`/expiry/${batch.id}`, { preserveScroll: true });
        }
    }

    return (
        <li className="px-3.5 py-3">
            <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
                <div className="min-w-40 flex-1">
                    <p className="text-[13px] font-medium text-slate-800">{batch.product_name}</p>
                    <p className="text-[11px] text-slate-500 tabular-nums">
                        {batch.expires_at.split('-').reverse().join('/')}, sisa {batch.qty}
                    </p>
                </div>
                <span className={`rounded-full px-2 py-0.5 text-[11px] font-semibold tabular-nums ${tone}`}>
                    {daysLabel(batch.days_left)}
                </span>
                <div className="flex gap-1.5">
                    <button
                        type="button"
                        onClick={() => setDiscarding(!discarding)}
                        className="h-8 rounded-lg border border-rose-200 px-2.5 text-[11px] font-semibold text-rose-700 transition hover:bg-rose-50"
                    >
                        Buang
                    </button>
                    <button
                        type="button"
                        onClick={forget}
                        className="h-8 rounded-lg px-2 text-[11px] font-medium text-slate-500 transition hover:bg-slate-50"
                    >
                        Hapus catatan
                    </button>
                </div>
            </div>
            {discarding && (
                <form onSubmit={discard} className="mt-2 flex flex-wrap items-center gap-2 text-xs text-slate-600">
                    <label htmlFor={`discard-${batch.id}`}>Jumlah dibuang</label>
                    <input
                        id={`discard-${batch.id}`}
                        type="number"
                        min={1}
                        max={batch.qty}
                        required
                        value={form.data.qty}
                        onChange={(event) => form.setData('qty', Number(event.target.value))}
                        className="h-8 w-20 rounded-lg border border-slate-200 px-2 tabular-nums"
                    />
                    <button
                        type="submit"
                        disabled={form.processing}
                        className="h-8 rounded-lg bg-rose-600 px-2.5 text-[11px] font-semibold text-white transition hover:bg-rose-700 disabled:opacity-60"
                    >
                        Kurangi stok
                    </button>
                    {form.errors.qty && <p className="w-full text-[11px] text-rose-600">{form.errors.qty}</p>}
                </form>
            )}
        </li>
    );
}

function DateForm({ products }: { products: { id: number; label: string }[] }) {
    const { data, setData, post, processing, errors, reset } = useForm({ product_id: '', qty: '', expires_at: '' });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        post('/expiry', { preserveScroll: true, onSuccess: () => reset() });
    }

    return (
        <form onSubmit={submit} className="space-y-3 rounded-xl border border-slate-200 bg-white p-3.5">
            <div>
                <h3 className="text-[13px] font-semibold text-slate-800">Beri tanggal stok yang ada</h3>
                <p className="mt-0.5 text-[11px] text-slate-500">Jumlah stok tidak berubah.</p>
            </div>
            <div>
                <label htmlFor="batch_product" className={labelClass}>
                    Produk
                </label>
                <select
                    id="batch_product"
                    required
                    value={data.product_id}
                    onChange={(event) => setData('product_id', event.target.value)}
                    className={inputClass}
                >
                    <option value="">Pilih produk</option>
                    {products.map((product) => (
                        <option key={product.id} value={product.id}>
                            {product.label}
                        </option>
                    ))}
                </select>
                {errors.product_id && <p className="mt-1 text-[11px] text-rose-600">{errors.product_id}</p>}
            </div>
            <div className="grid grid-cols-[90px_1fr] gap-2">
                <div>
                    <label htmlFor="batch_qty" className={labelClass}>
                        Jumlah
                    </label>
                    <input
                        id="batch_qty"
                        type="number"
                        min={1}
                        required
                        value={data.qty}
                        onChange={(event) => setData('qty', event.target.value)}
                        className={`${inputClass} tabular-nums`}
                    />
                </div>
                <div>
                    <label htmlFor="batch_date" className={labelClass}>
                        Kedaluwarsa
                    </label>
                    <input
                        id="batch_date"
                        type="date"
                        required
                        value={data.expires_at}
                        onChange={(event) => setData('expires_at', event.target.value)}
                        className={`${inputClass} tabular-nums`}
                    />
                </div>
            </div>
            {errors.qty && <p className="text-[11px] text-rose-600">{errors.qty}</p>}
            {errors.expires_at && <p className="text-[11px] text-rose-600">{errors.expires_at}</p>}
            <button
                type="submit"
                disabled={processing}
                className="h-9 w-full rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700 disabled:opacity-60"
            >
                Simpan tanggal
            </button>
        </form>
    );
}
