export type DatePreset = { label: string; from: string; to: string };

function addDays(date: string, days: number): string {
    const moved = new Date(`${date}T00:00:00Z`);
    moved.setUTCDate(moved.getUTCDate() + days);

    return moved.toISOString().slice(0, 10);
}

/** Quick report ranges counted from the shop's own date, not the browser's. */
export function datePresets(today: string): DatePreset[] {
    return [
        { label: 'Hari ini', from: today, to: today },
        { label: '7 hari', from: addDays(today, -6), to: today },
        { label: '30 hari', from: addDays(today, -29), to: today },
        { label: 'Bulan ini', from: `${today.slice(0, 7)}-01`, to: today },
    ];
}
