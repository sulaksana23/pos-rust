import { Head, Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import Icon from '../../components/Icon';
import AppLayout from '../../layouts/AppLayout';
import { datePresets } from '../../lib/dates';
import { number, rupiah } from '../../lib/format';
import type { SharedProps } from '../../types';

type Summary = {
    revenue: number;
    gross: number;
    discount: number;
    tax: number;
    returns: number;
    returns_count: number;
    count: number;
    items_sold: number;
    cost: number;
    profit: number;
    expenses: number;
    net_profit: number;
    average: number;
    margin: number;
};

type DailyRow = { date: string; total: number; expenses: number; count: number };
type ProductRow = { product_name: string; qty_sum: number; revenue: number; profit: number };
type CategoryRow = { category: string; qty_sum: number; revenue: number; profit: number; share: number };
type OrderTypeRow = { order_type: string; trx_count: number; total: number };
type BranchRow = { id: number; name: string; count: number; revenue: number; expenses: number };
type CashierRow = { cashier: string; trx_count: number; total: number };
type PaymentRow = { payment_method: string; trx_count: number; total: number };
type ExpenseCategoryRow = { category: string; total: number };

function shortDate(value: string): string {
    const [, month, day] = value.split('-');
    return `${day}/${month}`;
}

function longDate(value: string): string {
    return value.split('-').reverse().join('/');
}

export default function Index({
    summary,
    daily,
    chartDays,
    dailyTotal,
    topProducts,
    byCategory,
    byOrderType,
    byCashier,
    byBranch,
    byPaymentMethod,
    expensesByCategory,
    from,
    to,
}: {
    summary: Summary;
    daily: DailyRow[];
    chartDays: DailyRow[];
    dailyTotal: number;
    topProducts: ProductRow[];
    byCategory: CategoryRow[];
    byOrderType: OrderTypeRow[];
    byCashier: CashierRow[];
    byBranch: BranchRow[];
    byPaymentMethod: PaymentRow[];
    expensesByCategory: ExpenseCategoryRow[];
    from: string;
    to: string;
}) {
    const [fromDate, setFromDate] = useState(from);
    const [toDate, setToDate] = useState(to);

    const { today, branch } = usePage<SharedProps>().props;
    const presets = datePresets(today);

    const maxDaily = Math.max(1, ...chartDays.map((day) => day.total));
    const maxQty = Math.max(1, ...topProducts.map((item) => item.qty_sum));
    const maxCashier = Math.max(1, ...byCashier.map((row) => row.total));
    const maxOrderType = Math.max(1, ...byOrderType.map((row) => row.total));
    const maxPayment = Math.max(1, ...byPaymentMethod.map((row) => row.total));
    const chartHeight = 110;

    function apply(event: React.FormEvent) {
        event.preventDefault();
        router.get('/reports', { from: fromDate, to: toDate }, { preserveState: true, preserveScroll: true });
    }

    function go(href: string, params: { from: string; to: string }) {
        router.get(href, params, { preserveState: true, preserveScroll: true });
    }

    const inputClass =
        'h-9 rounded-lg border border-slate-200 bg-white px-2 text-xs text-slate-700 tabular-nums outline-none focus:border-cyan-500';
    const th = 'px-3 py-2 text-[11px] font-semibold text-slate-500';
    const td = 'px-3 py-2';

    return (
        <AppLayout title="Laporan Penjualan">
            <Head title="Laporan Penjualan" />

            <div className="flex flex-wrap items-center justify-between gap-2.5">
                <div>
                    <h2 className="flex items-center gap-2 text-[15px] font-semibold tracking-tight text-slate-900">
                        <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-cyan-50 text-cyan-600">
                            <Icon name="chart-bar" className="h-4 w-4" />
                        </span>
                        Laporan Penjualan
                    </h2>
                    <p className="mt-0.5 text-xs text-slate-500">
                        Periode {longDate(from)} – {longDate(to)}
                    </p>
                </div>

                <div className="flex items-center gap-1.5">
                    <Link
                        href={`/reports/cash-flow?from=${from}&to=${to}`}
                        className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 text-xs font-semibold text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                    >
                        <Icon name="arrows-right-left" className="h-3.5 w-3.5" /> Arus Kas
                    </Link>
                    <a
                        href={`/reports/export?from=${from}&to=${to}`}
                        className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 text-xs font-semibold text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                    >
                        <Icon name="download" className="h-3.5 w-3.5" /> Ekspor CSV
                    </a>
                </div>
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
                                    onClick={() => go('/reports', { from: preset.from, to: preset.to })}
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

            {byBranch.length > 0 && (
                <div className="mt-2.5 overflow-x-auto rounded-xl border border-slate-200 bg-white">
                    <h3 className="px-3 pt-3 text-[13px] font-semibold text-slate-800">Semua cabang</h3>
                    <table className="mt-1 w-full text-left text-xs">
                        <thead className="border-b border-slate-100">
                            <tr>
                                <th className={th}>Cabang</th>
                                <th className={`${th} text-right`}>Transaksi</th>
                                <th className={`${th} text-right`}>Omzet</th>
                                <th className={`${th} text-right`}>Beban</th>
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100 text-slate-600">
                            {byBranch.map((row) => (
                                <tr key={row.id} className={row.id === branch.id ? 'bg-cyan-50/60' : ''}>
                                    <td className={`${td} font-medium text-slate-800`}>{row.name}</td>
                                    <td className={`${td} text-right whitespace-nowrap tabular-nums`}>
                                        {number(row.count)}
                                    </td>
                                    <td className={`${td} text-right whitespace-nowrap tabular-nums`}>
                                        {rupiah(row.revenue)}
                                    </td>
                                    <td className={`${td} text-right whitespace-nowrap tabular-nums`}>
                                        {rupiah(row.expenses)}
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                        <tfoot className="border-t border-slate-200 font-semibold text-slate-900">
                            <tr>
                                <td className={td}>Total</td>
                                {(['count', 'revenue', 'expenses'] as const).map((key) => {
                                    const total = byBranch.reduce((sum, row) => sum + row[key], 0);

                                    return (
                                        <td key={key} className={`${td} text-right whitespace-nowrap tabular-nums`}>
                                            {key === 'count' ? number(total) : rupiah(total)}
                                        </td>
                                    );
                                })}
                            </tr>
                        </tfoot>
                    </table>
                    <p className="border-t border-slate-100 px-3 py-2 text-[11px] text-slate-500">
                        Rincian di bawah hanya untuk {branch.name}. Pindah cabang di atas untuk melihat yang lain.
                    </p>
                </div>
            )}

            <div className="mt-2.5 grid grid-cols-2 gap-2.5 xl:grid-cols-4">
                <div className="rounded-xl border border-slate-200 bg-white p-3">
                    <p className="text-[11px] font-medium text-slate-500">Omzet</p>
                    <p className="mt-1 text-lg font-semibold tracking-tight text-slate-900 tabular-nums">
                        {rupiah(summary.revenue)}
                    </p>
                    <p className="mt-1 text-[11px] font-medium text-slate-400">
                        {number(summary.count)} transaksi · {number(summary.items_sold)} item
                    </p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white p-3">
                    <p className="text-[11px] font-medium text-slate-500">Laba kotor</p>
                    <p className="mt-1 text-lg font-semibold tracking-tight text-emerald-700 tabular-nums">
                        {rupiah(summary.profit)}
                    </p>
                    <p className="mt-1 text-[11px] font-medium text-slate-400">
                        Margin{' '}
                        {summary.margin.toLocaleString('id-ID', { minimumFractionDigits: 1, maximumFractionDigits: 1 })}
                        %
                    </p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white p-3">
                    <p className="text-[11px] font-medium text-slate-500">Beban operasional</p>
                    <p
                        className={`mt-1 text-lg font-semibold tracking-tight tabular-nums ${
                            summary.expenses > 0 ? 'text-rose-600' : 'text-slate-400'
                        }`}
                    >
                        {summary.expenses > 0 ? '- ' : ''}
                        {rupiah(summary.expenses)}
                    </p>
                    <p className="mt-1 text-[11px] font-medium text-slate-400">Listrik, sewa, gaji, dll.</p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white p-3">
                    <p className="text-[11px] font-medium text-slate-500">Laba bersih</p>
                    <p
                        className={`mt-1 text-lg font-semibold tracking-tight tabular-nums ${
                            summary.net_profit >= 0 ? 'text-emerald-700' : 'text-rose-700'
                        }`}
                    >
                        {rupiah(summary.net_profit)}
                    </p>
                    <p className="mt-1 text-[11px] font-medium text-slate-400">Laba kotor − beban operasional</p>
                </div>
            </div>

            <div className="mt-2.5 grid grid-cols-2 gap-2.5 sm:grid-cols-3 xl:grid-cols-6">
                <div className="rounded-xl border border-slate-200 bg-white px-3.5 py-2.5">
                    <p className="text-[10px] font-semibold tracking-wide text-slate-400 uppercase">Penjualan kotor</p>
                    <p className="mt-1 text-[13px] font-semibold text-slate-800 tabular-nums">
                        {rupiah(summary.gross)}
                    </p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white px-3.5 py-2.5">
                    <p className="text-[10px] font-semibold tracking-wide text-slate-400 uppercase">Total diskon</p>
                    <p
                        className={`mt-1 text-[13px] font-semibold tabular-nums ${
                            summary.discount > 0 ? 'text-rose-600' : 'text-slate-400'
                        }`}
                    >
                        {summary.discount > 0 ? '- ' : ''}
                        {rupiah(summary.discount)}
                    </p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white px-3.5 py-2.5">
                    <p className="text-[10px] font-semibold tracking-wide text-slate-400 uppercase">Total PPN</p>
                    <p
                        className={`mt-1 text-[13px] font-semibold tabular-nums ${
                            summary.tax > 0 ? 'text-slate-800' : 'text-slate-400'
                        }`}
                    >
                        {rupiah(summary.tax)}
                    </p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white px-3.5 py-2.5">
                    <p className="text-[10px] font-semibold tracking-wide text-slate-400 uppercase">Total retur</p>
                    <p
                        className={`mt-1 text-[13px] font-semibold tabular-nums ${
                            summary.returns > 0 ? 'text-amber-700' : 'text-slate-400'
                        }`}
                    >
                        {summary.returns > 0 ? '- ' : ''}
                        {rupiah(summary.returns)}
                    </p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white px-3.5 py-2.5">
                    <p className="text-[10px] font-semibold tracking-wide text-slate-400 uppercase">Modal terjual</p>
                    <p className="mt-1 text-[13px] font-semibold text-slate-800 tabular-nums">{rupiah(summary.cost)}</p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white px-3.5 py-2.5">
                    <p className="text-[10px] font-semibold tracking-wide text-slate-400 uppercase">
                        Rata-rata / transaksi
                    </p>
                    <p className="mt-1 text-[13px] font-semibold text-slate-800 tabular-nums">
                        {rupiah(summary.average)}
                    </p>
                </div>
            </div>

            {expensesByCategory.length > 0 && (
                <div className="mt-2.5 overflow-hidden rounded-xl border border-slate-200 bg-white">
                    <div className="flex items-center justify-between gap-2 border-b border-slate-100 px-4 py-3">
                        <h2 className="flex items-center gap-1.5 text-[13px] font-semibold text-slate-800">
                            <Icon name="tag" className="h-4 w-4 shrink-0 text-slate-400" /> Beban operasional per
                            kategori
                        </h2>
                        <Link
                            href={`/expenses?from=${from}&to=${to}`}
                            className="text-[11px] font-semibold text-cyan-600 hover:text-cyan-700"
                        >
                            Kelola beban →
                        </Link>
                    </div>
                    <div className="grid gap-2 p-3.5 sm:grid-cols-2 lg:grid-cols-4">
                        {expensesByCategory.map((row) => (
                            <div
                                key={row.category}
                                className="rounded-xl border border-slate-200 bg-slate-50/60 px-3 py-2"
                            >
                                <p className="text-[11px] font-medium text-slate-500">{row.category}</p>
                                <p className="mt-0.5 text-[13px] font-semibold text-slate-800 tabular-nums">
                                    {rupiah(row.total)}
                                </p>
                            </div>
                        ))}
                    </div>
                </div>
            )}

            {summary.count === 0 ? (
                <div className="mt-2.5 rounded-xl border border-slate-200 bg-white px-4 py-12 text-center text-xs text-slate-400">
                    <Icon name="chart-bar" className="mx-auto mb-2 block h-7 w-7 text-slate-300" />
                    Belum ada transaksi pada periode ini.
                </div>
            ) : (
                <>
                    <div className="mt-2.5 grid items-start gap-2.5 lg:grid-cols-3">
                        <div className="overflow-hidden rounded-xl border border-slate-200 bg-white lg:col-span-2">
                            <div className="flex items-center justify-between gap-2 border-b border-slate-100 px-4 py-3">
                                <h2 className="flex items-center gap-1.5 text-[13px] font-semibold text-slate-800">
                                    <Icon name="calendar-days" className="h-4 w-4 shrink-0 text-slate-400" /> Penjualan
                                    harian
                                </h2>
                                <span className="text-[11px] text-slate-400">
                                    {daily.length > 31 && '31 hari terakhir dari periode · '}
                                    Total{' '}
                                    <span className="font-semibold text-slate-700 tabular-nums">
                                        {rupiah(dailyTotal)}
                                    </span>
                                </span>
                            </div>
                            <div className="overflow-x-auto p-3.5">
                                <div className="flex min-w-[560px] gap-2">
                                    <div className="flex h-[138px] w-9 shrink-0 flex-col justify-between pb-5 text-right text-[10px] font-medium text-slate-400 tabular-nums">
                                        <span>{number(maxDaily / 1000)} rb</span>
                                        <span>{number(maxDaily / 2000)} rb</span>
                                        <span>0</span>
                                    </div>
                                    <div className="min-w-0 flex-1">
                                        <div className="relative h-[138px]">
                                            <div className="pointer-events-none absolute inset-x-0 top-0 bottom-5 flex flex-col justify-between">
                                                <div className="border-t border-dashed border-slate-200/80" />
                                                <div className="border-t border-dashed border-slate-200/80" />
                                                <div className="border-t border-dashed border-slate-200/80" />
                                            </div>
                                            <div className="absolute inset-0 flex items-end gap-1">
                                                {chartDays.map((day) => {
                                                    const barPx =
                                                        day.total > 0
                                                            ? Math.max(
                                                                  5,
                                                                  Math.round((day.total / maxDaily) * chartHeight),
                                                              )
                                                            : 2;

                                                    return (
                                                        <div
                                                            key={day.date}
                                                            className="group flex h-full flex-1 flex-col items-center justify-end"
                                                            title={`${longDate(day.date)}: ${rupiah(day.total)} (${day.count} trx)`}
                                                        >
                                                            <div
                                                                className={`w-full max-w-6 rounded-t-md transition-all duration-300 ${
                                                                    day.total === 0
                                                                        ? 'bg-slate-200/80'
                                                                        : 'bg-gradient-to-t from-cyan-600 to-cyan-400 group-hover:from-cyan-700 group-hover:to-cyan-500'
                                                                }`}
                                                                style={{ height: `${barPx}px` }}
                                                            />
                                                        </div>
                                                    );
                                                })}
                                            </div>
                                        </div>
                                        <div className="mt-1.5 flex gap-1">
                                            {chartDays.map((day) => (
                                                <span
                                                    key={day.date}
                                                    className="flex-1 text-center text-[10px] font-medium text-slate-400 tabular-nums"
                                                >
                                                    {shortDate(day.date)}
                                                </span>
                                            ))}
                                        </div>
                                    </div>
                                </div>
                            </div>
                        </div>

                        <div className="overflow-hidden rounded-xl border border-slate-200 bg-white">
                            <div className="flex items-center justify-between gap-2 border-b border-slate-100 px-4 py-3">
                                <h2 className="flex items-center gap-1.5 text-[13px] font-semibold text-slate-800">
                                    <Icon name="box" className="h-4 w-4 shrink-0 text-slate-400" /> Produk terlaris
                                </h2>
                                <span className="rounded-full bg-slate-100 px-2 py-0.5 text-[10px] font-semibold text-slate-500">
                                    Urut jumlah terjual
                                </span>
                            </div>
                            <ul className="divide-y divide-slate-100">
                                {topProducts.map((item, index) => (
                                    <li
                                        key={item.product_name}
                                        className="flex items-center gap-2.5 px-3.5 py-2 transition hover:bg-slate-50/70"
                                    >
                                        <span
                                            className={`flex h-5 w-5 shrink-0 items-center justify-center rounded-md text-[10px] font-semibold ${
                                                index === 0 ? 'bg-cyan-600 text-white' : 'bg-slate-100 text-slate-500'
                                            }`}
                                        >
                                            {index + 1}
                                        </span>
                                        <div className="min-w-0 flex-1">
                                            <div className="flex items-center justify-between gap-2">
                                                <p className="truncate text-xs font-medium text-slate-800">
                                                    {item.product_name}
                                                </p>
                                                <span className="shrink-0 text-xs font-semibold text-slate-700 tabular-nums">
                                                    {rupiah(item.revenue)}
                                                </span>
                                            </div>
                                            <div className="mt-1 flex items-center gap-2">
                                                <div className="h-1 flex-1 overflow-hidden rounded-full bg-slate-100">
                                                    <div
                                                        className="h-1 rounded-full bg-cyan-500"
                                                        style={{
                                                            width: `${Math.max(4, Math.round((item.qty_sum / maxQty) * 100))}%`,
                                                        }}
                                                    />
                                                </div>
                                                <span className="shrink-0 text-[10px] font-medium text-slate-400 tabular-nums">
                                                    {number(item.qty_sum)}x
                                                </span>
                                            </div>
                                            <p className="mt-0.5 text-[10px] text-emerald-600 tabular-nums">
                                                Laba {rupiah(item.profit)}
                                            </p>
                                        </div>
                                    </li>
                                ))}
                                {topProducts.length === 0 && (
                                    <li className="px-3.5 py-6 text-center text-xs text-slate-400">
                                        <Icon name="inbox" className="mx-auto mb-1.5 block h-5 w-5 text-slate-300" />
                                        Tidak ada penjualan.
                                    </li>
                                )}
                            </ul>
                        </div>
                    </div>

                    <div className="mt-2.5 overflow-hidden rounded-xl border border-slate-200 bg-white">
                        <div className="flex items-center justify-between gap-2 border-b border-slate-100 px-4 py-3">
                            <h2 className="flex items-center gap-1.5 text-[13px] font-semibold text-slate-800">
                                <Icon name="tag" className="h-4 w-4 shrink-0 text-slate-400" /> Penjualan per kategori
                                produk
                            </h2>
                            <span className="rounded-full bg-slate-100 px-2 py-0.5 text-[10px] font-semibold text-slate-500">
                                {byCategory.length} kategori
                            </span>
                        </div>
                        {byCategory.length === 0 ? (
                            <p className="py-6 text-center text-xs text-slate-400">
                                <Icon name="inbox" className="mx-auto mb-1.5 block h-5 w-5 text-slate-300" />
                                Tidak ada data.
                            </p>
                        ) : (
                            <div className="grid gap-2.5 p-3.5 sm:grid-cols-2 xl:grid-cols-3">
                                {byCategory.map((row) => (
                                    <div
                                        key={row.category}
                                        className="rounded-xl border border-slate-200 bg-slate-50/60 p-3"
                                    >
                                        <div className="flex items-center justify-between gap-2">
                                            <p className="truncate text-xs font-semibold text-slate-800">
                                                {row.category}
                                            </p>
                                            <span className="shrink-0 text-[11px] font-semibold text-cyan-700 tabular-nums">
                                                {row.share.toLocaleString('id-ID', {
                                                    minimumFractionDigits: 1,
                                                    maximumFractionDigits: 1,
                                                })}
                                                %
                                            </span>
                                        </div>
                                        <p className="mt-1 text-[15px] font-semibold tracking-tight text-slate-900 tabular-nums">
                                            {rupiah(row.revenue)}
                                        </p>
                                        <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-slate-200/70">
                                            <div
                                                className="h-1.5 rounded-full bg-gradient-to-r from-cyan-600 to-cyan-400"
                                                style={{ width: `${Math.max(4, row.share)}%` }}
                                            />
                                        </div>
                                        <p className="mt-1.5 text-[10px] font-medium text-slate-400 tabular-nums">
                                            {number(row.qty_sum)} item ·{' '}
                                            <span className="text-emerald-600">Laba {rupiah(row.profit)}</span>
                                        </p>
                                    </div>
                                ))}
                            </div>
                        )}
                    </div>

                    {byOrderType.length > 0 && (
                        <div className="mt-2.5 overflow-hidden rounded-xl border border-slate-200 bg-white">
                            <div className="flex items-center justify-between gap-2 border-b border-slate-100 px-4 py-3">
                                <h2 className="flex items-center gap-1.5 text-[13px] font-semibold text-slate-800">
                                    <Icon name="cart" className="h-4 w-4 shrink-0 text-slate-400" /> Tipe pesanan
                                </h2>
                                <span className="rounded-full bg-slate-100 px-2 py-0.5 text-[10px] font-semibold text-slate-500">
                                    {byOrderType.length} tipe
                                </span>
                            </div>
                            <div className="grid gap-2.5 p-3.5 sm:grid-cols-3">
                                {byOrderType.map((row) => (
                                    <div
                                        key={row.order_type}
                                        className="rounded-xl border border-slate-200 bg-slate-50/60 p-3"
                                    >
                                        <div className="flex items-center justify-between gap-2">
                                            <p className="text-xs font-semibold text-slate-800">{row.order_type}</p>
                                            <span className="text-[11px] font-medium text-slate-500 tabular-nums">
                                                {number(row.trx_count)} trx
                                            </span>
                                        </div>
                                        <p className="mt-1 text-[15px] font-semibold tracking-tight text-slate-900 tabular-nums">
                                            {rupiah(row.total)}
                                        </p>
                                        <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-slate-200/70">
                                            <div
                                                className="h-1.5 rounded-full bg-gradient-to-r from-cyan-600 to-cyan-400"
                                                style={{
                                                    width: `${Math.max(4, Math.round((row.total / maxOrderType) * 100))}%`,
                                                }}
                                            />
                                        </div>
                                    </div>
                                ))}
                            </div>
                        </div>
                    )}

                    <div className="mt-2.5 grid gap-2.5 lg:grid-cols-3">
                        <div className="overflow-hidden rounded-xl border border-slate-200 bg-white">
                            <div className="border-b border-slate-100 px-4 py-3">
                                <h2 className="flex items-center gap-1.5 text-[13px] font-semibold text-slate-800">
                                    <Icon name="users" className="h-4 w-4 shrink-0 text-slate-400" /> Penjualan per
                                    kasir
                                </h2>
                            </div>
                            <div className="overflow-x-auto">
                                <table className="w-full text-left text-xs">
                                    <thead className="border-b border-slate-100 bg-slate-50/50">
                                        <tr>
                                            <th className={th}>Kasir</th>
                                            <th className={`${th} text-center`}>Transaksi</th>
                                            <th className={`${th} text-right`}>Omzet</th>
                                            <th className={`${th} w-28`}>Porsi</th>
                                        </tr>
                                    </thead>
                                    <tbody className="divide-y divide-slate-100 text-slate-600">
                                        {byCashier.map((row) => (
                                            <tr key={row.cashier}>
                                                <td className={`${td} font-medium text-slate-800`}>{row.cashier}</td>
                                                <td className={`${td} text-center tabular-nums`}>
                                                    {number(row.trx_count)}
                                                </td>
                                                <td
                                                    className={`${td} text-right font-semibold text-slate-800 tabular-nums`}
                                                >
                                                    {rupiah(row.total)}
                                                </td>
                                                <td className={td}>
                                                    <div className="h-1.5 overflow-hidden rounded-full bg-slate-100">
                                                        <div
                                                            className="h-1.5 rounded-full bg-cyan-500"
                                                            style={{
                                                                width: `${Math.max(4, Math.round((row.total / maxCashier) * 100))}%`,
                                                            }}
                                                        />
                                                    </div>
                                                </td>
                                            </tr>
                                        ))}
                                        {byCashier.length === 0 && (
                                            <tr>
                                                <td
                                                    colSpan={4}
                                                    className="px-4 py-8 text-center text-xs text-slate-400"
                                                >
                                                    Tidak ada data.
                                                </td>
                                            </tr>
                                        )}
                                    </tbody>
                                </table>
                            </div>
                        </div>

                        <div className="overflow-hidden rounded-xl border border-slate-200 bg-white">
                            <div className="border-b border-slate-100 px-4 py-3">
                                <h2 className="flex items-center gap-1.5 text-[13px] font-semibold text-slate-800">
                                    <Icon name="credit-card" className="h-4 w-4 shrink-0 text-slate-400" /> Metode
                                    pembayaran
                                </h2>
                            </div>
                            <div className="p-3.5">
                                {byPaymentMethod.map((row) => (
                                    <div key={row.payment_method} className="mb-3 last:mb-0">
                                        <div className="flex items-center justify-between gap-2 text-xs">
                                            <span className="font-medium text-slate-800">{row.payment_method}</span>
                                            <span className="font-semibold text-slate-800 tabular-nums">
                                                {rupiah(row.total)}
                                            </span>
                                        </div>
                                        <div className="mt-1.5 flex items-center gap-2">
                                            <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-slate-100">
                                                <div
                                                    className="h-1.5 rounded-full bg-cyan-500"
                                                    style={{
                                                        width: `${Math.max(4, Math.round((row.total / maxPayment) * 100))}%`,
                                                    }}
                                                />
                                            </div>
                                            <span className="shrink-0 text-[10px] font-medium text-slate-400 tabular-nums">
                                                {number(row.trx_count)} trx
                                            </span>
                                        </div>
                                    </div>
                                ))}
                                {byPaymentMethod.length === 0 && (
                                    <p className="py-6 text-center text-xs text-slate-400">Tidak ada data.</p>
                                )}
                            </div>
                        </div>

                        <div className="overflow-hidden rounded-xl border border-slate-200 bg-white">
                            <div className="flex items-center justify-between gap-2 border-b border-slate-100 px-4 py-3">
                                <h2 className="flex items-center gap-1.5 text-[13px] font-semibold text-slate-800">
                                    <Icon name="document-text" className="h-4 w-4 shrink-0 text-slate-400" /> Rincian
                                    harian
                                </h2>
                                <span className="rounded-full bg-slate-100 px-2 py-0.5 text-[10px] font-semibold text-slate-500">
                                    {daily.length} hari
                                </span>
                            </div>
                            <div className="max-h-80 overflow-y-auto">
                                <table className="w-full text-left text-xs">
                                    <thead className="sticky top-0 border-b border-slate-100 bg-slate-50">
                                        <tr>
                                            <th className={th}>Tanggal</th>
                                            <th className={`${th} text-center`}>Transaksi</th>
                                            <th className={`${th} text-right`}>Omzet</th>
                                        </tr>
                                    </thead>
                                    <tbody className="divide-y divide-slate-100 text-slate-600">
                                        {[...daily].reverse().map((day) => (
                                            <tr key={day.date} className={day.total === 0 ? 'text-slate-400' : ''}>
                                                <td className={`${td} tabular-nums`}>{longDate(day.date)}</td>
                                                <td className={`${td} text-center tabular-nums`}>{day.count}</td>
                                                <td className={`${td} text-right font-medium tabular-nums`}>
                                                    {rupiah(day.total)}
                                                </td>
                                            </tr>
                                        ))}
                                    </tbody>
                                </table>
                            </div>
                        </div>
                    </div>
                </>
            )}
        </AppLayout>
    );
}
