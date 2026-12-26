import { Head, Link, router } from '@inertiajs/react';
import { useState } from 'react';

import Icon from '../../components/Icon';
import AppLayout from '../../layouts/AppLayout';

type RoleOption = { value: string; label: string };
type EditableUser = { id: number; name: string; email: string; role: string; active: boolean; branch_id: number };

export default function Edit({
    user,
    roles,
    branches,
}: {
    user: EditableUser;
    roles: RoleOption[];
    branches: { id: number; name: string }[];
}) {
    const [form, setForm] = useState({
        name: user.name,
        email: user.email,
        password: '',
        password_confirmation: '',
        role: user.role,
        active: user.active,
        branch_id: user.branch_id,
    });
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [processing, setProcessing] = useState(false);

    const inputClass =
        'h-9 w-full rounded-lg border border-slate-200 bg-white px-2.5 text-xs text-slate-800 outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15';
    const labelClass = 'mb-1 block text-[11px] font-medium text-slate-600';

    function submit(event: React.FormEvent) {
        event.preventDefault();
        setProcessing(true);

        const base = {
            name: form.name,
            email: form.email,
            role: form.role,
            active: form.active,
            branch_id: form.branch_id,
        };
        const payload =
            form.password !== ''
                ? { ...base, password: form.password, password_confirmation: form.password_confirmation }
                : base;

        router.put(`/users/${user.id}`, payload, {
            onError: (bag: Record<string, string>) => setErrors(bag),
            onFinish: () => setProcessing(false),
        });
    }

    return (
        <AppLayout title="Ubah Pengguna">
            <Head title="Ubah Pengguna" />

            <div className="flex items-center gap-2">
                <Link
                    href="/users"
                    className="flex h-8 w-8 items-center justify-center rounded-lg border border-slate-200 bg-white text-slate-500 transition hover:text-cyan-600"
                >
                    <Icon name="arrow-left" className="h-4 w-4" />
                </Link>
                <h2 className="text-[15px] font-semibold tracking-tight text-slate-900">Ubah Pengguna</h2>
            </div>

            <form onSubmit={submit} className="mt-3 max-w-md rounded-xl border border-slate-200 bg-white p-3">
                <div className="space-y-2">
                    <div>
                        <label htmlFor="name" className={labelClass}>
                            Nama
                        </label>
                        <input
                            id="name"
                            type="text"
                            value={form.name}
                            onChange={(event) => setForm({ ...form, name: event.target.value })}
                            className={inputClass}
                            required
                        />
                        {errors.name && <p className="mt-1 text-[11px] text-rose-600">{errors.name}</p>}
                    </div>
                    <div>
                        <label htmlFor="email" className={labelClass}>
                            Email
                        </label>
                        <input
                            id="email"
                            type="email"
                            value={form.email}
                            onChange={(event) => setForm({ ...form, email: event.target.value.toLowerCase() })}
                            className={inputClass}
                            required
                        />
                        {errors.email && <p className="mt-1 text-[11px] text-rose-600">{errors.email}</p>}
                    </div>
                    <div className="grid gap-2 sm:grid-cols-2">
                        <div>
                            <label htmlFor="password" className={labelClass}>
                                Kata sandi baru
                            </label>
                            <input
                                id="password"
                                type="password"
                                value={form.password}
                                onChange={(event) => setForm({ ...form, password: event.target.value })}
                                className={inputClass}
                                placeholder="Kosongkan jika tetap"
                            />
                            {errors.password && <p className="mt-1 text-[11px] text-rose-600">{errors.password}</p>}
                        </div>
                        <div>
                            <label htmlFor="password_confirmation" className={labelClass}>
                                Ulangi kata sandi
                            </label>
                            <input
                                id="password_confirmation"
                                type="password"
                                value={form.password_confirmation}
                                onChange={(event) => setForm({ ...form, password_confirmation: event.target.value })}
                                className={inputClass}
                            />
                        </div>
                    </div>
                    <div>
                        <label htmlFor="role" className={labelClass}>
                            Peran
                        </label>
                        <select
                            id="role"
                            value={form.role}
                            onChange={(event) => setForm({ ...form, role: event.target.value })}
                            className={inputClass}
                        >
                            {roles.map((option) => (
                                <option key={option.value} value={option.value}>
                                    {option.label}
                                </option>
                            ))}
                        </select>
                        {errors.role && <p className="mt-1 text-[11px] text-rose-600">{errors.role}</p>}
                    </div>
                    {branches.length > 1 && (
                        <div>
                            <label htmlFor="branch_id" className={labelClass}>
                                Cabang
                            </label>
                            <select
                                id="branch_id"
                                value={form.branch_id}
                                onChange={(event) => setForm({ ...form, branch_id: Number(event.target.value) })}
                                className={inputClass}
                            >
                                {branches.map((option) => (
                                    <option key={option.id} value={option.id}>
                                        {option.name}
                                    </option>
                                ))}
                            </select>
                            <p className="mt-1 text-[11px] text-slate-500">
                                Kasir hanya bekerja di cabang ini. Admin bisa pindah kapan saja.
                            </p>
                            {errors.branch_id && <p className="mt-1 text-[11px] text-rose-600">{errors.branch_id}</p>}
                        </div>
                    )}
                    <label className="flex items-center gap-2 text-xs text-slate-700">
                        <input
                            type="checkbox"
                            checked={form.active}
                            onChange={(event) => setForm({ ...form, active: event.target.checked })}
                            className="h-4 w-4 rounded border-slate-300 text-cyan-600"
                        />
                        Akun aktif (bisa masuk)
                    </label>
                </div>

                <button
                    type="submit"
                    disabled={processing}
                    className="mt-3 inline-flex h-9 w-full items-center justify-center gap-1.5 rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700 disabled:opacity-60"
                >
                    <Icon name="check" className="h-3.5 w-3.5" /> Simpan Perubahan
                </button>
            </form>
        </AppLayout>
    );
}
