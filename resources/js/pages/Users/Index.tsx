import { Head, Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import Icon from '../../components/Icon';
import Pagination from '../../components/Pagination';
import AppLayout from '../../layouts/AppLayout';
import type { Paginator, SharedProps } from '../../types';

type UserRow = {
    id: number;
    name: string;
    email: string;
    role: 'admin' | 'kasir';
    role_label: string;
    branch: string;
    active: boolean;
    transactions_count: number;
    created_at: string;
};

type Summary = { total: number; admin: number; kasir: number; inactive: number };

export default function Index({
    users,
    summary,
    q,
    role,
}: {
    users: Paginator<UserRow>;
    summary: Summary;
    q: string | null;
    role: string | null;
}) {
    const [query, setQuery] = useState(q ?? '');
    const { branches } = usePage<SharedProps>().props;
    const [selectedRole, setSelectedRole] = useState(role ?? '');

    const inputClass =
        'h-9 w-full rounded-lg border border-slate-200 bg-white px-2.5 text-xs text-slate-800 outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15';

    function apply(event: React.FormEvent) {
        event.preventDefault();

        router.get(
            '/users',
            Object.fromEntries(Object.entries({ q: query, role: selectedRole }).filter(([, value]) => value !== '')),
            { preserveState: true, preserveScroll: true, replace: true },
        );
    }

    function remove(user: UserRow) {
        if (window.confirm(`Hapus pengguna ${user.name}?`)) {
            router.delete(`/users/${user.id}`, { preserveScroll: true });
        }
    }

    return (
        <AppLayout title="Pengguna">
            <Head title="Pengguna" />

            <div className="flex flex-wrap items-center justify-between gap-2.5">
                <div>
                    <h2 className="flex items-center gap-2 text-[15px] font-semibold tracking-tight text-slate-900">
                        <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-cyan-50 text-cyan-600">
                            <Icon name="users" className="h-4 w-4" />
                        </span>
                        Pengguna
                    </h2>
                    <p className="mt-0.5 text-xs text-slate-500">
                        Kelola akun admin dan kasir yang bisa masuk ke aplikasi.
                    </p>
                </div>

                <div className="flex flex-wrap items-center gap-1.5 text-[11px] font-medium text-slate-500">
                    <span className="inline-flex items-center gap-1.5 rounded-full border border-slate-200 bg-white px-2 py-1">
                        {summary.total} pengguna
                    </span>
                    <span className="inline-flex items-center gap-1.5 rounded-full border border-cyan-200 bg-cyan-50 px-2 py-1 text-cyan-700">
                        {summary.admin} admin
                    </span>
                    <span className="inline-flex items-center gap-1.5 rounded-full border border-slate-200 bg-white px-2 py-1">
                        {summary.kasir} kasir
                    </span>
                    <span className="inline-flex items-center gap-1.5 rounded-full border border-slate-200 bg-white px-2 py-1">
                        {summary.inactive} nonaktif
                    </span>
                    <Link
                        href="/users/create"
                        className="inline-flex h-9 items-center gap-1.5 rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700"
                    >
                        <Icon name="plus" className="h-3.5 w-3.5" /> Tambah Pengguna
                    </Link>
                </div>
            </div>

            <form
                onSubmit={apply}
                className="mt-3 flex flex-wrap items-end gap-2 rounded-xl border border-slate-200 bg-white p-3"
            >
                <div className="min-w-[180px] flex-1">
                    <label htmlFor="q" className="mb-1 block text-[11px] font-medium text-slate-600">
                        Cari nama atau email
                    </label>
                    <input
                        id="q"
                        type="text"
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        className={inputClass}
                    />
                </div>
                <div>
                    <label htmlFor="role" className="mb-1 block text-[11px] font-medium text-slate-600">
                        Peran
                    </label>
                    <select
                        id="role"
                        value={selectedRole}
                        onChange={(event) => setSelectedRole(event.target.value)}
                        className={`${inputClass} w-32`}
                    >
                        <option value="">Semua</option>
                        <option value="admin">Admin</option>
                        <option value="kasir">Kasir</option>
                    </select>
                </div>
                <button
                    type="submit"
                    className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-slate-200 px-3 text-xs font-semibold text-slate-700 transition hover:bg-slate-50"
                >
                    <Icon name="filter" className="h-3.5 w-3.5" /> Terapkan
                </button>
            </form>

            <div className="mt-3 overflow-hidden rounded-xl border border-slate-200 bg-white">
                <table className="w-full text-xs">
                    <thead className="bg-slate-50 text-[11px] uppercase tracking-wide text-slate-500">
                        <tr>
                            <th className="px-3 py-2 text-left">Nama</th>
                            <th className="px-3 py-2 text-left">Email</th>
                            <th className="px-3 py-2 text-left">Peran</th>
                            <th className="px-3 py-2 text-center">Status</th>
                            <th className="px-3 py-2 text-right">Transaksi</th>
                            <th className="px-3 py-2 text-right">Aksi</th>
                        </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-100">
                        {users.data.length === 0 && (
                            <tr>
                                <td colSpan={6} className="px-3 py-6 text-center text-slate-400">
                                    Tidak ada pengguna.
                                </td>
                            </tr>
                        )}
                        {users.data.map((user) => (
                            <tr key={user.id} className={user.active ? '' : 'bg-slate-50/60 text-slate-400'}>
                                <td className="px-3 py-2 font-medium text-slate-800">{user.name}</td>
                                <td className="px-3 py-2 text-slate-600">{user.email}</td>
                                <td className="px-3 py-2">
                                    <span
                                        className={`rounded-full border px-2 py-0.5 text-[10px] font-semibold ${
                                            user.role === 'admin'
                                                ? 'border-cyan-200 bg-cyan-50 text-cyan-700'
                                                : 'border-slate-200 bg-slate-50 text-slate-600'
                                        }`}
                                    >
                                        {user.role_label}
                                    </span>
                                    {branches.length > 1 && (
                                        <span className="ml-2 text-[11px] text-slate-500">{user.branch}</span>
                                    )}
                                </td>
                                <td className="px-3 py-2 text-center">
                                    <span
                                        className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                                            user.active
                                                ? 'bg-emerald-50 text-emerald-700'
                                                : 'bg-slate-200 text-slate-600'
                                        }`}
                                    >
                                        {user.active ? 'Aktif' : 'Nonaktif'}
                                    </span>
                                </td>
                                <td className="px-3 py-2 text-right tabular-nums text-slate-600">
                                    {user.transactions_count}
                                </td>
                                <td className="px-3 py-2">
                                    <div className="flex justify-end gap-1">
                                        <Link
                                            href={`/users/${user.id}/edit`}
                                            title="Ubah"
                                            className="flex h-7 w-7 items-center justify-center rounded-md text-slate-400 transition hover:bg-cyan-50 hover:text-cyan-600"
                                        >
                                            <Icon name="pencil" className="h-3.5 w-3.5" />
                                        </Link>
                                        <button
                                            type="button"
                                            onClick={() => remove(user)}
                                            title="Hapus"
                                            className="flex h-7 w-7 items-center justify-center rounded-md text-slate-400 transition hover:bg-rose-50 hover:text-rose-600"
                                        >
                                            <Icon name="trash" className="h-3.5 w-3.5" />
                                        </button>
                                    </div>
                                </td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            </div>

            <Pagination links={users.links} />
        </AppLayout>
    );
}
