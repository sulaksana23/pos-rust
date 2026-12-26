import { Head, Link, usePage } from '@inertiajs/react';

import Icon from '../../components/Icon';
import Pagination from '../../components/Pagination';
import AppLayout from '../../layouts/AppLayout';
import { rupiah } from '../../lib/format';
import { debtReminder, whatsappUrl } from '../../lib/whatsapp';
import type { Paginator, SharedProps } from '../../types';

type Debtor = { id: number; name: string; phone: string | null; debt: number };
type RecentPayment = {
    id: number;
    created_at: string;
    customer: string | null;
    method_label: string;
    amount: number;
    cashier: string;
};

export default function Index({
    customers,
    recent,
    totalDebt,
}: {
    customers: Paginator<Debtor>;
    recent: RecentPayment[];
    totalDebt: number;
}) {
    const { storeName } = usePage<SharedProps>().props;

    return (
        <AppLayout title="Kasbon">
            <Head title="Kasbon" />

            <div className="flex flex-wrap items-end justify-between gap-2.5">
                <div>
                    <h2 className="flex items-center gap-2 text-[15px] font-semibold tracking-tight text-slate-900">
                        <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-cyan-50 text-cyan-600">
                            <Icon name="wallet" className="h-4 w-4" />
                        </span>
                        Kasbon Pelanggan
                    </h2>
                    <p className="mt-0.5 text-xs text-slate-500">
                        Catat kasbon baru dari layar Kasir dengan metode bayar Kasbon.
                    </p>
                </div>
                <div className="sm:text-right">
                    <p className="text-[11px] font-medium text-slate-500">
                        Belum dibayar oleh {customers.total} pelanggan
                    </p>
                    <p className="text-lg font-semibold text-rose-700 tabular-nums">{rupiah(totalDebt)}</p>
                </div>
            </div>

            <div className="mt-3 grid items-start gap-3 lg:grid-cols-[minmax(0,1fr)_340px]">
                <div>
                    <ul className="divide-y divide-slate-100 overflow-hidden rounded-xl border border-slate-200 bg-white">
                        {customers.data.map((customer) => (
                            <li key={customer.id} className="flex flex-wrap items-center gap-x-3 gap-y-2 px-3.5 py-3">
                                <div className="min-w-32 flex-1">
                                    <Link
                                        href={`/customers/${customer.id}`}
                                        className="block truncate text-[13px] font-medium text-slate-800 hover:text-cyan-700"
                                    >
                                        {customer.name}
                                    </Link>
                                    <p className="text-[11px] text-slate-400">{customer.phone ?? 'Tanpa no. HP'}</p>
                                </div>
                                <p className="text-[13px] font-semibold text-rose-700 tabular-nums">
                                    {rupiah(customer.debt)}
                                </p>
                                <div className="flex gap-1.5">
                                    {customer.phone && (
                                        <a
                                            href={whatsappUrl(
                                                customer.phone,
                                                debtReminder(storeName, customer.name, customer.debt),
                                            )}
                                            target="_blank"
                                            rel="noopener"
                                            className="inline-flex h-8 items-center rounded-lg border border-emerald-200 bg-emerald-50 px-2.5 text-[11px] font-semibold text-emerald-700 transition hover:bg-emerald-100"
                                        >
                                            Ingatkan lewat WA
                                        </a>
                                    )}
                                    <Link
                                        href={`/customers/${customer.id}`}
                                        className="inline-flex h-8 items-center rounded-lg bg-cyan-600 px-2.5 text-[11px] font-semibold text-white transition hover:bg-cyan-700"
                                    >
                                        Bayar
                                    </Link>
                                </div>
                            </li>
                        ))}
                        {customers.data.length === 0 && (
                            <li className="px-4 py-10 text-center text-xs text-slate-400">
                                Tidak ada kasbon yang belum dibayar.
                            </li>
                        )}
                    </ul>
                    <Pagination links={customers.links} />
                </div>

                <div className="rounded-xl border border-slate-200 bg-white p-3.5">
                    <h3 className="text-[13px] font-semibold text-slate-800">Pembayaran terakhir</h3>
                    <ul className="mt-2 divide-y divide-slate-100">
                        {recent.map((payment) => (
                            <li key={payment.id} className="flex justify-between gap-2 py-2 text-xs">
                                <span className="min-w-0">
                                    <span className="block truncate font-medium text-slate-700">
                                        {payment.customer ?? 'Pelanggan dihapus'}
                                    </span>
                                    <span className="text-[10px] text-slate-400">
                                        {payment.created_at}, {payment.method_label}, {payment.cashier}
                                    </span>
                                </span>
                                <span className="font-semibold text-emerald-700 tabular-nums">
                                    {rupiah(payment.amount)}
                                </span>
                            </li>
                        ))}
                        {recent.length === 0 && (
                            <li className="py-4 text-center text-xs text-slate-400">Belum ada pembayaran.</li>
                        )}
                    </ul>
                </div>
            </div>
        </AppLayout>
    );
}
