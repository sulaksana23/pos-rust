import { Head, Link, router, useForm } from '@inertiajs/react';

import Icon from '../../components/Icon';
import Pagination from '../../components/Pagination';
import AppLayout from '../../layouts/AppLayout';
import { number, rupiah } from '../../lib/format';
import type { Paginator } from '../../types';

type CashSummary = {
    cash_sales: number;
    non_cash_sales: number;
    credit_sales: number;
    cash_debt_payments: number;
    cash_refunds: number;
    cash_expenses: number;
    transaction_count: number;
};

type ClosingRow = {
    id: number;
    date: string;
    cashier: string;
    opening_cash: number;
    cash_sales: number;
    cash_debt_payments: number;
    cash_refunds: number;
    cash_expenses: number;
    expected_cash: number;
    counted_cash: number;
    difference: number;
    difference_label: string;
    note: string | null;
};

type ClosingDetail = ClosingRow & { created_at: string };

function formatDate(value: string): string {
    return value.split('-').reverse().join('/');
}

function differenceTone(difference: number): string {
    if (difference === 0) {
        return 'bg-emerald-50 text-emerald-700';
    }

    return difference > 0 ? 'bg-amber-50 text-amber-700' : 'bg-rose-50 text-rose-700';
}

export default function Index({
    date,
    summary,
    closing,
    history,
}: {
    date: string;
    summary: CashSummary;
    closing: ClosingDetail | null;
    history: Paginator<ClosingRow>;
}) {
    const form = useForm({
        date,
        opening_cash: '',
        counted_cash: '',
        note: '',
    });

    const opening = Number(form.data.opening_cash || 0);
    const counted = Number(form.data.counted_cash || 0);
    const expected =
        opening + summary.cash_sales + summary.cash_debt_payments - summary.cash_refunds - summary.cash_expenses;
    const difference = counted - expected;

    function submit(event: React.FormEvent) {
        event.preventDefault();
        form.transform((values) => ({
            date: values.date,
            opening_cash: Number(values.opening_cash || 0),
            counted_cash: Number(values.counted_cash || 0),
            note: values.note.trim() === '' ? null : values.note,
        }));
        form.post('/cash-closings', { preserveScroll: true });
    }

    function changeDate(value: string) {
        router.get('/cash-closings', value ? { date: value } : {}, { preserveScroll: true });
    }

    const inputClass =
        'h-9 w-full rounded-lg border border-slate-200 bg-white px-2.5 text-xs text-slate-800 outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15';
    const labelClass = 'mb-1 block text-[11px] font-medium text-slate-600';

    return (
        <AppLayout title="Tutup Kasir">
            <Head title="Tutup Kasir" />

            <div className="flex flex-wrap items-end justify-between gap-2.5">
                <div>
                    <h2 className="flex items-center gap-2 text-[15px] font-semibold tracking-tight text-slate-900">
                        <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-cyan-50 text-cyan-600">
                            <Icon name="lock" className="h-4 w-4" />
                        </span>
                        Tutup Kasir
                    </h2>
                    <p className="mt-0.5 text-xs text-slate-500">
                        Cocokkan uang tunai di laci dengan penjualan tunai, retur, dan beban tunai pada tanggal
                        terpilih.
                    </p>
                </div>

                <div className="flex items-end gap-2">
                    <div>
                        <label htmlFor="closing-date" className={labelClass}>
                            Tanggal
                        </label>
                        <input
                            id="closing-date"
                            type="date"
                            value={date}
                            onChange={(event) => changeDate(event.target.value)}
                            className={`${inputClass} w-auto tabular-nums`}
                        />
                    </div>
                </div>
            </div>

            <div className="mt-3 grid grid-cols-2 gap-2.5 xl:grid-cols-5">
                <div className="rounded-xl border border-slate-200 bg-white p-3">
                    <p className="text-[11px] font-medium text-slate-500">Penjualan tunai</p>
                    <p className="mt-1 text-lg font-semibold tracking-tight text-slate-900 tabular-nums">
                        {rupiah(summary.cash_sales)}
                    </p>
                    <p className="mt-1 text-[11px] font-medium text-slate-400">
                        {summary.transaction_count} transaksi selesai
                    </p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white p-3">
                    <p className="text-[11px] font-medium text-slate-500">Beban &amp; bayar supplier tunai</p>
                    <p className="mt-1 text-lg font-semibold tracking-tight text-rose-600 tabular-nums">
                        - {rupiah(summary.cash_expenses)}
                    </p>
                    <p className="mt-1 text-[11px] font-medium text-slate-400">Beban operasional dibayar tunai</p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white p-3">
                    <p className="text-[11px] font-medium text-slate-500">Retur tunai</p>
                    <p className="mt-1 text-lg font-semibold tracking-tight text-amber-700 tabular-nums">
                        - {rupiah(summary.cash_refunds)}
                    </p>
                    <p className="mt-1 text-[11px] font-medium text-slate-400">Kas keluar untuk refund tunai</p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white p-3">
                    <p className="text-[11px] font-medium text-slate-500">Penjualan non-tunai</p>
                    <p className="mt-1 text-lg font-semibold tracking-tight text-slate-900 tabular-nums">
                        {rupiah(summary.non_cash_sales)}
                    </p>
                    <p className="mt-1 text-[11px] font-medium text-slate-400">
                        QRIS / transfer / kartu. Kasbon baru: {rupiah(summary.credit_sales)}
                    </p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white p-3">
                    <p className="text-[11px] font-medium text-slate-500">Status tanggal ini</p>
                    {closing ? (
                        <>
                            <p className="mt-1 text-lg font-semibold tracking-tight text-emerald-700">Sudah ditutup</p>
                            <p className="mt-1 text-[11px] font-medium text-slate-400">
                                oleh {closing.cashier || '—'} · {closing.created_at}
                            </p>
                        </>
                    ) : (
                        <>
                            <p className="mt-1 text-lg font-semibold tracking-tight text-amber-600">Belum ditutup</p>
                            <p className="mt-1 text-[11px] font-medium text-slate-400">{formatDate(date)}</p>
                        </>
                    )}
                </div>
            </div>

            {closing ? (
                <div className="mt-2.5 overflow-hidden rounded-xl border border-slate-200 bg-white">
                    <div className="flex items-center justify-between gap-2 border-b border-slate-100 px-4 py-3">
                        <h2 className="flex items-center gap-1.5 text-[13px] font-semibold text-slate-800">
                            <Icon name="check" className="h-4 w-4 shrink-0 text-slate-400" /> Hasil Tutup Kasir ·{' '}
                            {formatDate(closing.date)}
                        </h2>
                        <span
                            className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${differenceTone(closing.difference)}`}
                        >
                            {closing.difference === 0
                                ? 'Sesuai'
                                : closing.difference > 0
                                  ? `Lebih ${rupiah(closing.difference)}`
                                  : `Kurang ${rupiah(Math.abs(closing.difference))}`}
                        </span>
                    </div>
                    <div className="grid gap-3 p-3.5 text-xs sm:grid-cols-2 lg:grid-cols-3">
                        <dl className="space-y-1.5">
                            <div className="flex justify-between">
                                <dt className="text-slate-500">Kas awal</dt>
                                <dd className="font-medium text-slate-800 tabular-nums">
                                    {rupiah(closing.opening_cash)}
                                </dd>
                            </div>
                            <div className="flex justify-between">
                                <dt className="text-slate-500">Penjualan tunai</dt>
                                <dd className="font-medium text-slate-800 tabular-nums">
                                    {rupiah(closing.cash_sales)}
                                </dd>
                            </div>
                            <div className="flex justify-between">
                                <dt className="text-slate-500">Kasbon dibayar tunai</dt>
                                <dd className="font-medium text-slate-800 tabular-nums">
                                    {rupiah(closing.cash_debt_payments)}
                                </dd>
                            </div>
                            <div className="flex justify-between">
                                <dt className="text-slate-500">Retur tunai</dt>
                                <dd className="font-medium text-amber-700 tabular-nums">
                                    - {rupiah(closing.cash_refunds)}
                                </dd>
                            </div>
                            <div className="flex justify-between">
                                <dt className="text-slate-500">Beban tunai</dt>
                                <dd className="font-medium text-rose-600 tabular-nums">
                                    - {rupiah(closing.cash_expenses)}
                                </dd>
                            </div>
                        </dl>
                        <dl className="space-y-1.5">
                            <div className="flex justify-between">
                                <dt className="text-slate-500">Kas seharusnya</dt>
                                <dd className="font-semibold text-slate-900 tabular-nums">
                                    {rupiah(closing.expected_cash)}
                                </dd>
                            </div>
                            <div className="flex justify-between">
                                <dt className="text-slate-500">Kas dihitung</dt>
                                <dd className="font-semibold text-slate-900 tabular-nums">
                                    {rupiah(closing.counted_cash)}
                                </dd>
                            </div>
                            <div className="flex justify-between">
                                <dt className="text-slate-500">Selisih</dt>
                                <dd
                                    className={`font-semibold tabular-nums ${
                                        closing.difference === 0
                                            ? 'text-emerald-700'
                                            : closing.difference > 0
                                              ? 'text-amber-700'
                                              : 'text-rose-700'
                                    }`}
                                >
                                    {closing.difference > 0 ? '+' : ''}
                                    {rupiah(closing.difference)}
                                </dd>
                            </div>
                        </dl>
                        <div>
                            <p className="text-slate-500">Catatan</p>
                            <p className="mt-1 font-medium text-slate-800">{closing.note || '—'}</p>
                        </div>
                    </div>
                </div>
            ) : (
                <div className="mt-2.5 grid items-start gap-2.5 lg:grid-cols-[minmax(0,1fr)_380px]">
                    <div className="rounded-xl border border-slate-200 bg-white p-3.5">
                        <h2 className="flex items-center gap-1.5 text-[13px] font-semibold text-slate-800">
                            <Icon name="calendar-days" className="h-4 w-4 shrink-0 text-slate-400" /> Ringkasan Tanggal{' '}
                            {formatDate(date)}
                        </h2>
                        <p className="mt-1 text-xs text-slate-500">
                            Kas seharusnya = kas awal + penjualan tunai + kasbon dibayar tunai - retur tunai - beban
                            tunai - pembayaran supplier tunai. Transaksi dan beban non-tunai tidak dihitung karena
                            uangnya tidak masuk/keluar dari laci kas.
                        </p>
                        <div className="mt-3 rounded-lg border border-slate-200 bg-slate-50/70 p-3 text-xs">
                            <div className="flex justify-between py-0.5">
                                <span className="text-slate-500">Penjualan tunai</span>
                                <span className="font-medium text-slate-800 tabular-nums">
                                    {rupiah(summary.cash_sales)}
                                </span>
                            </div>
                            <div className="flex justify-between py-0.5">
                                <span className="text-slate-500">Kasbon dibayar tunai</span>
                                <span className="font-medium text-slate-800 tabular-nums">
                                    {rupiah(summary.cash_debt_payments)}
                                </span>
                            </div>
                            <div className="flex justify-between py-0.5">
                                <span className="text-slate-500">Retur tunai</span>
                                <span className="font-medium text-amber-700 tabular-nums">
                                    - {rupiah(summary.cash_refunds)}
                                </span>
                            </div>
                            <div className="flex justify-between py-0.5">
                                <span className="text-slate-500">Beban tunai</span>
                                <span className="font-medium text-rose-600 tabular-nums">
                                    - {rupiah(summary.cash_expenses)}
                                </span>
                            </div>
                            <div className="mt-1 flex justify-between border-t border-dashed border-slate-200 pt-1.5">
                                <span className="font-semibold text-slate-700">Bersih tunai</span>
                                <span className="font-semibold text-slate-900 tabular-nums">
                                    {rupiah(expected - opening)}
                                </span>
                            </div>
                        </div>
                    </div>

                    <div className="rounded-xl border border-slate-200 bg-white p-3.5">
                        <h2 className="flex items-center gap-1.5 text-[13px] font-semibold text-slate-800">
                            <Icon name="lock" className="h-4 w-4 shrink-0 text-slate-400" /> Tutup Kasir
                        </h2>
                        <form onSubmit={submit} className="mt-3 space-y-3">
                            <div>
                                <label htmlFor="opening_cash" className={labelClass}>
                                    Kas awal di laci (Rp) <span className="text-rose-500">*</span>
                                </label>
                                <input
                                    id="opening_cash"
                                    type="number"
                                    min={0}
                                    step={1}
                                    required
                                    value={form.data.opening_cash}
                                    onChange={(event) => form.setData('opening_cash', event.target.value)}
                                    className={`${inputClass} tabular-nums`}
                                />
                                {form.errors.opening_cash && (
                                    <p className="mt-1 text-[11px] text-rose-600">{form.errors.opening_cash}</p>
                                )}
                            </div>

                            <div>
                                <label htmlFor="counted_cash" className={labelClass}>
                                    Kas dihitung fisik (Rp) <span className="text-rose-500">*</span>
                                </label>
                                <input
                                    id="counted_cash"
                                    type="number"
                                    min={0}
                                    step={1}
                                    required
                                    value={form.data.counted_cash}
                                    onChange={(event) => form.setData('counted_cash', event.target.value)}
                                    className={`${inputClass} tabular-nums`}
                                />
                                {form.errors.counted_cash && (
                                    <p className="mt-1 text-[11px] text-rose-600">{form.errors.counted_cash}</p>
                                )}
                            </div>

                            <div className="rounded-lg border border-slate-200 bg-slate-50/70 p-2.5 text-xs">
                                <div className="flex justify-between py-0.5">
                                    <span className="text-slate-500">Kas seharusnya</span>
                                    <span className="font-semibold text-slate-900 tabular-nums">
                                        {rupiah(expected)}
                                    </span>
                                </div>
                                <div className="flex justify-between py-0.5">
                                    <span className="text-slate-500">Selisih</span>
                                    <span
                                        className={`font-semibold tabular-nums ${
                                            difference === 0
                                                ? 'text-emerald-700'
                                                : difference > 0
                                                  ? 'text-amber-700'
                                                  : 'text-rose-700'
                                        }`}
                                    >
                                        {difference > 0 ? '+' : ''}
                                        {rupiah(difference)}
                                    </span>
                                </div>
                            </div>

                            <div>
                                <label htmlFor="note" className={labelClass}>
                                    Catatan
                                </label>
                                <input
                                    id="note"
                                    type="text"
                                    maxLength={255}
                                    value={form.data.note}
                                    onChange={(event) => form.setData('note', event.target.value)}
                                    placeholder="mis. selisih karena kembalian"
                                    className={inputClass}
                                />
                                {form.errors.note && (
                                    <p className="mt-1 text-[11px] text-rose-600">{form.errors.note}</p>
                                )}
                            </div>

                            {form.errors.date && (
                                <p className="text-[11px] font-medium text-rose-600">{form.errors.date}</p>
                            )}

                            <button
                                type="submit"
                                disabled={form.processing}
                                className="inline-flex h-9 w-full items-center justify-center gap-1.5 rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700 disabled:opacity-50"
                            >
                                <Icon name="check" className="h-3.5 w-3.5" /> Simpan Tutup Kasir
                            </button>
                        </form>
                    </div>
                </div>
            )}

            <div className="mt-2.5 overflow-hidden rounded-xl border border-slate-200 bg-white">
                <div className="flex items-center justify-between gap-2 border-b border-slate-100 px-4 py-3">
                    <h2 className="flex items-center gap-1.5 text-[13px] font-semibold text-slate-800">
                        <Icon name="clock" className="h-4 w-4 shrink-0 text-slate-400" /> Riwayat Tutup Kasir
                    </h2>
                    <span className="rounded-full bg-slate-100 px-2 py-0.5 text-[10px] font-semibold text-slate-500">
                        {number(history.total)} hari
                    </span>
                </div>
                <div className="overflow-x-auto">
                    <table className="w-full text-left text-xs">
                        <thead className="border-b border-slate-100 bg-slate-50/50">
                            <tr>
                                <th className="px-3 py-2 text-[11px] font-semibold text-slate-500">Tanggal</th>
                                <th className="px-3 py-2 text-[11px] font-semibold text-slate-500">Petugas</th>
                                <th className="px-3 py-2 text-right text-[11px] font-semibold text-slate-500">
                                    Kas awal
                                </th>
                                <th className="px-3 py-2 text-right text-[11px] font-semibold text-slate-500">Tunai</th>
                                <th className="px-3 py-2 text-right text-[11px] font-semibold text-slate-500">Retur</th>
                                <th className="px-3 py-2 text-right text-[11px] font-semibold text-slate-500">Beban</th>
                                <th className="px-3 py-2 text-right text-[11px] font-semibold text-slate-500">
                                    Seharusnya
                                </th>
                                <th className="px-3 py-2 text-right text-[11px] font-semibold text-slate-500">
                                    Dihitung
                                </th>
                                <th className="px-3 py-2 text-right text-[11px] font-semibold text-slate-500">
                                    Selisih
                                </th>
                                <th className="px-3 py-2 text-[11px] font-semibold text-slate-500">Catatan</th>
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100 text-slate-600">
                            {history.data.map((item) => (
                                <tr key={item.id} className="transition hover:bg-slate-50/70">
                                    <td className="px-3 py-2 font-medium whitespace-nowrap text-slate-800 tabular-nums">
                                        <Link href={`/cash-closings?date=${item.date}`} className="hover:text-cyan-700">
                                            {formatDate(item.date)}
                                        </Link>
                                    </td>
                                    <td className="px-3 py-2">{item.cashier || '—'}</td>
                                    <td className="px-3 py-2 text-right tabular-nums">{rupiah(item.opening_cash)}</td>
                                    <td className="px-3 py-2 text-right tabular-nums">{rupiah(item.cash_sales)}</td>
                                    <td className="px-3 py-2 text-right text-amber-700 tabular-nums">
                                        - {rupiah(item.cash_refunds)}
                                    </td>
                                    <td className="px-3 py-2 text-right text-rose-600 tabular-nums">
                                        - {rupiah(item.cash_expenses)}
                                    </td>
                                    <td className="px-3 py-2 text-right font-medium text-slate-800 tabular-nums">
                                        {rupiah(item.expected_cash)}
                                    </td>
                                    <td className="px-3 py-2 text-right font-medium text-slate-800 tabular-nums">
                                        {rupiah(item.counted_cash)}
                                    </td>
                                    <td className="px-3 py-2 text-right">
                                        <span
                                            className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${differenceTone(item.difference)}`}
                                        >
                                            {item.difference === 0
                                                ? 'Sesuai'
                                                : item.difference > 0
                                                  ? `+${rupiah(item.difference)}`
                                                  : `-${rupiah(Math.abs(item.difference))}`}
                                        </span>
                                    </td>
                                    <td
                                        className="max-w-[200px] truncate px-3 py-2 text-slate-500"
                                        title={item.note ?? undefined}
                                    >
                                        {item.note || '—'}
                                    </td>
                                </tr>
                            ))}
                            {history.data.length === 0 && (
                                <tr>
                                    <td colSpan={10} className="px-4 py-10 text-center text-xs text-slate-400">
                                        <Icon name="lock" className="mx-auto mb-2 block h-6 w-6 text-slate-300" />
                                        Belum ada riwayat tutup kasir.
                                    </td>
                                </tr>
                            )}
                        </tbody>
                    </table>
                </div>
            </div>

            <Pagination links={history.links} />
        </AppLayout>
    );
}
