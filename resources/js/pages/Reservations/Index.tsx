import { Head, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import Icon from '../../components/Icon';
import AppLayout from '../../layouts/AppLayout';
import type { SharedProps } from '../../types';

type TableOption = { id: number; number: string; capacity: number | null; label: string };
type Reservation = {
    id: number;
    dining_table_id: number | null;
    table_number: string;
    customer_name: string;
    customer_phone: string | null;
    party_size: number;
    reserved_date: string;
    reserved_time: string;
    note: string | null;
    status: 'booked' | 'seated' | 'done' | 'cancelled';
    status_label: string;
};
type Summary = { total: number; booked: number; seated: number; done: number; cancelled: number; guests: number };

const input =
    'h-8 w-full rounded-md border border-slate-200 bg-white px-2 text-[12px] text-slate-700 outline-none focus:border-cyan-500';

const statusTone: Record<Reservation['status'], string> = {
    booked: 'bg-amber-50 text-amber-700 border-amber-200',
    seated: 'bg-cyan-50 text-cyan-700 border-cyan-200',
    done: 'bg-emerald-50 text-emerald-700 border-emerald-200',
    cancelled: 'bg-slate-100 text-slate-500 border-slate-200',
};

export default function Index({
    date,
    status,
    statuses,
    reservations,
    summary,
    tables,
}: {
    date: string;
    status: string | null;
    statuses: { value: string; label: string }[];
    reservations: Reservation[];
    summary: Summary;
    tables: TableOption[];
}) {
    const page = usePage<SharedProps & { errors?: Record<string, string> }>();
    const errors = page.props.errors ?? {};
    const errorMessages = Object.values(errors);
    const { today } = page.props;

    const [dateFilter, setDateFilter] = useState(date);
    const [statusFilter, setStatusFilter] = useState(status ?? '');
    const [tableId, setTableId] = useState(tables[0]?.id ? String(tables[0].id) : '');
    const [customerName, setCustomerName] = useState('');
    const [customerPhone, setCustomerPhone] = useState('');
    const [partySize, setPartySize] = useState('2');
    const [reservedDate, setReservedDate] = useState(date);
    const [reservedTime, setReservedTime] = useState('18:00');
    const [note, setNote] = useState('');
    const [editing, setEditing] = useState<Reservation | null>(null);

    function applyFilter(nextDate: string, nextStatus: string) {
        router.get('/reservations', { date: nextDate, status: nextStatus || undefined }, { preserveState: true });
    }

    function book(event: React.FormEvent) {
        event.preventDefault();
        router.post(
            '/reservations',
            {
                dining_table_id: Number(tableId),
                customer_name: customerName,
                customer_phone: customerPhone === '' ? null : customerPhone,
                party_size: Number(partySize),
                reserved_date: reservedDate,
                reserved_time: reservedTime,
                note: note === '' ? null : note,
            },
            {
                preserveScroll: true,
                onSuccess: () => {
                    setCustomerName('');
                    setCustomerPhone('');
                    setNote('');
                },
            },
        );
    }

    function act(reservation: Reservation, action: 'seat' | 'complete' | 'cancel') {
        router.post(`/reservations/${reservation.id}/${action}`, {}, { preserveScroll: true });
    }

    function saveEdit(event: React.FormEvent) {
        event.preventDefault();
        if (!editing) return;
        router.put(
            `/reservations/${editing.id}`,
            {
                dining_table_id: editing.dining_table_id,
                customer_name: editing.customer_name,
                customer_phone: editing.customer_phone,
                party_size: editing.party_size,
                reserved_date: editing.reserved_date,
                reserved_time: editing.reserved_time,
                note: editing.note,
            },
            { preserveScroll: true, onSuccess: () => setEditing(null) },
        );
    }

    const chips = [
        { label: `Total ${summary.total}`, tone: 'bg-slate-100 text-slate-600' },
        { label: `Dipesan ${summary.booked}`, tone: 'bg-amber-50 text-amber-700' },
        { label: `Duduk ${summary.seated}`, tone: 'bg-cyan-50 text-cyan-700' },
        { label: `Selesai ${summary.done}`, tone: 'bg-emerald-50 text-emerald-700' },
        { label: `Batal ${summary.cancelled}`, tone: 'bg-slate-100 text-slate-500' },
        { label: `${summary.guests} tamu`, tone: 'bg-indigo-50 text-indigo-700' },
    ];

    return (
        <AppLayout title="Reservasi">
            <Head title="Reservasi" />

            <div className="flex flex-wrap items-center justify-between gap-2.5">
                <div>
                    <h2 className="flex items-center gap-2 text-[15px] font-semibold tracking-tight text-slate-900">
                        <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-cyan-50 text-cyan-600">
                            <Icon name="calendar" className="h-4 w-4" />
                        </span>
                        Reservasi Meja
                    </h2>
                    <p className="mt-0.5 text-xs text-slate-500">
                        Catat booking tamu, lalu dudukkan langsung ke layar kasir.
                    </p>
                </div>

                <div className="flex flex-wrap items-center gap-1.5">
                    <input
                        type="date"
                        value={dateFilter}
                        onChange={(e) => {
                            setDateFilter(e.target.value);
                            applyFilter(e.target.value, statusFilter);
                        }}
                        className="h-8 rounded-md border border-slate-200 bg-white px-2 text-xs text-slate-700"
                    />
                    <select
                        value={statusFilter}
                        onChange={(e) => {
                            setStatusFilter(e.target.value);
                            applyFilter(dateFilter, e.target.value);
                        }}
                        className="h-8 rounded-md border border-slate-200 bg-white px-2 text-xs text-slate-700"
                    >
                        <option value="">Semua status</option>
                        {statuses.map((option) => (
                            <option key={option.value} value={option.value}>
                                {option.label}
                            </option>
                        ))}
                    </select>
                    <button
                        type="button"
                        onClick={() => {
                            setDateFilter(today);
                            applyFilter(today, statusFilter);
                        }}
                        className="h-8 rounded-md border border-slate-200 bg-white px-2.5 text-xs font-semibold text-slate-600 hover:border-cyan-300"
                    >
                        Hari ini
                    </button>
                </div>
            </div>

            <div className="mt-3 flex flex-wrap gap-1.5">
                {chips.map((chip) => (
                    <span
                        key={chip.label}
                        className={`rounded-full px-2.5 py-1 text-[11px] font-semibold ${chip.tone}`}
                    >
                        {chip.label}
                    </span>
                ))}
            </div>

            {errorMessages.length > 0 && (
                <ul className="mt-3 space-y-0.5 rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-[11px] font-medium text-rose-700">
                    {errorMessages.map((message) => (
                        <li key={message}>{message}</li>
                    ))}
                </ul>
            )}

            {tables.length > 0 && (
                <form onSubmit={book} className="mt-3 rounded-xl border border-slate-200 bg-white p-3">
                    <h3 className="text-xs font-semibold text-slate-700">Catat reservasi baru</h3>
                    <div className="mt-2 grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
                        <select value={tableId} onChange={(e) => setTableId(e.target.value)} className={input} required>
                            {tables.map((table) => (
                                <option key={table.id} value={table.id}>
                                    {table.label}
                                    {table.capacity ? ` (${table.capacity})` : ''}
                                </option>
                            ))}
                        </select>
                        <input
                            value={customerName}
                            onChange={(e) => setCustomerName(e.target.value)}
                            placeholder="Nama tamu"
                            maxLength={100}
                            required
                            className={input}
                        />
                        <input
                            value={customerPhone}
                            onChange={(e) => setCustomerPhone(e.target.value)}
                            placeholder="No. HP (opsional)"
                            maxLength={30}
                            className={input}
                        />
                        <input
                            type="number"
                            min={1}
                            max={100}
                            value={partySize}
                            onChange={(e) => setPartySize(e.target.value)}
                            placeholder="Jumlah orang"
                            required
                            className={input}
                        />
                        <input
                            type="date"
                            value={reservedDate}
                            onChange={(e) => setReservedDate(e.target.value)}
                            required
                            className={input}
                        />
                        <input
                            type="time"
                            value={reservedTime}
                            onChange={(e) => setReservedTime(e.target.value)}
                            required
                            className={input}
                        />
                        <input
                            value={note}
                            onChange={(e) => setNote(e.target.value)}
                            placeholder="Catatan (opsional)"
                            maxLength={255}
                            className={`${input} lg:col-span-2`}
                        />
                    </div>
                    <button
                        type="submit"
                        className="mt-2.5 inline-flex h-8 items-center gap-1.5 rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white hover:bg-cyan-700"
                    >
                        <Icon name="plus" className="h-3.5 w-3.5" /> Simpan Reservasi
                    </button>
                </form>
            )}

            <div className="mt-3 space-y-2">
                {reservations.length === 0 ? (
                    <p className="rounded-xl border border-dashed border-slate-200 bg-white p-6 text-center text-xs text-slate-500">
                        Tidak ada reservasi untuk tanggal ini.
                    </p>
                ) : (
                    reservations.map((reservation) => (
                        <div key={reservation.id} className="rounded-xl border border-slate-200 bg-white p-3">
                            <div className="flex flex-wrap items-start justify-between gap-2">
                                <div className="min-w-0">
                                    <p className="flex items-center gap-2 text-sm font-semibold text-slate-900">
                                        <span className="tabular-nums">{reservation.reserved_time}</span>
                                        <span>{reservation.customer_name}</span>
                                        <span className="rounded-full border px-2 py-0.5 text-[10px] font-semibold">
                                            <span
                                                className={`inline-block rounded-full border px-1.5 py-0.5 ${statusTone[reservation.status]}`}
                                            >
                                                {reservation.status_label}
                                            </span>
                                        </span>
                                    </p>
                                    <p className="mt-0.5 text-[11px] text-slate-500">
                                        Meja {reservation.table_number} · {reservation.party_size} orang
                                        {reservation.customer_phone ? ` · ${reservation.customer_phone}` : ''}
                                    </p>
                                    {reservation.note && (
                                        <p className="mt-1 rounded-md bg-slate-50 px-2 py-1 text-[11px] text-slate-600">
                                            {reservation.note}
                                        </p>
                                    )}
                                </div>
                                <div className="flex flex-wrap items-center gap-1.5">
                                    {reservation.status === 'booked' && (
                                        <>
                                            <button
                                                type="button"
                                                onClick={() => setEditing(reservation)}
                                                className="h-7 rounded-md border border-slate-200 px-2.5 text-[11px] font-semibold text-slate-600 hover:border-cyan-300"
                                            >
                                                Ubah
                                            </button>
                                            <button
                                                type="button"
                                                onClick={() => act(reservation, 'cancel')}
                                                className="h-7 rounded-md border border-slate-200 px-2.5 text-[11px] font-semibold text-slate-500 hover:border-rose-300 hover:text-rose-600"
                                            >
                                                Batalkan
                                            </button>
                                            <button
                                                type="button"
                                                onClick={() => act(reservation, 'seat')}
                                                className="inline-flex h-7 items-center gap-1 rounded-md bg-cyan-600 px-2.5 text-[11px] font-semibold text-white hover:bg-cyan-700"
                                            >
                                                Dudukkan <Icon name="arrow-right" className="h-3 w-3" />
                                            </button>
                                        </>
                                    )}
                                    {reservation.status === 'seated' && (
                                        <button
                                            type="button"
                                            onClick={() => act(reservation, 'complete')}
                                            className="inline-flex h-7 items-center gap-1 rounded-md bg-emerald-600 px-2.5 text-[11px] font-semibold text-white hover:bg-emerald-700"
                                        >
                                            <Icon name="check" className="h-3 w-3" /> Selesai
                                        </button>
                                    )}
                                </div>
                            </div>
                        </div>
                    ))
                )}
            </div>

            {editing && (
                <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 p-4 backdrop-blur-sm">
                    <form
                        onSubmit={saveEdit}
                        className="w-full max-w-md rounded-xl border border-slate-200 bg-white p-4"
                    >
                        <h3 className="text-sm font-semibold text-slate-900">Ubah reservasi</h3>
                        <div className="mt-3 grid gap-2 sm:grid-cols-2">
                            <select
                                value={editing.dining_table_id ?? ''}
                                onChange={(e) => setEditing({ ...editing, dining_table_id: Number(e.target.value) })}
                                className={input}
                                required
                            >
                                {tables.map((table) => (
                                    <option key={table.id} value={table.id}>
                                        {table.label}
                                    </option>
                                ))}
                            </select>
                            <input
                                type="number"
                                min={1}
                                max={100}
                                value={editing.party_size}
                                onChange={(e) => setEditing({ ...editing, party_size: Number(e.target.value) })}
                                className={input}
                                required
                            />
                            <input
                                value={editing.customer_name}
                                onChange={(e) => setEditing({ ...editing, customer_name: e.target.value })}
                                className={`${input} sm:col-span-2`}
                                required
                            />
                            <input
                                type="date"
                                value={editing.reserved_date}
                                onChange={(e) => setEditing({ ...editing, reserved_date: e.target.value })}
                                className={input}
                                required
                            />
                            <input
                                type="time"
                                value={editing.reserved_time}
                                onChange={(e) => setEditing({ ...editing, reserved_time: e.target.value })}
                                className={input}
                                required
                            />
                            <input
                                value={editing.customer_phone ?? ''}
                                onChange={(e) => setEditing({ ...editing, customer_phone: e.target.value })}
                                placeholder="No. HP"
                                className={input}
                            />
                            <input
                                value={editing.note ?? ''}
                                onChange={(e) => setEditing({ ...editing, note: e.target.value })}
                                placeholder="Catatan"
                                className={input}
                            />
                        </div>
                        <div className="mt-4 flex justify-end gap-2">
                            <button
                                type="button"
                                onClick={() => setEditing(null)}
                                className="h-8 rounded-lg border border-slate-200 px-3 text-xs font-semibold text-slate-600"
                            >
                                Batal
                            </button>
                            <button
                                type="submit"
                                className="h-8 rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white hover:bg-cyan-700"
                            >
                                Simpan
                            </button>
                        </div>
                    </form>
                </div>
            )}
        </AppLayout>
    );
}
