import { useForm } from '@inertiajs/react';

import { rupiah } from '../lib/format';

const methods = [
    { value: 'cash', label: 'Tunai' },
    { value: 'qris', label: 'QRIS' },
    { value: 'transfer', label: 'Transfer' },
    { value: 'card', label: 'Kartu' },
];

export default function DebtPaymentForm({ customerId, debt }: { customerId: number; debt: number }) {
    const { data, setData, post, processing, errors, reset } = useForm({ amount: 0, method: 'cash', note: '' });
    const input =
        'h-9 w-full rounded-lg border border-slate-200 bg-white px-2.5 text-xs text-slate-800 outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15';

    function submit(event: React.FormEvent) {
        event.preventDefault();
        post(`/customers/${customerId}/debt-payments`, { preserveScroll: true, onSuccess: () => reset() });
    }

    return (
        <form onSubmit={submit} className="grid gap-2 sm:grid-cols-[1fr_120px_1fr_auto] sm:items-start">
            <div>
                <div className="flex gap-1.5">
                    <input
                        type="text"
                        inputMode="numeric"
                        aria-label="Jumlah bayar"
                        placeholder="Jumlah bayar (Rp)"
                        value={data.amount || ''}
                        onChange={(event) => setData('amount', Number(event.target.value.replace(/\D/g, '')) || 0)}
                        className={`${input} tabular-nums`}
                    />
                    <button
                        type="button"
                        onClick={() => setData('amount', debt)}
                        className="h-9 shrink-0 rounded-lg border border-slate-200 px-2.5 text-[11px] font-semibold text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                    >
                        Lunasi
                    </button>
                </div>
                {errors.amount && <p className="mt-1 text-[11px] text-rose-600">{errors.amount}</p>}
            </div>
            <select
                aria-label="Metode bayar"
                value={data.method}
                onChange={(event) => setData('method', event.target.value)}
                className={input}
            >
                {methods.map((method) => (
                    <option key={method.value} value={method.value}>
                        {method.label}
                    </option>
                ))}
            </select>
            <input
                type="text"
                aria-label="Catatan"
                placeholder="Catatan (opsional)"
                maxLength={255}
                value={data.note}
                onChange={(event) => setData('note', event.target.value)}
                className={input}
            />
            <button
                type="submit"
                disabled={processing || data.amount < 1}
                className="h-9 rounded-lg bg-cyan-600 px-3 text-xs font-semibold text-white transition hover:bg-cyan-700 disabled:opacity-40"
            >
                Catat {data.amount > 0 ? rupiah(data.amount) : 'pembayaran'}
            </button>
        </form>
    );
}
