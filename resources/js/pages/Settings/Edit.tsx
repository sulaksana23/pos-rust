import { Head, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import Icon from '../../components/Icon';
import AppLayout from '../../layouts/AppLayout';
import type { SharedProps } from '../../types';

type Settings = {
    store_name: string;
    store_address: string;
    store_phone: string;
    receipt_footer: string;
    timezone: string;
    require_shift: boolean;
    default_tax_rate: string;
    loyalty_earn_per: number;
    loyalty_point_value: number;
    printer_enabled: boolean;
    printer_host: string;
    printer_port: number;
    printer_paper_width: string;
    printer_auto_kitchen: boolean;
};

export default function Edit({
    settings,
    timezones,
}: {
    settings: Settings;
    timezones: { value: string; label: string }[];
}) {
    const { version } = usePage<SharedProps>().props;
    const [form, setForm] = useState({
        store_name: settings.store_name,
        store_address: settings.store_address,
        store_phone: settings.store_phone,
        receipt_footer: settings.receipt_footer,
        timezone: settings.timezone,
        require_shift: settings.require_shift,
        default_tax_rate: settings.default_tax_rate,
        loyalty_earn_per: String(settings.loyalty_earn_per),
        loyalty_point_value: String(settings.loyalty_point_value),
        printer_enabled: settings.printer_enabled,
        printer_host: settings.printer_host,
        printer_port: String(settings.printer_port),
        printer_paper_width: settings.printer_paper_width,
        printer_auto_kitchen: settings.printer_auto_kitchen,
    });
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [processing, setProcessing] = useState(false);

    const inputClass =
        'h-9 w-full rounded-lg border border-slate-200 bg-white px-2.5 text-xs text-slate-800 outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15';
    const labelClass = 'mb-1 block text-[11px] font-medium text-slate-600';

    function submit(event: React.FormEvent) {
        event.preventDefault();
        setProcessing(true);
        router.put(
            '/settings',
            {
                ...form,
                loyalty_earn_per: Number(form.loyalty_earn_per) || 0,
                loyalty_point_value: Number(form.loyalty_point_value) || 0,
                printer_port: Number(form.printer_port) || 9100,
            },
            {
                preserveScroll: true,
                onError: (bag: Record<string, string>) => setErrors(bag),
                onSuccess: () => setErrors({}),
                onFinish: () => setProcessing(false),
            },
        );
    }

    return (
        <AppLayout title="Pengaturan Toko">
            <Head title="Pengaturan Toko" />

            <div className="flex flex-wrap items-center justify-between gap-2.5">
                <div>
                    <h2 className="flex items-center gap-2 text-[15px] font-semibold tracking-tight text-slate-900">
                        <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-cyan-50 text-cyan-600">
                            <Icon name="lock" className="h-4 w-4" />
                        </span>
                        Pengaturan Toko
                    </h2>
                    <p className="mt-0.5 text-xs text-slate-500">
                        Identitas toko, zona waktu, pajak, poin member, dan printer thermal. Cabang bisa punya alamat,
                        zona waktu, dan printer sendiri di menu Cabang.
                    </p>
                </div>
            </div>

            <form onSubmit={submit} className="mt-3 grid gap-3 lg:grid-cols-2">
                <div className="rounded-xl border border-slate-200 bg-white p-3">
                    <h3 className="text-[13px] font-semibold text-slate-800">Toko</h3>
                    <div className="mt-2 space-y-2">
                        <div>
                            <label htmlFor="store_name" className={labelClass}>
                                Nama toko
                            </label>
                            <input
                                id="store_name"
                                type="text"
                                value={form.store_name}
                                onChange={(event) => setForm({ ...form, store_name: event.target.value })}
                                className={inputClass}
                                required
                            />
                            {errors.store_name && <p className="mt-1 text-[11px] text-rose-600">{errors.store_name}</p>}
                        </div>
                        <div>
                            <label htmlFor="store_address" className={labelClass}>
                                Alamat
                            </label>
                            <textarea
                                id="store_address"
                                value={form.store_address}
                                onChange={(event) => setForm({ ...form, store_address: event.target.value })}
                                className={`${inputClass} h-16 py-2`}
                            />
                            {errors.store_address && (
                                <p className="mt-1 text-[11px] text-rose-600">{errors.store_address}</p>
                            )}
                        </div>
                        <div>
                            <label htmlFor="store_phone" className={labelClass}>
                                Telepon
                            </label>
                            <input
                                id="store_phone"
                                type="text"
                                value={form.store_phone}
                                onChange={(event) => setForm({ ...form, store_phone: event.target.value })}
                                className={inputClass}
                            />
                            {errors.store_phone && (
                                <p className="mt-1 text-[11px] text-rose-600">{errors.store_phone}</p>
                            )}
                        </div>
                        <div>
                            <label htmlFor="receipt_footer" className={labelClass}>
                                Kalimat penutup struk
                            </label>
                            <input
                                id="receipt_footer"
                                type="text"
                                value={form.receipt_footer}
                                onChange={(event) => setForm({ ...form, receipt_footer: event.target.value })}
                                className={inputClass}
                            />
                            {errors.receipt_footer && (
                                <p className="mt-1 text-[11px] text-rose-600">{errors.receipt_footer}</p>
                            )}
                        </div>
                        <div>
                            <label htmlFor="timezone" className={labelClass}>
                                Zona waktu
                            </label>
                            <select
                                id="timezone"
                                value={form.timezone}
                                onChange={(event) => setForm({ ...form, timezone: event.target.value })}
                                className={inputClass}
                            >
                                {timezones.map((zone) => (
                                    <option key={zone.value} value={zone.value}>
                                        {zone.label}
                                    </option>
                                ))}
                            </select>
                            <p className="mt-1 text-[11px] text-slate-400">
                                Menentukan jam di struk serta pergantian hari pada laporan dan tutup kasir.
                            </p>
                            {errors.timezone && <p className="mt-1 text-[11px] text-rose-600">{errors.timezone}</p>}
                        </div>
                        <label className="flex items-center gap-2 text-xs text-slate-700">
                            <input
                                type="checkbox"
                                checked={form.require_shift}
                                onChange={(event) => setForm({ ...form, require_shift: event.target.checked })}
                                className="h-4 w-4 rounded border-slate-300 text-cyan-600"
                            />
                            Kasir wajib buka shift sebelum mencatat penjualan
                        </label>
                    </div>
                </div>

                <div className="space-y-3">
                    <div className="rounded-xl border border-slate-200 bg-white p-3">
                        <h3 className="text-[13px] font-semibold text-slate-800">Pajak & Poin</h3>
                        <div className="mt-2 grid gap-2 sm:grid-cols-3">
                            <div>
                                <label htmlFor="default_tax_rate" className={labelClass}>
                                    PPN bawaan (%)
                                </label>
                                <input
                                    id="default_tax_rate"
                                    type="text"
                                    inputMode="decimal"
                                    value={form.default_tax_rate}
                                    onChange={(event) => setForm({ ...form, default_tax_rate: event.target.value })}
                                    className={`${inputClass} tabular-nums`}
                                    required
                                />
                                {errors.default_tax_rate && (
                                    <p className="mt-1 text-[11px] text-rose-600">{errors.default_tax_rate}</p>
                                )}
                            </div>
                            <div>
                                <label htmlFor="loyalty_earn_per" className={labelClass}>
                                    Belanja per 1 poin (Rp)
                                </label>
                                <input
                                    id="loyalty_earn_per"
                                    type="number"
                                    min={0}
                                    value={form.loyalty_earn_per}
                                    onChange={(event) => setForm({ ...form, loyalty_earn_per: event.target.value })}
                                    className={`${inputClass} tabular-nums`}
                                />
                                {errors.loyalty_earn_per && (
                                    <p className="mt-1 text-[11px] text-rose-600">{errors.loyalty_earn_per}</p>
                                )}
                            </div>
                            <div>
                                <label htmlFor="loyalty_point_value" className={labelClass}>
                                    Nilai 1 poin (Rp)
                                </label>
                                <input
                                    id="loyalty_point_value"
                                    type="number"
                                    min={0}
                                    value={form.loyalty_point_value}
                                    onChange={(event) => setForm({ ...form, loyalty_point_value: event.target.value })}
                                    className={`${inputClass} tabular-nums`}
                                />
                                {errors.loyalty_point_value && (
                                    <p className="mt-1 text-[11px] text-rose-600">{errors.loyalty_point_value}</p>
                                )}
                            </div>
                        </div>
                        <p className="mt-1 text-[11px] text-slate-400">
                            Isi 0 untuk menonaktifkan perolehan atau penukaran poin.
                        </p>
                    </div>

                    <div className="rounded-xl border border-slate-200 bg-white p-3">
                        <h3 className="flex items-center gap-1.5 text-[13px] font-semibold text-slate-800">
                            <Icon name="printer" className="h-4 w-4 text-slate-400" /> Printer Thermal
                        </h3>
                        <label className="mt-2 flex items-center gap-2 text-xs text-slate-700">
                            <input
                                type="checkbox"
                                checked={form.printer_enabled}
                                onChange={(event) => setForm({ ...form, printer_enabled: event.target.checked })}
                                className="h-4 w-4 rounded border-slate-300 text-cyan-600"
                            />
                            Aktifkan cetak langsung ke printer thermal (ESC/POS jaringan)
                        </label>

                        <div className="mt-2 grid gap-2 sm:grid-cols-3">
                            <div className="sm:col-span-2">
                                <label htmlFor="printer_host" className={labelClass}>
                                    IP / host printer
                                </label>
                                <input
                                    id="printer_host"
                                    type="text"
                                    value={form.printer_host}
                                    onChange={(event) => setForm({ ...form, printer_host: event.target.value })}
                                    className={inputClass}
                                    placeholder="mis. 192.168.1.100"
                                />
                                {errors.printer_host && (
                                    <p className="mt-1 text-[11px] text-rose-600">{errors.printer_host}</p>
                                )}
                            </div>
                            <div>
                                <label htmlFor="printer_port" className={labelClass}>
                                    Port
                                </label>
                                <input
                                    id="printer_port"
                                    type="number"
                                    min={1}
                                    max={65535}
                                    value={form.printer_port}
                                    onChange={(event) => setForm({ ...form, printer_port: event.target.value })}
                                    className={`${inputClass} tabular-nums`}
                                />
                                {errors.printer_port && (
                                    <p className="mt-1 text-[11px] text-rose-600">{errors.printer_port}</p>
                                )}
                            </div>
                        </div>

                        <div className="mt-2 grid gap-2 sm:grid-cols-2">
                            <div>
                                <label htmlFor="printer_paper_width" className={labelClass}>
                                    Lebar kertas
                                </label>
                                <select
                                    id="printer_paper_width"
                                    value={form.printer_paper_width}
                                    onChange={(event) => setForm({ ...form, printer_paper_width: event.target.value })}
                                    className={inputClass}
                                >
                                    <option value="80">80 mm (48 karakter)</option>
                                    <option value="58">58 mm (32 karakter)</option>
                                </select>
                                {errors.printer_paper_width && (
                                    <p className="mt-1 text-[11px] text-rose-600">{errors.printer_paper_width}</p>
                                )}
                            </div>
                            <label className="flex items-end gap-2 pb-2 text-xs text-slate-700">
                                <input
                                    type="checkbox"
                                    checked={form.printer_auto_kitchen}
                                    onChange={(event) =>
                                        setForm({ ...form, printer_auto_kitchen: event.target.checked })
                                    }
                                    className="h-4 w-4 rounded border-slate-300 text-cyan-600"
                                />
                                Cetak tiket dapur otomatis
                            </label>
                        </div>
                    </div>
                </div>

                <div className="flex items-center justify-between gap-3 lg:col-span-2">
                    <button
                        type="submit"
                        disabled={processing}
                        className="inline-flex h-9 items-center gap-1.5 rounded-lg bg-cyan-600 px-4 text-xs font-semibold text-white transition hover:bg-cyan-700 disabled:opacity-60"
                    >
                        <Icon name="check" className="h-3.5 w-3.5" /> Simpan Pengaturan
                    </button>
                    <span className="text-[11px] tabular-nums text-slate-400">POS versi {version}</span>
                </div>
            </form>
        </AppLayout>
    );
}
