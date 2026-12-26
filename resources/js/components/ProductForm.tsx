import { Link, useForm } from '@inertiajs/react';

import Icon from './Icon';

export type ProductValues = {
    id: number;
    sku: string;
    name: string;
    category: string | null;
    image: string | null;
    barcode: string | null;
    price: number;
    wholesale_min_qty: number | null;
    wholesale_price: number | null;
    cost: number;
    stock: number;
    stock_alert: number;
    is_active: boolean;
};

export type BranchPrice = { id: number; name: string; price: number | null };

type Props = {
    branchPrices?: BranchPrice[];
    product?: ProductValues;
    categoryOptions: string[];
    action: string;
    method: 'post' | 'put';
};

export default function ProductForm({ product, categoryOptions, branchPrices = [], action, method }: Props) {
    const { data, setData, post, put, processing, errors, transform } = useForm({
        sku: product?.sku ?? '',
        name: product?.name ?? '',
        category: product?.category ?? '',
        image: product?.image ?? '',
        barcode: product?.barcode ?? '',
        price: product?.price ?? 0,
        wholesale_min_qty: product?.wholesale_min_qty?.toString() ?? '',
        wholesale_price: product?.wholesale_price?.toString() ?? '',
        cost: product?.cost ?? 0,
        stock: product?.stock ?? 0,
        stock_alert: product?.stock_alert ?? 5,
        is_active: product?.is_active ?? true,
        branch_prices: Object.fromEntries(
            branchPrices.map((branch) => [branch.id, branch.price?.toString() ?? '']),
        ) as Record<string, string>,
    });

    transform((values) => ({
        ...values,
        category: values.category === '' ? null : values.category,
        barcode: values.barcode.trim() === '' ? null : values.barcode.trim(),
        wholesale_min_qty: values.wholesale_min_qty === '' ? null : Number(values.wholesale_min_qty),
        wholesale_price: values.wholesale_price === '' ? null : Number(values.wholesale_price),
        image: values.image.trim() === '' ? null : values.image.trim(),
        branch_prices: Object.fromEntries(
            Object.entries(values.branch_prices).map(([id, price]) => [id, price === '' ? null : Number(price)]),
        ),
    }));

    function submit(event: React.FormEvent) {
        event.preventDefault();

        if (method === 'put') {
            put(action, { preserveScroll: true });
        } else {
            post(action);
        }
    }

    const inputClass =
        'h-9 w-full rounded-lg border border-slate-200 bg-white px-2.5 text-xs text-slate-800 outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15';

    return (
        <form onSubmit={submit} className="max-w-2xl overflow-hidden rounded-xl border border-slate-200 bg-white">
            <div className="grid gap-3 p-4 sm:grid-cols-2">
                <div>
                    <label htmlFor="sku" className="mb-1 block text-[11px] font-medium text-slate-600">
                        SKU <span className="text-rose-500">*</span>
                    </label>
                    <input
                        id="sku"
                        type="text"
                        required
                        maxLength={32}
                        value={data.sku}
                        onChange={(event) => setData('sku', event.target.value)}
                        className={inputClass}
                    />
                    {errors.sku && <p className="mt-1 text-[11px] text-rose-600">{errors.sku}</p>}
                </div>

                <div>
                    <label htmlFor="name" className="mb-1 block text-[11px] font-medium text-slate-600">
                        Nama produk <span className="text-rose-500">*</span>
                    </label>
                    <input
                        id="name"
                        type="text"
                        required
                        maxLength={255}
                        value={data.name}
                        onChange={(event) => setData('name', event.target.value)}
                        className={inputClass}
                    />
                    {errors.name && <p className="mt-1 text-[11px] text-rose-600">{errors.name}</p>}
                </div>

                <div className="sm:col-span-2">
                    <label htmlFor="barcode" className="mb-1 block text-[11px] font-medium text-slate-600">
                        Barcode
                    </label>
                    <input
                        id="barcode"
                        type="text"
                        maxLength={64}
                        value={data.barcode}
                        placeholder="Klik di sini lalu pindai kemasannya"
                        onChange={(event) => setData('barcode', event.target.value)}
                        onKeyDown={(event) => {
                            // A scanner ends with Enter, which would submit the form half filled in.
                            if (event.key === 'Enter') event.preventDefault();
                        }}
                        className={inputClass}
                    />
                    {errors.barcode && <p className="mt-1 text-[11px] text-rose-600">{errors.barcode}</p>}
                </div>

                <div className="sm:col-span-2">
                    <label htmlFor="category" className="mb-1 block text-[11px] font-medium text-slate-600">
                        Kategori
                    </label>
                    <select
                        id="category"
                        value={data.category}
                        onChange={(event) => setData('category', event.target.value)}
                        className={inputClass}
                    >
                        <option value="">— Tanpa kategori —</option>
                        {categoryOptions.map((category) => (
                            <option key={category} value={category}>
                                {category}
                            </option>
                        ))}
                    </select>
                    {errors.category && <p className="mt-1 text-[11px] text-rose-600">{errors.category}</p>}
                </div>

                <div className="sm:col-span-2">
                    <label htmlFor="image" className="mb-1 block text-[11px] font-medium text-slate-600">
                        Gambar produk (URL atau path, opsional)
                    </label>
                    <div className="flex items-center gap-2">
                        <span className="flex h-9 w-9 shrink-0 items-center justify-center overflow-hidden rounded-lg border border-slate-200 bg-slate-50 text-[10px] text-slate-400">
                            {data.image.trim() !== '' ? (
                                <img src={data.image.trim()} alt="" className="h-full w-full object-cover" />
                            ) : (
                                <Icon name="box" className="h-4 w-4" />
                            )}
                        </span>
                        <input
                            id="image"
                            type="text"
                            maxLength={255}
                            value={data.image}
                            placeholder="/images/products/kopi-susu.svg atau https://..."
                            onChange={(event) => setData('image', event.target.value)}
                            className={inputClass}
                        />
                    </div>
                    {errors.image && <p className="mt-1 text-[11px] text-rose-600">{errors.image}</p>}
                </div>

                <div>
                    <label htmlFor="price" className="mb-1 block text-[11px] font-medium text-slate-600">
                        Harga jual (Rp) <span className="text-rose-500">*</span>
                    </label>
                    <input
                        id="price"
                        type="number"
                        min={0}
                        required
                        value={data.price}
                        onChange={(event) => setData('price', Number(event.target.value || 0))}
                        className={inputClass}
                    />
                    {errors.price && <p className="mt-1 text-[11px] text-rose-600">{errors.price}</p>}
                </div>

                <div>
                    <label htmlFor="cost" className="mb-1 block text-[11px] font-medium text-slate-600">
                        Harga modal (Rp)
                    </label>
                    <input
                        id="cost"
                        type="number"
                        min={0}
                        value={data.cost}
                        onChange={(event) => setData('cost', Number(event.target.value || 0))}
                        className={inputClass}
                    />
                    {errors.cost && <p className="mt-1 text-[11px] text-rose-600">{errors.cost}</p>}
                </div>

                <div>
                    <label htmlFor="wholesale_min_qty" className="mb-1 block text-[11px] font-medium text-slate-600">
                        Grosir mulai beli (jumlah)
                    </label>
                    <input
                        id="wholesale_min_qty"
                        type="number"
                        min={2}
                        max={999}
                        value={data.wholesale_min_qty}
                        placeholder="mis. 12"
                        onChange={(event) => setData('wholesale_min_qty', event.target.value)}
                        className={inputClass}
                    />
                    {errors.wholesale_min_qty && (
                        <p className="mt-1 text-[11px] text-rose-600">{errors.wholesale_min_qty}</p>
                    )}
                </div>

                <div>
                    <label htmlFor="wholesale_price" className="mb-1 block text-[11px] font-medium text-slate-600">
                        Harga grosir per barang (Rp)
                    </label>
                    <input
                        id="wholesale_price"
                        type="number"
                        min={0}
                        value={data.wholesale_price}
                        placeholder="Kosongkan bila tidak ada"
                        onChange={(event) => setData('wholesale_price', event.target.value)}
                        className={inputClass}
                    />
                    {errors.wholesale_price && (
                        <p className="mt-1 text-[11px] text-rose-600">{errors.wholesale_price}</p>
                    )}
                </div>

                {branchPrices.length > 1 && (
                    <fieldset className="rounded-lg border border-slate-200 p-3 sm:col-span-2">
                        <legend className="px-1 text-[11px] font-medium text-slate-600">Harga per cabang</legend>
                        <p className="mb-2 text-[11px] text-slate-500">
                            Kosongkan bila sama dengan harga jual di atas. Harga grosir berlaku selama lebih murah dari
                            harga cabangnya.
                        </p>
                        <div className="grid gap-2 sm:grid-cols-2">
                            {branchPrices.map((branch) => (
                                <div key={branch.id}>
                                    <label
                                        htmlFor={`branch_price_${branch.id}`}
                                        className="mb-1 block text-[11px] font-medium text-slate-600"
                                    >
                                        {branch.name} (Rp)
                                    </label>
                                    <input
                                        id={`branch_price_${branch.id}`}
                                        type="number"
                                        min={0}
                                        value={data.branch_prices[branch.id]}
                                        placeholder={data.price.toString()}
                                        onChange={(event) =>
                                            setData('branch_prices', {
                                                ...data.branch_prices,
                                                [branch.id]: event.target.value,
                                            })
                                        }
                                        className={inputClass}
                                    />
                                </div>
                            ))}
                        </div>
                        {errors.branch_prices && (
                            <p className="mt-1 text-[11px] text-rose-600">{errors.branch_prices}</p>
                        )}
                    </fieldset>
                )}

                <div>
                    <label htmlFor="stock" className="mb-1 block text-[11px] font-medium text-slate-600">
                        Stok <span className="text-rose-500">*</span>
                    </label>
                    <input
                        id="stock"
                        type="number"
                        min={0}
                        required
                        value={data.stock}
                        onChange={(event) => setData('stock', Number(event.target.value || 0))}
                        className={inputClass}
                    />
                    {errors.stock && <p className="mt-1 text-[11px] text-rose-600">{errors.stock}</p>}
                </div>

                <div>
                    <label htmlFor="stock_alert" className="mb-1 block text-[11px] font-medium text-slate-600">
                        Batas stok menipis
                    </label>
                    <input
                        id="stock_alert"
                        type="number"
                        min={0}
                        value={data.stock_alert}
                        onChange={(event) => setData('stock_alert', Number(event.target.value || 0))}
                        className={inputClass}
                    />
                    {errors.stock_alert && <p className="mt-1 text-[11px] text-rose-600">{errors.stock_alert}</p>}
                </div>

                <label className="flex items-center gap-2 text-xs text-slate-600 sm:col-span-2">
                    <input
                        type="checkbox"
                        checked={data.is_active}
                        onChange={(event) => setData('is_active', event.target.checked)}
                        className="h-3.5 w-3.5 rounded border-slate-300 accent-cyan-600"
                    />
                    Aktif (tampil di layar kasir)
                </label>
            </div>

            <div className="flex items-center gap-2 border-t border-slate-100 px-4 py-3">
                <button
                    type="submit"
                    disabled={processing}
                    className="inline-flex h-9 items-center gap-1.5 rounded-lg bg-cyan-600 px-4 text-xs font-semibold text-white transition hover:bg-cyan-700 disabled:opacity-50"
                >
                    <Icon name="check" className="h-3.5 w-3.5" />
                    {processing ? 'Menyimpan...' : 'Simpan Produk'}
                </button>
                <Link
                    href="/products"
                    className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-4 text-xs font-semibold text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                >
                    Batal
                </Link>
            </div>
        </form>
    );
}
