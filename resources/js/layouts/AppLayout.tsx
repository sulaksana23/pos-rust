import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import BranchSwitcher from '../components/BranchSwitcher';
import Flash from '../components/Flash';
import Icon, { type IconName } from '../components/Icon';
import type { SharedProps } from '../types';

type NavItem = {
    href: string;
    label: string;
    icon: IconName;
    admin?: boolean;
    active: (path: string) => boolean;
};

const navigation: NavItem[] = [
    { href: '/dashboard', label: 'Dashboard', icon: 'grid', active: (path) => path === '/dashboard' },
    { href: '/kasir', label: 'Kasir', icon: 'calculator', active: (path) => path === '/kasir' },
    { href: '/kitchen', label: 'Dapur', icon: 'fire', active: (path) => path.startsWith('/kitchen') },
    { href: '/reservations', label: 'Reservasi', icon: 'calendar', active: (path) => path.startsWith('/reservations') },
    {
        href: '/tables',
        label: 'Meja',
        icon: 'grid',
        admin: true,
        active: (path) => path.startsWith('/tables'),
    },
    { href: '/transactions', label: 'Transaksi', icon: 'receipt', active: (path) => path.startsWith('/transactions') },
    { href: '/products', label: 'Produk', icon: 'box', active: (path) => path.startsWith('/products') },
    {
        href: '/customers',
        label: 'Pelanggan',
        icon: 'user',
        active: (path) => path.startsWith('/customers'),
    },
    { href: '/shifts', label: 'Shift Kasir', icon: 'clock', active: (path) => path.startsWith('/shifts') },
    { href: '/debts', label: 'Kasbon', icon: 'wallet', active: (path) => path.startsWith('/debts') },
    {
        href: '/categories',
        label: 'Kategori',
        icon: 'tag',
        admin: true,
        active: (path) => path.startsWith('/categories'),
    },
    {
        href: '/modifier-groups',
        label: 'Varian & Tambahan',
        icon: 'tag',
        admin: true,
        active: (path) => path.startsWith('/modifier-groups'),
    },
    {
        href: '/vouchers',
        label: 'Voucher',
        icon: 'tag',
        admin: true,
        active: (path) => path.startsWith('/vouchers'),
    },
    {
        href: '/reports',
        label: 'Laporan',
        icon: 'chart-bar',
        admin: true,
        active: (path) => path === '/reports',
    },
    {
        href: '/reports/cash-flow',
        label: 'Arus Kas',
        icon: 'arrows-right-left',
        active: (path) => path.startsWith('/reports/cash-flow'),
    },
    {
        href: '/expenses',
        label: 'Beban',
        icon: 'banknotes',
        admin: true,
        active: (path) => path.startsWith('/expenses'),
    },
    {
        href: '/suppliers',
        label: 'Supplier',
        icon: 'inbox',
        admin: true,
        active: (path) => path.startsWith('/suppliers'),
    },
    {
        href: '/purchases',
        label: 'Pembelian',
        icon: 'box',
        admin: true,
        active: (path) => path.startsWith('/purchases'),
    },
    {
        href: '/cash-closings',
        label: 'Tutup Kasir',
        icon: 'lock',
        admin: true,
        active: (path) => path.startsWith('/cash-closings'),
    },
    {
        href: '/stock-adjustments',
        label: 'Penyesuaian Stok',
        icon: 'refresh',
        admin: true,
        active: (path) => path.startsWith('/stock-adjustments'),
    },
    {
        href: '/stock-transfers',
        label: 'Kirim Stok',
        icon: 'arrows-right-left',
        admin: true,
        active: (path) => path.startsWith('/stock-transfers'),
    },
    {
        href: '/expiry',
        label: 'Kedaluwarsa',
        icon: 'calendar-days',
        admin: true,
        active: (path) => path.startsWith('/expiry'),
    },
    {
        href: '/branches',
        label: 'Cabang',
        icon: 'grid',
        admin: true,
        active: (path) => path.startsWith('/branches'),
    },
    {
        href: '/users',
        label: 'Pengguna',
        icon: 'users',
        admin: true,
        active: (path) => path.startsWith('/users'),
    },
    {
        href: '/activity-logs',
        label: 'Catatan Aktivitas',
        icon: 'document-text',
        admin: true,
        active: (path) => path.startsWith('/activity-logs'),
    },
    {
        href: '/backups',
        label: 'Backup',
        icon: 'download',
        admin: true,
        active: (path) => path.startsWith('/backups'),
    },
    {
        href: '/settings',
        label: 'Pengaturan',
        icon: 'lock',
        admin: true,
        active: (path) => path.startsWith('/settings'),
    },
];

export default function AppLayout({
    title,
    children,
    padded = true,
}: {
    title: string;
    children: ReactNode;
    padded?: boolean;
}) {
    const { url, props } = usePage<SharedProps>();
    const user = props.auth.user;
    const path = url.split('?')[0];
    const items = navigation.filter(
        (item) => user?.is_admin || (!item.admin && (item.href !== '/stock-transfers' || props.branches.length > 1)),
    );

    return (
        <div className="flex h-screen overflow-hidden bg-slate-50 print:block print:h-auto print:overflow-visible print:bg-white text-[13px] text-slate-900">
            <aside className="hidden w-52 shrink-0 flex-col border-r border-slate-800 bg-slate-900 md:flex print:hidden">
                <Link href="/kasir" className="flex h-12 items-center gap-2.5 border-b border-white/5 px-3.5">
                    <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-cyan-400 text-slate-900">
                        <Icon name="cart" className="h-3.5 w-3.5" />
                    </span>
                    <span className="min-w-0 leading-tight">
                        <span className="block truncate text-[13px] font-semibold tracking-tight text-white">
                            {props.name}
                        </span>
                        <span className="block text-[9px] font-medium tracking-[0.16em] text-slate-500 uppercase">
                            Point of Sale v{props.version}
                        </span>
                    </span>
                </Link>

                <nav className="min-h-0 flex-1 space-y-0.5 overflow-y-auto px-2 py-3">
                    {items.map((item) => {
                        const active = item.active(path);

                        return (
                            <Link
                                key={item.href}
                                href={item.href}
                                className={`relative flex items-center gap-2.5 rounded-lg px-2.5 py-2 text-[13px] font-medium transition ${
                                    active
                                        ? 'bg-white/[0.08] text-white'
                                        : 'text-slate-400 hover:bg-white/[0.04] hover:text-slate-200'
                                }`}
                            >
                                {active && (
                                    <span className="absolute inset-y-1.5 left-0 w-0.5 rounded-full bg-cyan-400" />
                                )}
                                <Icon
                                    name={item.icon}
                                    className={`h-4 w-4 shrink-0 ${active ? 'text-cyan-400' : ''}`}
                                />
                                {item.label}
                            </Link>
                        );
                    })}
                </nav>

                {user && (
                    <div className="border-t border-white/5 p-3">
                        <div className="flex items-center gap-2">
                            <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md bg-white/10 text-[11px] font-semibold text-cyan-300 ring-1 ring-white/10">
                                {user.name.slice(0, 1).toUpperCase()}
                            </span>
                            <div className="min-w-0 flex-1 leading-tight">
                                <p className="flex items-center gap-1.5 truncate text-xs font-medium text-white">
                                    {user.name}
                                    <span className="rounded bg-cyan-400/10 px-1 py-0.5 text-[9px] font-semibold tracking-wide text-cyan-300 uppercase">
                                        {user.is_admin ? 'Admin' : 'Kasir'}
                                    </span>
                                </p>
                                <p className="truncate text-[10px] text-slate-500">{user.email}</p>
                            </div>
                            <Link
                                href="/logout"
                                method="post"
                                as="button"
                                title="Keluar"
                                className="flex h-7 w-7 items-center justify-center rounded-md text-slate-500 transition hover:bg-white/10 hover:text-rose-400"
                            >
                                <Icon name="logout" className="h-3.5 w-3.5" />
                            </Link>
                        </div>
                    </div>
                )}
            </aside>

            <div className="flex min-w-0 flex-1 flex-col">
                <header className="print:hidden sticky top-0 z-20 flex h-12 items-center justify-between gap-3 border-b border-slate-200 bg-white/90 px-3 backdrop-blur-lg md:px-5">
                    <div className="flex min-w-0 items-center gap-2">
                        <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-cyan-500 text-slate-900 md:hidden">
                            <Icon name="cart" className="h-3.5 w-3.5" />
                        </span>
                        <h1 className="truncate text-[13px] font-semibold tracking-tight text-slate-900">{title}</h1>
                    </div>
                    {user && (
                        <div className="flex min-w-0 items-center gap-2">
                            <BranchSwitcher />
                            <span className="flex shrink-0 items-center gap-1.5 rounded-full border border-slate-200 bg-white px-2.5 py-1 text-[11px] font-medium text-slate-500">
                                <Icon name="user" className="h-3.5 w-3.5 text-cyan-600" />
                                <span className={props.branches.length > 1 ? 'hidden sm:inline' : ''}>{user.name}</span>
                            </span>
                        </div>
                    )}
                </header>

                <main
                    className={`flex-1 overflow-y-auto print:overflow-visible print:p-0 p-3 pb-20 md:p-5 md:pb-5 ${padded ? '' : 'flex min-h-0 flex-col'}`}
                >
                    <div className={`mx-auto w-full max-w-[1500px] ${padded ? '' : 'flex min-h-0 flex-1 flex-col'}`}>
                        <Flash />
                        {children}
                    </div>
                </main>
            </div>

            <nav className="print:hidden fixed inset-x-0 bottom-0 z-30 flex items-center overflow-x-auto border-t border-slate-200 bg-white/95 py-1 backdrop-blur md:hidden">
                {items.map((item) => {
                    const active = item.active(path);

                    return (
                        <Link
                            key={item.href}
                            href={item.href}
                            className={`flex shrink-0 flex-col items-center gap-0.5 px-3 py-1 text-[10px] font-medium whitespace-nowrap ${
                                active ? 'text-cyan-600' : 'text-slate-400'
                            }`}
                        >
                            <Icon name={item.icon} className="h-[18px] w-[18px]" />
                            {item.label}
                        </Link>
                    );
                })}
                <Link
                    href="/logout"
                    method="post"
                    as="button"
                    className="flex shrink-0 flex-col items-center gap-0.5 px-3 py-1 text-[10px] font-medium whitespace-nowrap text-slate-400"
                >
                    <Icon name="logout" className="h-[18px] w-[18px]" />
                    Keluar
                </Link>
            </nav>
        </div>
    );
}
