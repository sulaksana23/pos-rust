import { router, usePage } from '@inertiajs/react';

import type { SharedProps } from '../types';

/** The branch being worked in; admins can switch. Hidden while the shop has one branch. */
export default function BranchSwitcher() {
    const { auth, branch, branches } = usePage<SharedProps>().props;

    if (branches.length < 2) return null;

    if (!auth.user?.is_admin) {
        return <span className="truncate text-[11px] font-medium text-slate-500">{branch.name}</span>;
    }

    return (
        <select
            aria-label="Cabang yang dibuka"
            value={branch.id}
            onChange={(event) => router.post(`/branches/${event.target.value}/switch`)}
            className="h-7 max-w-36 min-w-0 truncate rounded-full border border-cyan-200 bg-cyan-50 px-2 text-[11px] font-semibold text-cyan-800 outline-none focus:border-cyan-500"
        >
            {branches.map((option) => (
                <option key={option.id} value={option.id}>
                    {option.name}
                </option>
            ))}
        </select>
    );
}
