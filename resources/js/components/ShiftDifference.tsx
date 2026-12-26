import { rupiah } from '../lib/format';

export default function ShiftDifference({ difference }: { difference: number }) {
    const [label, tone] =
        difference === 0
            ? ['Sesuai', 'bg-emerald-50 text-emerald-700']
            : difference > 0
              ? [`Lebih ${rupiah(difference)}`, 'bg-amber-50 text-amber-700']
              : [`Kurang ${rupiah(-difference)}`, 'bg-rose-50 text-rose-700'];

    return <span className={`rounded-full px-2 py-0.5 text-[11px] font-semibold tabular-nums ${tone}`}>{label}</span>;
}
