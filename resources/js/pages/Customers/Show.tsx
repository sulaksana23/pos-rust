import { Head, Link, router, usePage } from '@inertiajs/react';

import DebtPaymentForm from '../../components/DebtPaymentForm';
import Icon from '../../components/Icon';
import Pagination from '../../components/Pagination';
import AppLayout from '../../layouts/AppLayout';
import { rupiah } from '../../lib/format';
import { debtReminder, whatsappUrl } from '../../lib/whatsapp';
import type { Paginator, SharedProps } from '../../types';

type Customer = {
    id: number;
    name: string;
    phone: string | null;
    email: string | null;
    note: string | null;
    points: number;
    debt: number;
};
type DebtPayment = {
    id: number;
    created_at: string;
    method_label: string;
    amount: number;
    debt_after: number;
    cashier: string;
    note: string | null;
};
type Stats = { count: number; total: number; last_at: string | null; points_earned: number; points_redeemed: number };
type Row = {
    id: number;
    receipt_no: string;
    created_at: string;
    cashier: string;
    total: number;
    status: 'completed' | 'voided';
    order_label: string;
    payment_method: string;
};

export default function Show({
    customer,
    stats,
    transactions,
    debtPayments,
}: {
    customer: Customer;
    stats: Stats;
    transactions: Paginator<Row>;
    debtPayments: DebtPayment[];
}) {
    const isAdmin = usePage<SharedProps>().props.auth.user?.is_admin ?? false;
    const { storeName } = usePage<SharedProps>().props;

    function remove() {
        if (window.confirm(`Hapus pelanggan ${customer.name}? Riwayat transaksinya tetap tersimpan.`)) {
            router.delete(`/customers/${customer.id}`);
        }
    }

    return (
        <AppLayout title={customer.name}>
            <Head title={customer.name} />

            <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
                <div>
                    <h2 className="flex items-center gap-2 text-[15px] font-semibold tracking-tight text-slate-900">
                        <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-cyan-50 text-cyan-600">
                            <Icon name="user" className="h-4 w-4" />
                        </span>
                        {customer.name}
                    </h2>
                    <p className="mt-0.5 text-xs text-slate-500">
                        {customer.phone ?? 'Tanpa no. HP'}
                        {customer.email ? ` · ${customer.email}` : ''}
                    </p>
                </div>

                <div className="flex items-center gap-2">
                    <Link
                        href="/customers"
                        className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 text-xs font-semibold text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                    >
                        <Icon name="arrow-left" className="h-3.5 w-3.5" /> Kembali
                    </Link>
                    {isAdmin && (
                        <>
                            <Link
                                href={`/customers/${customer.id}/edit`}
                                className="inline-flex h-9 items-center gap-1.5 rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700"
                            >
                                <Icon name="pencil" className="h-3.5 w-3.5" /> Edit
                            </Link>
                            <button
                                type="button"
                                onClick={remove}
                                className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-rose-200 bg-rose-50 px-3 text-xs font-semibold text-rose-600 transition hover:bg-rose-100"
                            >
                                <Icon name="trash" className="h-3.5 w-3.5" /> Hapus
                            </button>
                        </>
                    )}
                </div>
            </div>

            <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
                <div className="rounded-xl border border-slate-200 bg-white p-3.5">
                    <p className="text-[11px] font-medium text-slate-500">Saldo poin</p>
                    <p className="mt-1 text-lg font-semibold text-cyan-700 tabular-nums">{customer.points}</p>
                    <p className="mt-0.5 text-[10px] text-slate-400">
                        +{stats.points_earned} didapat · -{stats.points_redeemed} ditukar
                    </p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white p-3.5">
                    <p className="text-[11px] font-medium text-slate-500">Total belanja</p>
                    <p className="mt-1 text-lg font-semibold text-slate-900 tabular-nums">{rupiah(stats.total)}</p>
                    <p className="mt-0.5 text-[10px] text-slate-400">{stats.count} transaksi</p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white p-3.5">
                    <p className="text-[11px] font-medium text-slate-500">Terakhir belanja</p>
                    <p className="mt-1 text-sm font-semibold text-slate-800">{stats.last_at ?? '—'}</p>
                </div>
                <div className="rounded-xl border border-slate-200 bg-white p-3.5">
                    <p className="text-[11px] font-medium text-slate-500">Catatan</p>
                    <p className="mt-1 text-xs text-slate-600">{customer.note || '—'}</p>
                </div>
            </div>

            {(customer.debt > 0 || debtPayments.length > 0) && (
                <div className="mt-3 rounded-xl border border-slate-200 bg-white p-3.5">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <h3 className="text-[13px] font-semibold text-slate-800">
                            Sisa kasbon{' '}
                            <span className={customer.debt > 0 ? 'text-rose-700' : 'text-emerald-700'}>
                                {customer.debt > 0 ? rupiah(customer.debt) : 'lunas'}
                            </span>
                        </h3>
                        {customer.debt > 0 && customer.phone && (
                            <a
                                href={whatsappUrl(
                                    customer.phone,
                                    debtReminder(storeName, customer.name, customer.debt),
                                )}
                                target="_blank"
                                rel="noopener"
                                className="text-[11px] font-semibold text-emerald-700 hover:underline"
                            >
                                Ingatkan lewat WA
                            </a>
                        )}
                    </div>
                    {customer.debt > 0 && (
                        <div className="mt-2.5">
                            <DebtPaymentForm customerId={customer.id} debt={customer.debt} />
                        </div>
                    )}
                    {debtPayments.length > 0 && (
                        <ul className="mt-3 divide-y divide-slate-100 border-t border-slate-100 text-xs">
                            {debtPayments.map((payment) => (
                                <li key={payment.id} className="flex justify-between gap-3 py-2">
                                    <span className="text-slate-500">
                                        {payment.created_at}, {payment.method_label}, {payment.cashier}
                                        {payment.note && <span className="block text-slate-400">{payment.note}</span>}
                                    </span>
                                    <span className="text-right">
                                        <span className="block font-semibold text-emerald-700 tabular-nums">
                                            {rupiah(payment.amount)}
                                        </span>
                                        <span className="text-[10px] text-slate-400 tabular-nums">
                                            Sisa {rupiah(payment.debt_after)}
                                        </span>
                                    </span>
                                </li>
                            ))}
                        </ul>
                    )}
                </div>
            )}

            <div className="mt-3">
                <h3 className="mb-1.5 text-xs font-semibold text-slate-700">Riwayat Transaksi</h3>
                <div className="overflow-hidden rounded-xl border border-slate-200 bg-white">
                    <div className="overflow-x-auto">
                        <table className="w-full text-left text-xs">
                            <thead className="border-b border-slate-100 bg-slate-50/50">
                                <tr>
                                    <th className="px-3 py-2 text-[11px] font-semibold text-slate-500">No. Struk</th>
                                    <th className="px-3 py-2 text-[11px] font-semibold text-slate-500">Waktu</th>
                                    <th className="px-3 py-2 text-[11px] font-semibold text-slate-500">Kasir</th>
                                    <th className="px-3 py-2 text-center text-[11px] font-semibold text-slate-500">
                                        Status
                                    </th>
                                    <th className="px-3 py-2 text-right text-[11px] font-semibold text-slate-500">
                                        Total
                                    </th>
                                </tr>
                            </thead>
                            <tbody className="divide-y divide-slate-100 text-slate-600">
                                {transactions.data.map((transaction) => (
                                    <tr key={transaction.id}>
                                        <td className="px-3 py-2">
                                            <Link
                                                href={`/transactions/${transaction.id}`}
                                                className="font-mono text-[11px] font-medium text-slate-700 hover:text-cyan-700"
                                            >
                                                {transaction.receipt_no}
                                            </Link>
                                            <span className="block text-[10px] text-slate-400">
                                                {transaction.order_label}
                                            </span>
                                        </td>
                                        <td className="px-3 py-2 tabular-nums">{transaction.created_at}</td>
                                        <td className="px-3 py-2">{transaction.cashier}</td>
                                        <td className="px-3 py-2 text-center">
                                            {transaction.status === 'voided' ? (
                                                <span className="rounded-full bg-rose-50 px-2 py-0.5 text-[10px] font-semibold text-rose-700">
                                                    Dibatalkan
                                                </span>
                                            ) : (
                                                <span className="rounded-full bg-emerald-50 px-2 py-0.5 text-[10px] font-semibold text-emerald-700">
                                                    {transaction.payment_method === 'credit' ? 'Kasbon' : 'Selesai'}
                                                </span>
                                            )}
                                        </td>
                                        <td className="px-3 py-2 text-right font-semibold text-slate-800 tabular-nums">
                                            {rupiah(transaction.total)}
                                        </td>
                                    </tr>
                                ))}
                                {transactions.data.length === 0 && (
                                    <tr>
                                        <td colSpan={5} className="px-4 py-8 text-center text-xs text-slate-400">
                                            Belum ada transaksi untuk pelanggan ini.
                                        </td>
                                    </tr>
                                )}
                            </tbody>
                        </table>
                    </div>
                </div>
                <Pagination links={transactions.links} />
            </div>
        </AppLayout>
    );
}
