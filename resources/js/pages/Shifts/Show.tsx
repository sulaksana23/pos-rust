import { Head, Link, useForm } from '@inertiajs/react';

import Icon from '../../components/Icon';
import ShiftDifference from '../../components/ShiftDifference';
import AppLayout from '../../layouts/AppLayout';
import { parseNumber, rupiah } from '../../lib/format';

type ShiftDetail = {
    id: number;
    cashier: string;
    opened_at: string;
    closed_at: string | null;
    opening_cash: number;
    counted_cash: number;
    difference: number;
    note: string | null;
    movements: { id: number; direction: 'in' | 'out'; amount: number; note: string; created_at: string }[];
    totals: {
        cash_sales: number;
        cash_debt_payments: number;
        cash_refunds: number;
        cash_expenses: number;
        cash_in: number;
        cash_out: number;
        expected_cash: number;
    };
};

const inputClass =
    'h-9 w-full rounded-lg border border-slate-200 bg-white px-2.5 text-xs text-slate-800 outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15';
const labelClass = 'mb-1 block text-[11px] font-medium text-slate-600';
const panelClass = 'rounded-xl border border-slate-200 bg-white p-3.5';

export default function Show({ shift }: { shift: ShiftDetail }) {
    const { totals } = shift;
    const lines: [string, number][] = [
        ['Uang awal', shift.opening_cash],
        ['Penjualan tunai', totals.cash_sales],
        ['Kasbon dibayar tunai', totals.cash_debt_payments],
        ['Uang masuk laci', totals.cash_in],
        ['Retur tunai', -totals.cash_refunds],
        ['Beban dan supplier tunai', -totals.cash_expenses],
        ['Uang keluar laci', -totals.cash_out],
    ];

    return (
        <AppLayout title="Shift Kasir">
            <Head title={`Shift ${shift.cashier}`} />

            <div className="flex items-center gap-2">
                <Link
                    href="/shifts"
                    aria-label="Kembali ke daftar shift"
                    className="flex h-8 w-8 items-center justify-center rounded-lg border border-slate-200 bg-white text-slate-500 transition hover:text-cyan-600"
                >
                    <Icon name="arrow-left" className="h-4 w-4" />
                </Link>
                <div>
                    <h2 className="text-[15px] font-semibold tracking-tight text-slate-900">Shift {shift.cashier}</h2>
                    <p className="text-[11px] text-slate-500 tabular-nums">
                        {shift.opened_at} {shift.closed_at ? `sampai ${shift.closed_at}` : 'sampai sekarang'}
                    </p>
                </div>
            </div>

            <div className="mt-3 grid items-start gap-3 lg:grid-cols-[minmax(0,1fr)_340px]">
                <div className="space-y-3">
                    <div className={panelClass}>
                        <h3 className="text-[13px] font-semibold text-slate-800">Isi laci</h3>
                        <dl className="mt-2 space-y-1.5 text-xs">
                            {lines.map(([label, amount]) => (
                                <div key={label} className="flex justify-between">
                                    <dt className="text-slate-500">{label}</dt>
                                    <dd className="font-medium text-slate-800 tabular-nums">
                                        {amount < 0 ? `- ${rupiah(-amount)}` : rupiah(Math.abs(amount))}
                                    </dd>
                                </div>
                            ))}
                            <div className="flex justify-between border-t border-slate-200 pt-2 text-[13px]">
                                <dt className="font-semibold text-slate-800">Seharusnya ada</dt>
                                <dd className="font-semibold text-slate-900 tabular-nums">
                                    {rupiah(totals.expected_cash)}
                                </dd>
                            </div>
                        </dl>
                    </div>

                    <div className={panelClass}>
                        <h3 className="text-[13px] font-semibold text-slate-800">Uang masuk dan keluar</h3>
                        <ul className="mt-2 divide-y divide-slate-100 text-xs">
                            {shift.movements.map((movement) => (
                                <li key={movement.id} className="flex justify-between gap-3 py-2">
                                    <span className="min-w-0">
                                        <span className="block truncate font-medium text-slate-700">
                                            {movement.note}
                                        </span>
                                        <span className="text-[11px] text-slate-400 tabular-nums">
                                            {movement.created_at}
                                        </span>
                                    </span>
                                    <span
                                        className={`font-semibold whitespace-nowrap tabular-nums ${movement.direction === 'in' ? 'text-emerald-700' : 'text-rose-700'}`}
                                    >
                                        {movement.direction === 'in' ? '+' : '-'} {rupiah(movement.amount)}
                                    </span>
                                </li>
                            ))}
                            {shift.movements.length === 0 && (
                                <li className="py-3 text-slate-400">Belum ada catatan.</li>
                            )}
                        </ul>
                        {!shift.closed_at && <MovementForm shiftId={shift.id} />}
                    </div>
                </div>

                {shift.closed_at ? (
                    <div className={panelClass}>
                        <h3 className="text-[13px] font-semibold text-slate-800">Hasil hitung</h3>
                        <p className="mt-2 text-lg font-semibold text-slate-900 tabular-nums">
                            {rupiah(shift.counted_cash)}
                        </p>
                        <div className="mt-1.5">
                            <ShiftDifference difference={shift.difference} />
                        </div>
                        {shift.note && <p className="mt-3 text-xs text-slate-600">{shift.note}</p>}
                    </div>
                ) : (
                    <CloseForm shiftId={shift.id} expected={totals.expected_cash} />
                )}
            </div>
        </AppLayout>
    );
}

function MovementForm({ shiftId }: { shiftId: number }) {
    const { data, setData, post, processing, errors, reset } = useForm({ direction: 'out', amount: 0, note: '' });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        post(`/shifts/${shiftId}/movements`, { preserveScroll: true, onSuccess: () => reset() });
    }

    return (
        <form onSubmit={submit} className="mt-2 border-t border-slate-100 pt-3">
            <div className="grid gap-2 sm:grid-cols-[110px_130px_1fr_auto]">
                <select
                    aria-label="Jenis"
                    value={data.direction}
                    onChange={(event) => setData('direction', event.target.value)}
                    className={inputClass}
                >
                    <option value="out">Keluar</option>
                    <option value="in">Masuk</option>
                </select>
                <input
                    type="text"
                    inputMode="numeric"
                    aria-label="Jumlah uang"
                    placeholder="Jumlah (Rp)"
                    value={data.amount || ''}
                    onChange={(event) => setData('amount', parseNumber(event.target.value))}
                    className={`${inputClass} tabular-nums`}
                />
                <input
                    type="text"
                    aria-label="Keterangan"
                    placeholder="Untuk apa? mis. setor ke pemilik"
                    maxLength={255}
                    required
                    value={data.note}
                    onChange={(event) => setData('note', event.target.value)}
                    className={inputClass}
                />
                <button
                    type="submit"
                    disabled={processing || data.amount < 1}
                    className="h-9 rounded-lg border border-slate-200 px-3 text-xs font-semibold text-slate-700 transition hover:border-cyan-300 hover:text-cyan-700 disabled:opacity-40"
                >
                    Catat
                </button>
            </div>
            {Object.values(errors).map((message) => (
                <p key={message} className="mt-1 text-[11px] text-rose-600">
                    {message}
                </p>
            ))}
            <p className="mt-2 text-[11px] text-slate-500">
                Catat juga retur atau beban yang diinput admin tetapi uangnya diambil dari laci ini.
            </p>
        </form>
    );
}

function CloseForm({ shiftId, expected }: { shiftId: number; expected: number }) {
    const form = useForm({ counted_cash: '', note: '' });
    const counted = parseNumber(form.data.counted_cash);

    function submit(event: React.FormEvent) {
        event.preventDefault();
        if (!window.confirm('Tutup shift ini? Angkanya tidak bisa diubah lagi.')) return;
        form.transform((data) => ({ counted_cash: parseNumber(data.counted_cash), note: data.note || null }));
        form.post(`/shifts/${shiftId}/close`);
    }

    return (
        <form onSubmit={submit} className={`${panelClass} space-y-3`}>
            <h3 className="text-[13px] font-semibold text-slate-800">Tutup shift</h3>
            <div>
                <label htmlFor="counted_cash" className={labelClass}>
                    Uang yang dihitung di laci (Rp)
                </label>
                <input
                    id="counted_cash"
                    type="text"
                    inputMode="numeric"
                    required
                    value={form.data.counted_cash}
                    onChange={(event) => form.setData('counted_cash', event.target.value.replace(/\D/g, ''))}
                    className={`${inputClass} tabular-nums`}
                />
                {Object.values(form.errors).map((message) => (
                    <p key={message} className="mt-1 text-[11px] text-rose-600">
                        {message}
                    </p>
                ))}
            </div>
            {form.data.counted_cash !== '' && <ShiftDifference difference={counted - expected} />}
            <div>
                <label htmlFor="shift_note" className={labelClass}>
                    Catatan
                </label>
                <input
                    id="shift_note"
                    type="text"
                    maxLength={255}
                    value={form.data.note}
                    onChange={(event) => form.setData('note', event.target.value)}
                    className={inputClass}
                />
            </div>
            <button
                type="submit"
                disabled={form.processing}
                className="h-9 w-full rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700 disabled:opacity-60"
            >
                Tutup shift
            </button>
        </form>
    );
}
