import { Head, useForm } from '@inertiajs/react';
import { useState } from 'react';

import Icon from '../../components/Icon';
import AppLayout from '../../layouts/AppLayout';

type Branch = {
    id: number;
    name: string;
    address: string | null;
    phone: string | null;
    timezone: string | null;
    printer_host: string | null;
    is_active: boolean;
    is_main: boolean;
    staff: number;
};
type Zone = { value: string; label: string };

const inputClass =
    'h-9 w-full rounded-lg border border-slate-200 bg-white px-2.5 text-xs text-slate-800 outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15';
const labelClass = 'mb-1 block text-[11px] font-medium text-slate-600';

export default function Index({ branches, timezones }: { branches: Branch[]; timezones: Zone[] }) {
    const [editing, setEditing] = useState<Branch | null>(null);

    return (
        <AppLayout title="Cabang">
            <Head title="Cabang" />

            <h2 className="flex items-center gap-2 text-[15px] font-semibold tracking-tight text-slate-900">
                <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-cyan-50 text-cyan-600">
                    <Icon name="grid" className="h-4 w-4" />
                </span>
                Cabang
            </h2>
            <p className="mt-0.5 max-w-2xl text-xs text-slate-500">
                Produk, harga, pelanggan, voucher, dan supplier dipakai bersama. Stok, penjualan, kas, dan meja dihitung
                per cabang. Pindah cabang lewat pilihan di atas halaman.
            </p>

            <div className="mt-3 grid items-start gap-3 lg:grid-cols-[minmax(0,1fr)_320px]">
                <ul className="divide-y divide-slate-100 overflow-hidden rounded-xl border border-slate-200 bg-white">
                    {branches.map((branch) => (
                        <li key={branch.id} className="flex flex-wrap items-center gap-x-3 gap-y-2 px-3.5 py-3">
                            <div className="min-w-40 flex-1">
                                <p className="text-[13px] font-medium text-slate-800">
                                    {branch.name}
                                    {!branch.is_active && (
                                        <span className="ml-2 text-[11px] font-normal text-slate-400">Nonaktif</span>
                                    )}
                                </p>
                                <p className="text-[11px] text-slate-500">
                                    {branch.address ?? 'Alamat ikut Pengaturan'}
                                </p>
                                <p className="text-[11px] text-slate-500">
                                    {timezones.find((zone) => zone.value === branch.timezone)?.label ??
                                        'Zona waktu ikut Pengaturan'}
                                    , {branch.staff} pengguna aktif
                                </p>
                            </div>
                            <button
                                type="button"
                                onClick={() => setEditing(branch)}
                                className="h-8 rounded-lg border border-slate-200 px-2.5 text-[11px] font-semibold text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                            >
                                Ubah
                            </button>
                        </li>
                    ))}
                </ul>

                <BranchForm
                    key={editing?.id ?? 'new'}
                    branch={editing}
                    timezones={timezones}
                    onDone={() => setEditing(null)}
                />
            </div>
        </AppLayout>
    );
}

function BranchForm({ branch, timezones, onDone }: { branch: Branch | null; timezones: Zone[]; onDone: () => void }) {
    const form = useForm({
        name: branch?.name ?? '',
        address: branch?.address ?? '',
        phone: branch?.phone ?? '',
        timezone: branch?.timezone ?? '',
        printer_host: branch?.printer_host ?? '',
        is_active: branch?.is_active ?? true,
    });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        form.transform((data) => ({
            ...data,
            address: data.address || null,
            phone: data.phone || null,
            timezone: data.timezone || null,
            printer_host: data.printer_host || null,
        }));
        const options = {
            preserveScroll: true,
            onSuccess: () => {
                form.reset();
                onDone();
            },
        };

        if (branch) form.put(`/branches/${branch.id}`, options);
        else form.post('/branches', options);
    }

    const texts = [
        { key: 'name', label: 'Nama cabang', required: true, max: 100 },
        { key: 'address', label: 'Alamat (kosong: ikut Pengaturan)', required: false, max: 255 },
        { key: 'phone', label: 'Telepon (kosong: ikut Pengaturan)', required: false, max: 30 },
        { key: 'printer_host', label: 'IP printer thermal (kosong: ikut Pengaturan)', required: false, max: 255 },
    ] as const;

    return (
        <form onSubmit={submit} className="space-y-3 rounded-xl border border-slate-200 bg-white p-3.5">
            <h3 className="text-[13px] font-semibold text-slate-800">
                {branch ? `Ubah ${branch.name}` : 'Tambah cabang'}
            </h3>
            {texts.map((field) => (
                <div key={field.key}>
                    <label htmlFor={`branch_${field.key}`} className={labelClass}>
                        {field.label}
                    </label>
                    <input
                        id={`branch_${field.key}`}
                        type="text"
                        required={field.required}
                        maxLength={field.max}
                        value={form.data[field.key]}
                        onChange={(event) => form.setData(field.key, event.target.value)}
                        className={inputClass}
                    />
                    {form.errors[field.key] && (
                        <p className="mt-1 text-[11px] text-rose-600">{form.errors[field.key]}</p>
                    )}
                </div>
            ))}
            <div>
                <label htmlFor="branch_timezone" className={labelClass}>
                    Zona waktu
                </label>
                <select
                    id="branch_timezone"
                    value={form.data.timezone}
                    onChange={(event) => form.setData('timezone', event.target.value)}
                    className={inputClass}
                >
                    <option value="">Ikut Pengaturan</option>
                    {timezones.map((zone) => (
                        <option key={zone.value} value={zone.value}>
                            {zone.label}
                        </option>
                    ))}
                </select>
            </div>
            {branch && !branch.is_main && (
                <label className="flex items-center gap-2 text-xs text-slate-700">
                    <input
                        type="checkbox"
                        checked={form.data.is_active}
                        onChange={(event) => form.setData('is_active', event.target.checked)}
                        className="h-4 w-4 rounded border-slate-300 text-cyan-600"
                    />
                    Cabang aktif
                </label>
            )}
            {form.errors.is_active && <p className="text-[11px] text-rose-600">{form.errors.is_active}</p>}
            <div className="flex gap-2">
                <button
                    type="submit"
                    disabled={form.processing}
                    className="h-9 flex-1 rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700 disabled:opacity-60"
                >
                    {branch ? 'Simpan cabang' : 'Tambah cabang'}
                </button>
                {branch && (
                    <button
                        type="button"
                        onClick={onDone}
                        className="h-9 rounded-lg border border-slate-200 px-3 text-xs font-semibold text-slate-600 transition hover:bg-slate-50"
                    >
                        Batal
                    </button>
                )}
            </div>
        </form>
    );
}
