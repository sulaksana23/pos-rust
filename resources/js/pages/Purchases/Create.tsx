import { Head, Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import Icon from '../../components/Icon';
import AppLayout from '../../layouts/AppLayout';
import { rupiah, parseNumber } from '../../lib/format';
import type { SharedProps } from '../../types';

type SupplierOption = { id: number; name: string };
type ProductOption = { id: number; label: string; cost: number; stock: number };
type ItemRow = { product_id: string; qty: number; cost: number; expires_at: string };

const emptyItem: ItemRow = { product_id: '', qty: 1, cost: 0, expires_at: '' };

export default function Create({ suppliers, products }: { suppliers: SupplierOption[]; products: ProductOption[] }) {
    const { today } = usePage<SharedProps>().props;
    const [supplierId, setSupplierId] = useState('');
    const [orderedAt, setOrderedAt] = useState(today);
    const [dueDate, setDueDate] = useState('');
    const [note, setNote] = useState('');
    const [receiveNow, setReceiveNow] = useState(false);
    const [items, setItems] = useState<ItemRow[]>([emptyItem]);
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [processing, setProcessing] = useState(false);

    const inputClass =
        'h-9 w-full rounded-lg border border-slate-200 bg-white px-2.5 text-xs text-slate-800 outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15';
    const labelClass = 'mb-1 block text-[11px] font-medium text-slate-600';
    const total = items.reduce((sum, item) => sum + item.qty * item.cost, 0);

    function updateItem(index: number, patch: Partial<ItemRow>) {
        setItems(items.map((item, current) => (current === index ? { ...item, ...patch } : item)));
    }

    function pickProduct(index: number, value: string) {
        const product = products.find((option) => String(option.id) === value);
        updateItem(index, { product_id: value, cost: product ? product.cost : 0 });
    }

    function submit(event: React.FormEvent) {
        event.preventDefault();
        setProcessing(true);
        router.post(
            '/purchases',
            {
                supplier_id: Number(supplierId),
                ordered_at: orderedAt,
                due_date: dueDate || null,
                note: note || null,
                receive_now: receiveNow,
                items: items.map((item) => ({
                    product_id: Number(item.product_id),
                    qty: item.qty,
                    cost: item.cost,
                    expires_at: item.expires_at || null,
                })),
            },
            {
                onError: (bag: Record<string, string>) => setErrors(bag),
                onFinish: () => setProcessing(false),
            },
        );
    }

    return (
        <AppLayout title="Buat Pembelian">
            <Head title="Buat Pembelian" />

            <div className="flex items-center gap-2">
                <Link
                    href="/purchases"
                    className="flex h-8 w-8 items-center justify-center rounded-lg border border-slate-200 bg-white text-slate-500 transition hover:text-cyan-600"
                >
                    <Icon name="arrow-left" className="h-4 w-4" />
                </Link>
                <h2 className="text-[15px] font-semibold tracking-tight text-slate-900">Buat Pembelian</h2>
            </div>

            <form onSubmit={submit} className="mt-3 grid gap-3 lg:grid-cols-[1fr_320px]">
                <div className="space-y-3">
                    <div className="rounded-xl border border-slate-200 bg-white p-3">
                        <div className="grid gap-2 sm:grid-cols-3">
                            <div>
                                <label htmlFor="supplier_id" className={labelClass}>
                                    Supplier
                                </label>
                                <select
                                    id="supplier_id"
                                    value={supplierId}
                                    onChange={(event) => setSupplierId(event.target.value)}
                                    className={inputClass}
                                    required
                                >
                                    <option value="">Pilih supplier</option>
                                    {suppliers.map((supplier) => (
                                        <option key={supplier.id} value={supplier.id}>
                                            {supplier.name}
                                        </option>
                                    ))}
                                </select>
                                {errors.supplier_id && (
                                    <p className="mt-1 text-[11px] text-rose-600">{errors.supplier_id}</p>
                                )}
                            </div>
                            <div>
                                <label htmlFor="ordered_at" className={labelClass}>
                                    Tanggal pesan
                                </label>
                                <input
                                    id="ordered_at"
                                    type="date"
                                    value={orderedAt}
                                    onChange={(event) => setOrderedAt(event.target.value)}
                                    className={`${inputClass} tabular-nums`}
                                    required
                                />
                                {errors.ordered_at && (
                                    <p className="mt-1 text-[11px] text-rose-600">{errors.ordered_at}</p>
                                )}
                            </div>
                            <div>
                                <label htmlFor="due_date" className={labelClass}>
                                    Jatuh tempo
                                </label>
                                <input
                                    id="due_date"
                                    type="date"
                                    value={dueDate}
                                    onChange={(event) => setDueDate(event.target.value)}
                                    className={`${inputClass} tabular-nums`}
                                />
                                {errors.due_date && <p className="mt-1 text-[11px] text-rose-600">{errors.due_date}</p>}
                            </div>
                        </div>
                        <div className="mt-2">
                            <label htmlFor="note" className={labelClass}>
                                Catatan
                            </label>
                            <input
                                id="note"
                                type="text"
                                value={note}
                                onChange={(event) => setNote(event.target.value)}
                                className={inputClass}
                            />
                        </div>
                    </div>

                    <div className="rounded-xl border border-slate-200 bg-white p-3">
                        <div className="flex items-center justify-between">
                            <h3 className="text-[13px] font-semibold text-slate-800">Barang</h3>
                            <button
                                type="button"
                                onClick={() => setItems([...items, emptyItem])}
                                className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-slate-200 px-2.5 text-xs font-medium text-slate-600 transition hover:bg-slate-50"
                            >
                                <Icon name="plus" className="h-3.5 w-3.5" /> Tambah baris
                            </button>
                        </div>
                        {errors.items && <p className="mt-1 text-[11px] text-rose-600">{errors.items}</p>}

                        <div className="mt-2 space-y-2">
                            {items.map((item, index) => (
                                <div key={index} className="flex flex-wrap items-end gap-2">
                                    <div className="min-w-[200px] flex-1">
                                        <label htmlFor={`product-${index}`} className={labelClass}>
                                            Produk
                                        </label>
                                        <select
                                            id={`product-${index}`}
                                            value={item.product_id}
                                            onChange={(event) => pickProduct(index, event.target.value)}
                                            className={inputClass}
                                            required
                                        >
                                            <option value="">Pilih produk</option>
                                            {products.map((product) => (
                                                <option key={product.id} value={product.id}>
                                                    {product.label}
                                                </option>
                                            ))}
                                        </select>
                                    </div>
                                    <div className="w-20">
                                        <label htmlFor={`qty-${index}`} className={labelClass}>
                                            Qty
                                        </label>
                                        <input
                                            id={`qty-${index}`}
                                            type="number"
                                            min={1}
                                            value={item.qty}
                                            onChange={(event) => updateItem(index, { qty: Number(event.target.value) })}
                                            className={`${inputClass} tabular-nums`}
                                            required
                                        />
                                    </div>
                                    <div className="w-32">
                                        <label htmlFor={`cost-${index}`} className={labelClass}>
                                            Harga beli
                                        </label>
                                        <input
                                            id={`cost-${index}`}
                                            type="text"
                                            inputMode="numeric"
                                            value={item.cost}
                                            onChange={(event) =>
                                                updateItem(index, { cost: parseNumber(event.target.value) })
                                            }
                                            className={`${inputClass} tabular-nums`}
                                            required
                                        />
                                    </div>
                                    <div className="w-36">
                                        <label htmlFor={`expires-${index}`} className={labelClass}>
                                            Kedaluwarsa
                                        </label>
                                        <input
                                            id={`expires-${index}`}
                                            type="date"
                                            value={item.expires_at}
                                            onChange={(event) => updateItem(index, { expires_at: event.target.value })}
                                            className={`${inputClass} tabular-nums`}
                                        />
                                    </div>
                                    <div className="w-24 pb-2 text-right text-xs font-medium tabular-nums text-slate-700">
                                        {rupiah(item.qty * item.cost)}
                                    </div>
                                    <button
                                        type="button"
                                        onClick={() => setItems(items.filter((_, current) => current !== index))}
                                        disabled={items.length === 1}
                                        className="mb-0.5 flex h-8 w-8 items-center justify-center rounded-md text-slate-400 transition hover:bg-rose-50 hover:text-rose-600 disabled:opacity-40"
                                        title="Hapus baris"
                                    >
                                        <Icon name="trash" className="h-3.5 w-3.5" />
                                    </button>
                                </div>
                            ))}
                        </div>
                    </div>
                </div>

                <div className="h-fit rounded-xl border border-slate-200 bg-white p-3">
                    <h3 className="text-[13px] font-semibold text-slate-800">Ringkasan</h3>
                    <div className="mt-2 flex items-center justify-between text-xs text-slate-600">
                        <span>Total</span>
                        <span className="text-sm font-semibold tabular-nums text-slate-900">{rupiah(total)}</span>
                    </div>
                    <label className="mt-3 flex items-center gap-2 text-xs text-slate-700">
                        <input
                            type="checkbox"
                            checked={receiveNow}
                            onChange={(event) => setReceiveNow(event.target.checked)}
                            className="h-4 w-4 rounded border-slate-300 text-cyan-600"
                        />
                        Barang langsung diterima
                    </label>
                    <p className="mt-1 text-[11px] text-slate-500">
                        Jika dicentang, stok bertambah dan harga beli produk diperbarui sekarang.
                    </p>
                    <button
                        type="submit"
                        disabled={processing}
                        className="mt-3 inline-flex h-9 w-full items-center justify-center gap-1.5 rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700 disabled:opacity-60"
                    >
                        <Icon name="check" className="h-3.5 w-3.5" /> Simpan Pembelian
                    </button>
                </div>
            </form>
        </AppLayout>
    );
}
