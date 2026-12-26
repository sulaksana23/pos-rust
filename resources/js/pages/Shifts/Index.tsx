import { Head, Link, useForm } from '@inertiajs/react';

import Icon from '../../components/Icon';
import Pagination from '../../components/Pagination';
import ShiftDifference from '../../components/ShiftDifference';
import AppLayout from '../../layouts/AppLayout';
import { parseNumber, rupiah } from '../../lib/format';
import type { Paginator } from '../../types';

type ShiftRow = {
    id: number;
    cashier: string;
    opened_at: string;
    closed_at: string | null;
    opening_cash: number;
    expected_cash: number;
    counted_cash: number;
    difference: number;
};

export default function Index({
    shifts,
    current,
}: {
    shifts: Paginator<ShiftRow>;
    current: { id: number; opened_at: string; opening_cash: number } | null;
}) {
    const form = useForm({ opening_cash: 0 });

    function open(event: React.FormEvent) {
        event.preventDefault();
        form.post('/shifts');
    }

    return (
        <AppLayout title="Shift Kasir">
            <Head title="Shift Kasir" />

            <h2 className="flex items-center gap-2 text-[15px] font-semibold tracking-tight text-slate-900">
                <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-cyan-50 text-cyan-600">
                    <Icon name="clock" className="h-4 w-4" />
                </span>
                Shift Kasir
            </h2>
            <p className="mt-0.5 text-xs text-slate-500">
                Hitung uang laci tiap kasir sendiri-sendiri, dari buka sampai tutup shift.
            </p>

            <div className="mt-3 rounded-xl border border-slate-200 bg-white p-3.5">
                {current ? (
                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <div>
                            <p className="text-[13px] font-semibold text-slate-800">Shift Anda sedang berjalan</p>
                            <p className="mt-0.5 text-xs text-slate-500">
                                Sejak {current.opened_at}, uang awal {rupiah(current.opening_cash)}
                            </p>
                        </div>
                        <Link
                            href={`/shifts/${current.id}`}
                            className="inline-flex h-9 items-center rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700"
                        >
                            Lihat dan tutup shift
                        </Link>
                    </div>
                ) : (
                    <form onSubmit={open} className="flex flex-wrap items-end gap-2">
                        <div className="w-full sm:w-56">
                            <label htmlFor="opening_cash" className="mb-1 block text-[11px] font-medium text-slate-600">
                                Uang awal di laci (Rp)
                            </label>
                            <input
                                id="opening_cash"
                                type="text"
                                inputMode="numeric"
                                value={form.data.opening_cash || ''}
                                placeholder="0"
                                onChange={(event) => form.setData('opening_cash', parseNumber(event.target.value))}
                                className="h-9 w-full rounded-lg border border-slate-200 bg-white px-2.5 text-xs text-slate-800 tabular-nums outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15"
                            />
                        </div>
                        <button
                            type="submit"
                            disabled={form.processing}
                            className="inline-flex h-9 items-center rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700 disabled:opacity-60"
                        >
                            Buka shift
                        </button>
                        {form.errors.opening_cash && (
                            <p className="w-full text-[11px] text-rose-600">{form.errors.opening_cash}</p>
                        )}
                    </form>
                )}
            </div>

            <ul className="mt-3 divide-y divide-slate-100 overflow-hidden rounded-xl border border-slate-200 bg-white">
                {shifts.data.map((shift) => (
                    <li key={shift.id}>
                        <Link
                            href={`/shifts/${shift.id}`}
                            className="flex flex-wrap items-center gap-x-4 gap-y-1.5 px-3.5 py-3 transition hover:bg-slate-50"
                        >
                            <span className="min-w-40 flex-1">
                                <span className="block text-[13px] font-medium text-slate-800">{shift.cashier}</span>
                                <span className="text-[11px] text-slate-500 tabular-nums">
                                    {shift.opened_at}
                                    {shift.closed_at && ` sampai ${shift.closed_at}`}
                                </span>
                            </span>
                            {shift.closed_at ? (
                                <>
                                    <span className="text-xs text-slate-600 tabular-nums">
                                        Dihitung {rupiah(shift.counted_cash)}
                                    </span>
                                    <ShiftDifference difference={shift.difference} />
                                </>
                            ) : (
                                <span className="rounded-full bg-cyan-50 px-2 py-0.5 text-[11px] font-semibold text-cyan-700">
                                    Berjalan
                                </span>
                            )}
                        </Link>
                    </li>
                ))}
                {shifts.data.length === 0 && (
                    <li className="px-4 py-10 text-center text-xs text-slate-400">
                        Belum ada shift. Isi uang awal lalu buka shift pertama.
                    </li>
                )}
            </ul>
            <Pagination links={shifts.links} />
        </AppLayout>
    );
}
