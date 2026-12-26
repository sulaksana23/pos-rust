import { Head, Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import Icon from '../../components/Icon';
import Pagination from '../../components/Pagination';
import AppLayout from '../../layouts/AppLayout';
import { rupiah } from '../../lib/format';
import type { Paginator, SharedProps } from '../../types';

type CustomerRow = {
    id: number;
    name: string;
    phone: string | null;
    email: string | null;
    points: number;
    debt: number;
    transactions_count: number;
    spent_total: number;
};

export default function Index({
    customers,
    totalCustomers,
    filters,
}: {
    customers: Paginator<CustomerRow>;
    totalCustomers: number;
    filters: { q: string | null };
}) {
    const isAdmin = usePage<SharedProps>().props.auth.user?.is_admin ?? false;
    const [query, setQuery] = useState(filters.q ?? '');

    function apply(event: React.FormEvent) {
        event.preventDefault();
        router.get('/customers', query.trim() === '' ? {} : { q: query }, {
            preserveState: true,
            preserveScroll: true,
            replace: true,
        });
    }

    return (
        <AppLayout title="Pelanggan">
            <Head title="Pelanggan" />

            <div className="flex flex-wrap items-center justify-between gap-2.5">
                <div>
                    <h2 className="flex items-center gap-2 text-[15px] font-semibold tracking-tight text-slate-900">
                        <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-cyan-50 text-cyan-600">
                            <Icon name="user" className="h-4 w-4" />
                        </span>
                        Pelanggan & Member
                    </h2>
                    <p className="mt-0.5 text-xs text-slate-500">
                        Riwayat belanja, poin loyalti, dan data kontak pelanggan.
                    </p>
                </div>

                <span className="inline-flex items-center gap-1.5 rounded-full border border-slate-200 bg-white px-2 py-1 text-[11px] font-medium text-slate-500">
                    <span className="h-1.5 w-1.5 rounded-full bg-cyan-500" />
                    {totalCustomers} pelanggan
                </span>
            </div>

            <form
                onSubmit={apply}
                className="mt-3 flex flex-wrap items-center gap-2 rounded-xl border border-slate-200 bg-white p-3"
            >
                <div className="relative min-w-[200px] flex-1">
                    <Icon
                        name="search"
                        className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-slate-400"
                    />
                    <input
                        type="text"
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        placeholder="Cari nama atau no. HP..."
                        className="h-9 w-full rounded-lg border border-slate-200 bg-white pr-3 pl-8 text-xs text-slate-800 outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15"
                    />
                </div>
                <button
                    type="submit"
                    className="inline-flex h-9 items-center gap-1.5 rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700"
                >
                    <Icon name="search" className="h-3.5 w-3.5" /> Cari
                </button>
            </form>

            <div className="mt-2.5 overflow-hidden rounded-xl border border-slate-200 bg-white">
                <div className="overflow-x-auto">
                    <table className="w-full text-left text-xs">
                        <thead className="border-b border-slate-100 bg-slate-50/50">
                            <tr>
                                <th className="px-3 py-2 text-[11px] font-semibold text-slate-500">Nama</th>
                                <th className="px-3 py-2 text-[11px] font-semibold text-slate-500">No. HP</th>
                                <th className="px-3 py-2 text-center text-[11px] font-semibold text-slate-500">Poin</th>
                                <th className="px-3 py-2 text-center text-[11px] font-semibold text-slate-500">
                                    Transaksi
                                </th>
                                <th className="px-3 py-2 text-right text-[11px] font-semibold text-slate-500">
                                    Total Belanja
                                </th>
                                <th className="px-3 py-2 text-right text-[11px] font-semibold text-slate-500">Aksi</th>
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100 text-slate-600">
                            {customers.data.map((customer) => (
                                <tr key={customer.id} className="transition hover:bg-slate-50/70">
                                    <td className="px-3 py-2 font-medium text-slate-800">
                                        <Link href={`/customers/${customer.id}`} className="hover:text-cyan-700">
                                            {customer.name}
                                        </Link>
                                        {customer.debt > 0 && (
                                            <span className="block text-[10px] font-semibold text-rose-700 tabular-nums">
                                                Kasbon {rupiah(customer.debt)}
                                            </span>
                                        )}
                                    </td>
                                    <td className="px-3 py-2 tabular-nums">{customer.phone ?? '—'}</td>
                                    <td className="px-3 py-2 text-center font-semibold text-cyan-700 tabular-nums">
                                        {customer.points}
                                    </td>
                                    <td className="px-3 py-2 text-center tabular-nums">
                                        {customer.transactions_count}
                                    </td>
                                    <td className="px-3 py-2 text-right font-semibold text-slate-800 tabular-nums">
                                        {rupiah(customer.spent_total)}
                                    </td>
                                    <td className="px-3 py-2 text-right whitespace-nowrap">
                                        <Link
                                            href={`/customers/${customer.id}`}
                                            className="text-xs font-medium text-cyan-600 hover:text-cyan-700"
                                        >
                                            Detail
                                        </Link>
                                        {isAdmin && (
                                            <Link
                                                href={`/customers/${customer.id}/edit`}
                                                className="ml-3 text-xs font-medium text-slate-500 hover:text-cyan-700"
                                            >
                                                Edit
                                            </Link>
                                        )}
                                    </td>
                                </tr>
                            ))}
                            {customers.data.length === 0 && (
                                <tr>
                                    <td colSpan={6} className="px-4 py-10 text-center text-xs text-slate-400">
                                        Belum ada pelanggan. Tambahkan dari layar kasir atau lengkapi transaksi.
                                    </td>
                                </tr>
                            )}
                        </tbody>
                    </table>
                </div>
            </div>

            <Pagination links={customers.links} />
        </AppLayout>
    );
}
