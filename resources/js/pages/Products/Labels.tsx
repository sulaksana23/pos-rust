import { Head, Link } from '@inertiajs/react';
import { useState } from 'react';

import Icon from '../../components/Icon';
import AppLayout from '../../layouts/AppLayout';
import { code128, isEncodable } from '../../lib/barcode';
import { rupiah } from '../../lib/format';

type LabelProduct = { id: number; name: string; code: string; price: number; stock: number };

function Label({ product }: { product: LabelProduct }) {
    const barcode = code128(product.code);

    return (
        <div className="break-inside-avoid rounded-md border border-slate-300 bg-white px-1.5 py-2 text-center text-black">
            <p className="truncate text-[11px] font-semibold">{product.name}</p>
            <svg
                viewBox={`0 0 ${barcode.width} 40`}
                preserveAspectRatio="none"
                role="img"
                aria-label={`Barcode ${product.code}`}
                className="mt-1 h-10 w-full"
            >
                {barcode.bars.map((bar) => (
                    <rect key={bar.x} x={bar.x} width={bar.width} height={40} />
                ))}
            </svg>
            <p className="font-mono text-[10px]">{product.code}</p>
            <p className="text-[13px] font-bold tabular-nums">{rupiah(product.price)}</p>
        </div>
    );
}

export default function Labels({ products, selected }: { products: LabelProduct[]; selected: number | null }) {
    const [query, setQuery] = useState('');
    const [copies, setCopies] = useState<Record<number, number>>(selected ? { [selected]: 1 } : {});

    const term = query.trim().toLowerCase();
    const matches = products.filter(
        (product) => product.name.toLowerCase().includes(term) || product.code.toLowerCase().includes(term),
    );
    const labels = products
        .filter((product) => isEncodable(product.code))
        .flatMap((product) =>
            Array.from({ length: copies[product.id] ?? 0 }, (_, index) => ({ key: `${product.id}-${index}`, product })),
        );

    function setCount(product: LabelProduct, count: number) {
        setCopies((current) => ({ ...current, [product.id]: Math.min(Math.max(count, 0), 200) }));
    }

    return (
        <AppLayout title="Label Barcode">
            <Head title="Label Barcode" />

            <div className="flex flex-wrap items-center justify-between gap-2.5 print:hidden">
                <div>
                    <h2 className="text-[15px] font-semibold tracking-tight text-slate-900">Label Barcode</h2>
                    <p className="mt-0.5 text-xs text-slate-500">
                        Isi jumlah label tiap produk, lalu cetak. Produk tanpa barcode memakai SKU.
                    </p>
                </div>
                <div className="flex gap-2">
                    <Link
                        href="/products"
                        className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 text-xs font-semibold text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                    >
                        <Icon name="arrow-left" className="h-3.5 w-3.5" /> Kembali
                    </Link>
                    <button
                        type="button"
                        disabled={labels.length === 0}
                        onClick={() => window.print()}
                        className="inline-flex h-9 items-center gap-1.5 rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700 disabled:opacity-40"
                    >
                        <Icon name="printer" className="h-3.5 w-3.5" /> Cetak {labels.length} label
                    </button>
                </div>
            </div>

            <div className="mt-3 grid items-start gap-3 lg:grid-cols-[320px_minmax(0,1fr)] print:mt-0 print:block">
                <div className="rounded-xl border border-slate-200 bg-white print:hidden">
                    <input
                        type="text"
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        placeholder="Cari nama atau kode..."
                        aria-label="Cari produk"
                        className="h-10 w-full rounded-t-xl border-b border-slate-100 px-3 text-xs outline-none"
                    />
                    <ul className="max-h-[60vh] divide-y divide-slate-100 overflow-y-auto">
                        {matches.map((product) => (
                            <li key={product.id} className="flex items-center gap-2 px-3 py-2">
                                <div className="min-w-0 flex-1">
                                    <p className="truncate text-xs font-medium text-slate-800">{product.name}</p>
                                    <p className="truncate font-mono text-[10px] text-slate-400">{product.code}</p>
                                </div>
                                {!isEncodable(product.code) && (
                                    <span className="text-[10px] text-rose-600">Kode tidak bisa dijadikan barcode</span>
                                )}
                                <button
                                    type="button"
                                    disabled={!isEncodable(product.code)}
                                    onClick={() => setCount(product, product.stock)}
                                    className="text-[10px] font-semibold text-cyan-700 hover:underline"
                                >
                                    Sesuai stok
                                </button>
                                <input
                                    type="number"
                                    min={0}
                                    max={200}
                                    disabled={!isEncodable(product.code)}
                                    value={copies[product.id] ?? 0}
                                    onChange={(event) => setCount(product, Number(event.target.value) || 0)}
                                    aria-label={`Jumlah label ${product.name}`}
                                    className="h-8 w-16 rounded-md border border-slate-200 px-2 text-right text-xs tabular-nums outline-none focus:border-cyan-500"
                                />
                            </li>
                        ))}
                        {matches.length === 0 && (
                            <li className="px-3 py-6 text-center text-xs text-slate-400">Produk tidak ditemukan.</li>
                        )}
                    </ul>
                </div>

                {labels.length > 0 ? (
                    <div className="grid grid-cols-2 gap-2 sm:grid-cols-3 xl:grid-cols-4 print:grid-cols-4 print:p-1">
                        {labels.map((label) => (
                            <Label key={label.key} product={label.product} />
                        ))}
                    </div>
                ) : (
                    <p className="rounded-xl border border-dashed border-slate-300 px-4 py-12 text-center text-xs text-slate-400 print:hidden">
                        Belum ada label. Isi jumlahnya di daftar produk.
                    </p>
                )}
            </div>
        </AppLayout>
    );
}
