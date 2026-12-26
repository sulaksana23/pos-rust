import { Head, Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import Icon from '../../components/Icon';
import AppLayout from '../../layouts/AppLayout';
import { datePresets } from '../../lib/dates';
import { number, rupiah } from '../../lib/format';
import type { SharedProps } from '../../types';

type Summary = {
    cash_in: number;
    non_cash_in: number;
    credit_sales: number;
    debt_paid: number;
    cash_refund: number;
    non_cash_refund: number;
    expenses: number;
    cash_expenses: number;
    non_cash_expenses: number;
    net: number;
    net_after_expenses: number;
    sales_count: number;
};

type DailyRow = {
    date: string;
    label: string;
    cash_in: number;
    non_cash_in: number;
    cash_refund: number;
    non_cash_refund: number;
    expenses: number;
    cash_expenses: number;
    non_cash_expenses: number;
    net: number;
    net_after_expenses: number;
};

type MethodRow = { method: string; total: number };
type CategoryRow = { category: string; total: number };

function longDate(value: string): string {
    return value.split('-').reverse().join('/');
}

export default function CashFlow({
    summary,
    daily,
    byMethod,
    byCategory,
    from,
    to,
}: {
    summary: Summary;
    daily: DailyRow[];
    byMethod: MethodRow[];
    byCategory: CategoryRow[];
    from: string;
    to: string;
}) {
    const [fromDate, setFromDate] = useState(from);
    const [toDate, setToDate] = useState(to);

    const presets = datePresets(usePage<SharedProps>().props.today);

    const totalRefund = summary.cash_refund + summary.non_cash_refund;
    const maxMethod = Math.max(1, ...byMethod.map((row) => row.total));
    const maxCategory = Math.max(1, ...byCategory.map((row) => row.total));
    const dailyRows = daily.length > 31 ? daily.slice(-31) : daily;

    function apply(event: React.FormEvent) {
        event.preventDefault();
        router.get('/reports/cash-flow', { from: fromDate, to: toDate }, { preserveState: true, preserveScroll: true });
    }

    function go(params: { from: string; to: string }) {
        router.get('/reports/cash-flow', params, { preserveState: true, preserveScroll: true });
    }

    const inputClass =
        'h-9 rounded-lg border border-slate-200 bg-white px-2 text-xs text-slate-700 tabular-nums outline-none focus:border-cyan-500';
    const th = 'px-3 py-2 text-[11px] font-semibold text-slate-500';
    const td = 'px-3 py-2';

    return (
        <AppLayout title="Arus Kas">
            <Head title="Arus Kas" />

            <div className="flex flex-wrap items-center justify-between gap-2.5">
                <div>
                    <p className="text-[10px] font-semibold tracking-[0.16em] text-cyan-600 uppercase">Laporan</p>
                    <h2 className="mt-0.5 text-[17px] font-semibold tracking-tight text-slate-900">Arus Kas</h2>
                    <p className="mt-0.5 text-xs text-slate-500">
                        Periode {longDate(from)} – {longDate(to)} · {number(summary.sales_count)} transaksi selesai.
                    </p>
                </div>

                <Link
                    href={`/reports?from=${from}&to=${to}`}
                    className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 text-xs font-semibold text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                >
                    <Icon name="chart-bar" className="h-3.5 w-3.5" /> Laporan Penjualan
                </Link>
            </div>

            <form onSubmit={apply} className="mt-3 rounded-xl border border-slate-200 bg-white p-3">
                <div className="flex flex-wrap items-end gap-2">
                    <div>
                        <label htmlFor="from" className="mb-1 block text-[11px] font-medium text-slate-600">
                            Dari tanggal
                        </label>
                        <input
                            id="from"
                            type="date"
                            value={fromDate}
                            onChange={(event) => setFromDate(event.target.value)}
                            className={inputClass}
                        />
                    </div>
                    <div>
                        <label htmlFor="to" className="mb-1 block text-[11px] font-medium text-slate-600">
                            Sampai tanggal
                        </label>
                        <input
                            id="to"
                            type="date"
                            value={toDate}
                            onChange={(event) => setToDate(event.target.value)}
                            className={inputClass}
                        />
                    </div>
                    <button
                        type="submit"
                        className="inline-flex h-9 items-center gap-1.5 rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700"
                    >
                        <Icon name="filter" className="h-3.5 w-3.5" /> Terapkan
                    </button>

                    <div className="ml-auto flex flex-wrap items-center gap-1.5">
                        {presets.map((preset) => {
                            const active = from === preset.from && to === preset.to;

                            return (
                                <button
                                    key={preset.label}
                                    type="button"
                                    onClick={() => go({ from: preset.from, to: preset.to })}
                                    className={`rounded-full border px-2.5 py-1 text-[11px] font-medium transition ${
                                        active
                                            ? 'border-cyan-500 bg-cyan-50 text-cyan-700'
                                            : 'border-slate-200 bg-white text-slate-500 hover:border-slate-300 hover:text-slate-700'
                                    }`}
                                >
                                    {preset.label}
                                </button>
                            );
                        })}
                    </div>
                </div>
            </form>

            {(summary.credit_sales > 0 || summary.debt_paid > 0) && (
                <p className="mt-2.5 text-xs text-slate-500">
                    Kasbon baru {rupiah(summary.credit_sales)} belum dihitung sebagai kas masuk. Kasbon yang dibayar{' '}
                    {rupiah(summary.debt_paid)} sudah termasuk.
                </p>
            )}

            <div className="mt-2.5 grid grid-cols-2 gap-2.5 xl:grid-cols-5">
                <div className="rounded-xl border border-slate-200 bg-white p-3.5">
                    <p className="text-[11px] font-medium text-slate-500">Kas masuk tunai</p>
                    <p className="mt-1 text-lg font-semibold tracking-tight text-slate-900 tabular-nums">
                        {rupiah(summary.cash_in)}
                    </p>
                    <p className="mt-1 text-[11px] font-medium text-slate-400">Tunai diterima − kembalian</p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white p-3.5">
                    <p className="text-[11px] font-medium text-slate-500">Kas masuk non-tunai</p>
                    <p className="mt-1 text-lg font-semibold tracking-tight text-slate-900 tabular-nums">
                        {rupiah(summary.non_cash_in)}
                    </p>
                    <p className="mt-1 text-[11px] font-medium text-slate-400">QRIS / transfer / kartu</p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white p-3.5">
                    <p className="text-[11px] font-medium text-slate-500">Refund / retur</p>
                    <p
                        className={`mt-1 text-lg font-semibold tracking-tight tabular-nums ${
                            totalRefund > 0 ? 'text-amber-700' : 'text-slate-900'
                        }`}
                    >
                        {totalRefund > 0 ? '- ' : ''}
                        {rupiah(totalRefund)}
                    </p>
                    <p className="mt-1 text-[11px] font-medium text-slate-400">
                        Tunai {rupiah(summary.cash_refund)} · non-tunai {rupiah(summary.non_cash_refund)}
                    </p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white p-3.5">
                    <p className="text-[11px] font-medium text-slate-500">Beban operasional</p>
                    <p
                        className={`mt-1 text-lg font-semibold tracking-tight tabular-nums ${
                            summary.expenses > 0 ? 'text-rose-600' : 'text-slate-400'
                        }`}
                    >
                        {summary.expenses > 0 ? '- ' : ''}
                        {rupiah(summary.expenses)}
                    </p>
                    <p className="mt-1 text-[11px] font-medium text-slate-400">
                        Tunai {rupiah(summary.cash_expenses)} · non-tunai {rupiah(summary.non_cash_expenses)}
                    </p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white p-3.5">
                    <p className="text-[11px] font-medium text-slate-500">Arus kas setelah beban</p>
                    <p
                        className={`mt-1 text-lg font-semibold tracking-tight tabular-nums ${
                            summary.net_after_expenses >= 0 ? 'text-emerald-700' : 'text-rose-700'
                        }`}
                    >
                        {rupiah(summary.net_after_expenses)}
                    </p>
                    <p className="mt-1 text-[11px] font-medium text-slate-400">Penerimaan − refund − beban</p>
                </div>
            </div>

            <div className="mt-2.5 grid items-start gap-2.5 lg:grid-cols-3">
                <div className="overflow-hidden rounded-xl border border-slate-200 bg-white lg:col-span-2">
                    <div className="flex items-center justify-between gap-2 border-b border-slate-100 px-4 py-3">
                        <h2 className="flex items-center gap-1.5 text-[13px] font-semibold text-slate-800">
                            <Icon name="calendar-days" className="h-4 w-4 shrink-0 text-slate-400" /> Arus kas harian
                        </h2>
                        {daily.length > 31 && (
                            <span className="rounded-full bg-slate-100 px-2 py-0.5 text-[10px] font-semibold text-slate-500">
                                31 hari terakhir dari periode
                            </span>
                        )}
                    </div>
                    <div className="overflow-x-auto">
                        <table className="w-full text-left text-xs">
                            <thead className="border-b border-slate-100 bg-slate-50/50">
                                <tr>
                                    <th className={th}>Tanggal</th>
                                    <th className={`${th} text-right`}>Tunai masuk</th>
                                    <th className={`${th} text-right`}>Non-tunai masuk</th>
                                    <th className={`${th} text-right`}>Refund</th>
                                    <th className={`${th} text-right`}>Beban</th>
                                    <th className={`${th} text-right`}>Bersih</th>
                                </tr>
                            </thead>
                            <tbody className="divide-y divide-slate-100 text-slate-600">
                                {[...dailyRows].reverse().map((day) => {
                                    const dayRefund = day.cash_refund + day.non_cash_refund;
                                    const empty =
                                        day.net_after_expenses === 0 &&
                                        day.cash_in === 0 &&
                                        day.non_cash_in === 0 &&
                                        dayRefund === 0 &&
                                        day.expenses === 0;

                                    return (
                                        <tr key={day.date} className={empty ? 'text-slate-400' : ''}>
                                            <td className={`${td} whitespace-nowrap tabular-nums`}>
                                                {longDate(day.date)}
                                            </td>
                                            <td className={`${td} text-right tabular-nums`}>{rupiah(day.cash_in)}</td>
                                            <td className={`${td} text-right tabular-nums`}>
                                                {rupiah(day.non_cash_in)}
                                            </td>
                                            <td
                                                className={`${td} text-right tabular-nums ${
                                                    dayRefund > 0 ? 'text-amber-700' : ''
                                                }`}
                                            >
                                                {dayRefund > 0 ? '- ' : ''}
                                                {rupiah(dayRefund)}
                                            </td>
                                            <td
                                                className={`${td} text-right tabular-nums ${
                                                    day.expenses > 0 ? 'text-rose-600' : ''
                                                }`}
                                            >
                                                {day.expenses > 0 ? '- ' : ''}
                                                {rupiah(day.expenses)}
                                            </td>
                                            <td
                                                className={`${td} text-right font-semibold tabular-nums ${
                                                    day.net_after_expenses < 0
                                                        ? 'text-rose-700'
                                                        : day.net_after_expenses > 0
                                                          ? 'text-slate-800'
                                                          : ''
                                                }`}
                                            >
                                                {rupiah(day.net_after_expenses)}
                                            </td>
                                        </tr>
                                    );
                                })}
                            </tbody>
                        </table>
                    </div>
                </div>

                <div className="flex flex-col gap-2.5">
                    <div className="overflow-hidden rounded-xl border border-slate-200 bg-white">
                        <div className="border-b border-slate-100 px-4 py-3">
                            <h2 className="flex items-center gap-1.5 text-[13px] font-semibold text-slate-800">
                                <Icon name="wallet" className="h-4 w-4 shrink-0 text-slate-400" /> Penerimaan per metode
                            </h2>
                        </div>
                        <div className="p-3.5">
                            {byMethod.map((row) => (
                                <div key={row.method} className="mb-3 last:mb-0">
                                    <div className="flex items-center justify-between gap-2 text-xs">
                                        <span className="font-medium text-slate-800">{row.method}</span>
                                        <span className="font-semibold text-slate-800 tabular-nums">
                                            {rupiah(row.total)}
                                        </span>
                                    </div>
                                    <div className="mt-1.5 flex items-center gap-2">
                                        <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-slate-100">
                                            <div
                                                className="h-1.5 rounded-full bg-cyan-500"
                                                style={{
                                                    width: `${Math.max(4, Math.round((row.total / maxMethod) * 100))}%`,
                                                }}
                                            />
                                        </div>
                                        <span className="shrink-0 text-[10px] font-medium text-slate-400 tabular-nums">
                                            {number(row.total)}
                                        </span>
                                    </div>
                                </div>
                            ))}
                            {byMethod.length === 0 && (
                                <p className="py-6 text-center text-xs text-slate-400">
                                    <Icon name="inbox" className="mx-auto mb-1.5 block h-5 w-5 text-slate-300" />
                                    Belum ada penerimaan pada periode ini.
                                </p>
                            )}
                        </div>
                    </div>

                    {byCategory.length > 0 && (
                        <div className="overflow-hidden rounded-xl border border-slate-200 bg-white">
                            <div className="flex items-center justify-between gap-2 border-b border-slate-100 px-4 py-3">
                                <h2 className="flex items-center gap-1.5 text-[13px] font-semibold text-slate-800">
                                    <Icon name="tag" className="h-4 w-4 shrink-0 text-slate-400" /> Beban per kategori
                                </h2>
                                <Link
                                    href={`/expenses?from=${from}&to=${to}`}
                                    className="text-[11px] font-semibold text-cyan-600 hover:text-cyan-700"
                                >
                                    Kelola →
                                </Link>
                            </div>
                            <div className="p-3.5">
                                {byCategory.map((row) => (
                                    <div key={row.category} className="mb-3 last:mb-0">
                                        <div className="flex items-center justify-between gap-2 text-xs">
                                            <span className="font-medium text-slate-800">{row.category}</span>
                                            <span className="font-semibold text-slate-800 tabular-nums">
                                                {rupiah(row.total)}
                                            </span>
                                        </div>
                                        <div className="mt-1.5 flex items-center gap-2">
                                            <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-slate-100">
                                                <div
                                                    className="h-1.5 rounded-full bg-rose-400"
                                                    style={{
                                                        width: `${Math.max(4, Math.round((row.total / maxCategory) * 100))}%`,
                                                    }}
                                                />
                                            </div>
                                            <span className="shrink-0 text-[10px] font-medium text-slate-400 tabular-nums">
                                                {number(row.total)}
                                            </span>
                                        </div>
                                    </div>
                                ))}
                            </div>
                        </div>
                    )}
                </div>
            </div>
        </AppLayout>
    );
}
