import { Head, Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import Icon from '../../components/Icon';
import Pagination from '../../components/Pagination';
import AppLayout from '../../layouts/AppLayout';
import { rupiah } from '../../lib/format';
import type { Paginator, SharedProps } from '../../types';

type ProductRow = {
    id: number;
    sku: string;
    name: string;
    category: string | null;
    price: number;
    cost: number;
    stock: number;
    stock_alert: number;
    wholesale_min_qty: number | null;
    wholesale_price: number | null;
    is_active: boolean;
    is_low_stock: boolean;
    stock_total: number;
    has_transactions: boolean;
};

type Summary = { total: number; low: number; inactive: number };
type Filters = { q: string | null; category: string | null };

export default function Index({
    products,
    summary,
    categories,
    filters,
}: {
    products: Paginator<ProductRow>;
    summary: Summary;
    categories: string[];
    filters: Filters;
}) {
    const user = usePage<SharedProps>().props.auth.user;
    const [query, setQuery] = useState(filters.q ?? '');

    function apply(next: Partial<Filters>) {
        const merged = { q: filters.q ?? '', category: filters.category ?? '', ...next };

        router.get('/products', Object.fromEntries(Object.entries(merged).filter(([, value]) => value !== '')), {
            preserveState: true,
            preserveScroll: true,
            replace: true,
        });
    }

    function remove(product: ProductRow) {
        if (window.confirm(`Hapus produk ${product.name}?`)) {
            router.delete(`/products/${product.id}`, { preserveScroll: true });
        }
    }

    return (
        <AppLayout title="Produk">
            <Head title="Produk" />

            <div className="flex flex-wrap items-center justify-between gap-2.5">
                <div className="flex flex-1 flex-wrap items-center gap-2">
                    <form
                        onSubmit={(event) => {
                            event.preventDefault();
                            apply({ q: query });
                        }}
                        className="flex w-full flex-wrap items-center gap-2 sm:w-auto"
                    >
                        <div className="relative w-full sm:w-60">
                            <Icon
                                name="search"
                                className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-slate-400"
                            />
                            <input
                                type="text"
                                value={query}
                                onChange={(event) => setQuery(event.target.value)}
                                placeholder="Cari nama, SKU, atau barcode..."
                                className="h-9 w-full rounded-lg border border-slate-200 bg-white pr-3 pl-8 text-xs text-slate-800 outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15"
                            />
                        </div>
                        {categories.length > 0 && (
                            <select
                                value={filters.category ?? ''}
                                onChange={(event) => apply({ category: event.target.value })}
                                aria-label="Filter kategori"
                                className="h-9 w-36 rounded-lg border border-slate-200 bg-white px-2 text-xs text-slate-700 outline-none focus:border-cyan-500"
                            >
                                <option value="">Semua kategori</option>
                                {categories.map((category) => (
                                    <option key={category} value={category}>
                                        {category}
                                    </option>
                                ))}
                            </select>
                        )}
                    </form>

                    <div className="flex items-center gap-1.5 text-[11px] font-medium text-slate-500">
                        <span className="inline-flex items-center gap-1.5 rounded-full border border-slate-200 bg-white px-2 py-1">
                            <span className="h-1.5 w-1.5 rounded-full bg-cyan-500" />
                            {summary.total} produk
                        </span>
                        <span
                            className={`inline-flex items-center gap-1.5 rounded-full border px-2 py-1 ${
                                summary.low > 0
                                    ? 'border-amber-200 bg-amber-50 text-amber-700'
                                    : 'border-slate-200 bg-white text-slate-500'
                            }`}
                        >
                            <span
                                className={`h-1.5 w-1.5 rounded-full ${summary.low > 0 ? 'bg-amber-500' : 'bg-emerald-500'}`}
                            />
                            {summary.low} stok menipis
                        </span>
                        <span className="hidden items-center gap-1.5 rounded-full border border-slate-200 bg-white px-2 py-1 text-slate-500 sm:inline-flex">
                            <span className="h-1.5 w-1.5 rounded-full bg-slate-300" />
                            {summary.inactive} nonaktif
                        </span>
                    </div>
                </div>

                {user?.is_admin && (
                    <div className="flex flex-wrap gap-2">
                        <Link
                            href="/products/import"
                            className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 text-xs font-semibold text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                        >
                            <Icon name="document-text" className="h-3.5 w-3.5" />
                            Impor / Ekspor
                        </Link>
                        <Link
                            href="/products/labels"
                            className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 text-xs font-semibold text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                        >
                            <Icon name="printer" className="h-3.5 w-3.5" />
                            Label Barcode
                        </Link>
                        <Link
                            href="/products/create"
                            className="inline-flex h-9 items-center gap-1.5 rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700"
                        >
                            <Icon name="plus" className="h-3.5 w-3.5" />
                            Tambah Produk
                        </Link>
                    </div>
                )}
            </div>

            <div className="mt-3 overflow-hidden rounded-xl border border-slate-200 bg-white">
                <div className="overflow-x-auto">
                    <table className="w-full text-left text-xs">
                        <thead className="border-b border-slate-100 bg-slate-50/50">
                            <tr>
                                <th className="px-3 py-2 text-[11px] font-semibold text-slate-500">SKU</th>
                                <th className="px-3 py-2 text-[11px] font-semibold text-slate-500">Nama</th>
                                <th className="px-3 py-2 text-[11px] font-semibold text-slate-500">Kategori</th>
                                <th className="px-3 py-2 text-right text-[11px] font-semibold text-slate-500">Harga</th>
                                <th className="px-3 py-2 text-center text-[11px] font-semibold text-slate-500">Stok</th>
                                <th className="px-3 py-2 text-center text-[11px] font-semibold text-slate-500">
                                    Status
                                </th>
                                <th className="px-3 py-2 text-right text-[11px] font-semibold text-slate-500">Aksi</th>
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100 text-slate-600">
                            {products.data.map((product) => (
                                <tr key={product.id} className="transition hover:bg-slate-50/70">
                                    <td className="px-3 py-2 font-mono text-[11px] text-slate-500">{product.sku}</td>
                                    <td className="px-3 py-2">
                                        <div className="flex items-center gap-2.5">
                                            <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-cyan-50 text-[11px] font-semibold text-cyan-700">
                                                {product.name.slice(0, 1).toUpperCase()}
                                            </span>
                                            <span className="font-medium text-slate-800">{product.name}</span>
                                        </div>
                                    </td>
                                    <td className="px-3 py-2 text-slate-500">{product.category ?? '—'}</td>
                                    <td className="px-3 py-2 text-right font-semibold whitespace-nowrap text-slate-800 tabular-nums">
                                        {rupiah(product.price)}
                                        {product.wholesale_min_qty !== null && product.wholesale_price !== null && (
                                            <span className="block text-[10px] font-medium text-emerald-700">
                                                Grosir {product.wholesale_min_qty}+: {rupiah(product.wholesale_price)}
                                            </span>
                                        )}
                                    </td>
                                    <td className="px-3 py-2 text-center tabular-nums">
                                        {product.is_active && product.stock <= 0 ? (
                                            <span className="rounded-full bg-rose-50 px-2 py-0.5 text-[10px] font-semibold text-rose-700">
                                                Habis
                                            </span>
                                        ) : product.is_low_stock ? (
                                            <span className="rounded-full bg-amber-50 px-2 py-0.5 text-[10px] font-semibold text-amber-700">
                                                {product.stock}
                                            </span>
                                        ) : (
                                            <span className={product.is_active ? 'text-slate-700' : 'text-slate-400'}>
                                                {product.stock}
                                            </span>
                                        )}
                                        {product.stock_total !== product.stock && (
                                            <span className="block text-[10px] text-slate-500">
                                                Semua cabang {product.stock_total}
                                            </span>
                                        )}
                                    </td>
                                    <td className="px-3 py-2 text-center">
                                        {product.is_active ? (
                                            <span className="rounded-full bg-emerald-50 px-2 py-0.5 text-[10px] font-semibold text-emerald-700">
                                                Aktif
                                            </span>
                                        ) : (
                                            <span className="rounded-full bg-slate-100 px-2 py-0.5 text-[10px] font-semibold text-slate-500">
                                                Nonaktif
                                            </span>
                                        )}
                                    </td>
                                    <td className="px-3 py-2 text-right whitespace-nowrap">
                                        {user?.is_admin ? (
                                            <>
                                                <Link
                                                    href={`/products/${product.id}/edit`}
                                                    className="inline-flex items-center gap-1 text-xs font-medium text-cyan-600 hover:text-cyan-700"
                                                >
                                                    <Icon name="pencil" className="h-3.5 w-3.5" /> Edit
                                                </Link>
                                                {product.has_transactions ? (
                                                    <span
                                                        className="ml-3 inline-flex cursor-not-allowed items-center gap-1 text-xs font-medium text-slate-300"
                                                        title="Sudah ada transaksi — nonaktifkan produk sebagai gantinya"
                                                    >
                                                        <Icon name="trash" className="h-3.5 w-3.5" /> Hapus
                                                    </span>
                                                ) : (
                                                    <button
                                                        type="button"
                                                        onClick={() => remove(product)}
                                                        className="ml-3 inline-flex items-center gap-1 text-xs font-medium text-rose-600 hover:text-rose-700"
                                                    >
                                                        <Icon name="trash" className="h-3.5 w-3.5" /> Hapus
                                                    </button>
                                                )}
                                            </>
                                        ) : (
                                            <span className="text-xs text-slate-300">—</span>
                                        )}
                                    </td>
                                </tr>
                            ))}
                            {products.data.length === 0 && (
                                <tr>
                                    <td colSpan={7} className="px-4 py-10 text-center text-xs text-slate-400">
                                        {filters.q
                                            ? `Tidak ada produk yang cocok dengan "${filters.q}".`
                                            : 'Belum ada produk. Klik "Tambah Produk" untuk menambah.'}
                                    </td>
                                </tr>
                            )}
                        </tbody>
                    </table>
                </div>
            </div>

            <Pagination links={products.links} />
        </AppLayout>
    );
}
