import { Head, Link, useForm } from '@inertiajs/react';

import Icon from '../../components/Icon';
import AppLayout from '../../layouts/AppLayout';
import { number } from '../../lib/format';

const columns = [
    ['sku', 'Wajib. Kode unik produk.', 'KP-001'],
    ['nama', 'Wajib untuk produk baru.', 'Kopi Susu'],
    ['kategori', 'Dibuat otomatis bila belum ada.', 'Minuman'],
    ['barcode', 'Atur kolomnya sebagai Teks di Excel.', '8991234567895'],
    ['harga_jual', 'Wajib untuk produk baru.', '18000'],
    ['harga_beli', 'Untuk menghitung laba.', '9000'],
    ['grosir_min', 'Jumlah beli mulai harga grosir.', '12'],
    ['harga_grosir', 'Harus lebih murah dari harga jual.', '16000'],
    ['stok', 'Stok awal, hanya untuk produk baru.', '25'],
    ['stok_minimum', 'Batas peringatan stok menipis.', '5'],
];

export default function Import({ count }: { count: number }) {
    const { setData, post, processing, errors, progress } = useForm<{ file: File | null }>({ file: null });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        post('/products/import', { forceFormData: true, preserveScroll: true });
    }

    return (
        <AppLayout title="Impor Produk">
            <Head title="Impor Produk" />

            <div className="flex items-center gap-2">
                <Link
                    href="/products"
                    aria-label="Kembali ke produk"
                    className="flex h-8 w-8 items-center justify-center rounded-lg border border-slate-200 bg-white text-slate-500 transition hover:text-cyan-600"
                >
                    <Icon name="arrow-left" className="h-4 w-4" />
                </Link>
                <h2 className="text-[15px] font-semibold tracking-tight text-slate-900">Impor Produk</h2>
            </div>

            <div className="mt-3 grid items-start gap-3 lg:grid-cols-[360px_minmax(0,1fr)]">
                <form onSubmit={submit} className="space-y-4 rounded-xl border border-slate-200 bg-white p-4 text-xs">
                    <div>
                        <p className="font-semibold text-slate-800">1. Unduh filenya</p>
                        <p className="mt-0.5 text-slate-500">
                            {count > 0
                                ? `Berisi ${number(count)} produk yang sudah ada. Ubah atau tambahkan barisnya di Excel.`
                                : 'Berisi nama kolomnya saja. Isi satu produk per baris di Excel.'}
                        </p>
                        <a
                            href="/products/export"
                            className="mt-2 inline-flex h-9 items-center gap-1.5 rounded-lg border border-slate-200 px-3 font-semibold text-slate-700 transition hover:bg-slate-50"
                        >
                            <Icon name="download" className="h-3.5 w-3.5" /> Unduh CSV
                        </a>
                    </div>

                    <div>
                        <label htmlFor="file" className="font-semibold text-slate-800">
                            2. Unggah hasilnya
                        </label>
                        <p className="mt-0.5 text-slate-500">Simpan dari Excel sebagai CSV, maksimal 2 MB.</p>
                        <input
                            id="file"
                            type="file"
                            accept=".csv,.txt,text/csv,text/plain"
                            required
                            onChange={(event) => setData('file', event.target.files?.[0] ?? null)}
                            className="mt-2 block w-full text-slate-600 file:mr-2 file:h-9 file:rounded-lg file:border-0 file:bg-slate-100 file:px-3 file:font-semibold file:text-slate-700 hover:file:bg-slate-200"
                        />
                        {errors.file && (
                            <div role="alert" className="mt-2 rounded-lg bg-rose-50 p-2.5 text-rose-700">
                                <p className="font-semibold">Belum ada yang disimpan. Perbaiki dulu:</p>
                                <p className="mt-1 whitespace-pre-line">{errors.file}</p>
                            </div>
                        )}
                    </div>

                    <button
                        type="submit"
                        disabled={processing}
                        className="h-9 rounded-lg bg-cyan-600 px-3 font-semibold text-white transition hover:bg-cyan-700 disabled:opacity-60"
                    >
                        {processing ? `Mengimpor${progress ? ` ${progress.percentage}%` : ''}...` : 'Impor produk'}
                    </button>
                </form>

                <div className="overflow-hidden rounded-xl border border-slate-200 bg-white">
                    <p className="border-b border-slate-100 px-4 py-3 text-xs text-slate-600">
                        SKU yang sudah ada akan diperbarui, yang belum ada ditambahkan. Sel kosong tidak mengubah apa
                        pun. Stok produk lama tidak ikut berubah; pakai{' '}
                        <Link href="/stock-adjustments/create" className="font-semibold text-cyan-700 hover:underline">
                            Penyesuaian Stok
                        </Link>
                        .
                    </p>
                    <div className="overflow-x-auto">
                        <table className="w-full text-left text-xs">
                            <thead className="border-b border-slate-100 bg-slate-50/50 text-[11px] text-slate-500">
                                <tr>
                                    <th className="px-4 py-2 font-semibold">Kolom</th>
                                    <th className="px-4 py-2 font-semibold">Isi</th>
                                    <th className="px-4 py-2 font-semibold">Contoh</th>
                                </tr>
                            </thead>
                            <tbody className="divide-y divide-slate-100 text-slate-600">
                                {columns.map(([name, meaning, example]) => (
                                    <tr key={name}>
                                        <td className="px-4 py-2 font-mono text-[11px] text-slate-800">{name}</td>
                                        <td className="px-4 py-2">{meaning}</td>
                                        <td className="px-4 py-2 whitespace-nowrap tabular-nums">{example}</td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                </div>
            </div>
        </AppLayout>
    );
}
