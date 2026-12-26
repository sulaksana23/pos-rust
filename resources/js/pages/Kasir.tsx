import { Head, Link, router, usePage } from '@inertiajs/react';
import { useEffect, useMemo, useRef, useState } from 'react';

import Icon from '../components/Icon';
import OpenBillsPanel, { type OpenBill } from '../components/OpenBillsPanel';
import AppLayout from '../layouts/AppLayout';
import { number, rupiah } from '../lib/format';
import { errorMessage, getJson, postJson } from '../lib/http';
import { receiptMessage, whatsappUrl } from '../lib/whatsapp';
import type { SharedProps } from '../types';

type ModifierOption = { id: number; name: string; price: number };
type ModifierGroup = {
    id: number;
    name: string;
    is_multiple: boolean;
    is_required: boolean;
    options: ModifierOption[];
};
type KasirProduct = {
    id: number;
    sku: string;
    name: string;
    category: string | null;
    image: string | null;
    barcode: string | null;
    price: number;
    wholesale_min_qty: number | null;
    wholesale_price: number | null;
    stock: number;
    has_expired: boolean;
    modifier_groups: ModifierGroup[];
};
type OrderTypeOption = { value: string; label: string };
type LoyaltyConfig = { earn_per: number; point_value: number };
type Customer = { id: number; name: string; phone: string | null; points: number; debt: number };
type VoucherInfo = {
    code: string;
    name: string;
    type: 'nominal' | 'percent';
    value: number;
    min_spend: number;
    max_discount: number | null;
    discount: number;
};
type ReceiptItem = {
    name: string;
    price: number;
    qty: number;
    subtotal: number;
    discount: number;
    note: string | null;
    modifiers: string | null;
    net_subtotal: number;
};
type Receipt = {
    id: number;
    receipt_no: string;
    receipt_url: string;
    date: string;
    order_label: string;
    order_note: string | null;
    items: ReceiptItem[];
    subtotal: number;
    discount: number;
    tax_rate: number;
    tax: number;
    total: number;
    cash: number;
    change: number;
    payment_method: string;
    payment_method_label: string;
    customer: Customer | null;
    points_earned: number;
    points_redeemed: number;
    points_discount: number;
    voucher_code: string | null;
    voucher_discount: number;
    payments: { method: string; method_label: string; amount: number }[];
};
type CartItem = {
    lineId: string;
    productId: number;
    name: string;
    price: number;
    /** What each unit costs less once the product reaches its wholesale quantity. */
    wholesaleOff: number;
    wholesaleMinQty: number | null;
    stock: number;
    qty: number;
    discountValue: number;
    discountMode: 'nominal' | 'percent';
    modifierIds: number[];
    modifierLabel: string | null;
    note: string;
};
type Payment = { method: string; amount: number };

const paymentMethods = [
    { value: 'cash', label: 'Tunai' },
    { value: 'qris', label: 'QRIS' },
    { value: 'transfer', label: 'Transfer' },
    { value: 'card', label: 'Kartu' },
    { value: 'credit', label: 'Kasbon' },
];
const quickCash = [5_000, 10_000, 20_000, 50_000];

function wholesaleTerms(product: KasirProduct | undefined): Pick<CartItem, 'wholesaleOff' | 'wholesaleMinQty'> {
    return {
        wholesaleOff: product?.wholesale_price != null ? product.price - product.wholesale_price : 0,
        wholesaleMinQty: product?.wholesale_min_qty ?? null,
    };
}

/** Reprices every line, since a product's lines count together towards its wholesale quantity. */
function withWholesale(cart: CartItem[]): CartItem[] {
    return cart.map((item) => {
        const qty = cart
            .filter((other) => other.productId === item.productId)
            .reduce((sum, other) => sum + other.qty, 0);
        const applies = item.wholesaleMinQty !== null && qty >= item.wholesaleMinQty;

        return applies ? { ...item, price: item.price - item.wholesaleOff } : item;
    });
}

function lineTotal(item: CartItem): number {
    return item.price * item.qty;
}

function lineDiscount(item: CartItem): number {
    const gross = lineTotal(item);
    return item.discountMode === 'percent'
        ? Math.min(Math.floor((gross * item.discountValue) / 100), gross)
        : Math.min(item.discountValue, gross);
}

function voucherDiscountOn(voucher: VoucherInfo | null, base: number): number {
    if (!voucher) return 0;
    let amount = voucher.type === 'percent' ? Math.round((base * Math.min(voucher.value, 100)) / 100) : voucher.value;
    if (voucher.type === 'percent' && voucher.max_discount) amount = Math.min(amount, voucher.max_discount);
    return Math.max(0, Math.min(base, amount));
}

export default function Kasir({
    products,
    defaultTaxRate,
    orderTypes,
    openBills,
    tables,
    prefill,
    loyalty,
    needsShift,
}: {
    products: KasirProduct[];
    defaultTaxRate: number;
    orderTypes: OrderTypeOption[];
    openBills: OpenBill[];
    tables: { number: string; capacity: number | null }[];
    prefill: { table_number: string | null; customer_name: string | null };
    loyalty: LoyaltyConfig;
    needsShift: boolean;
}) {
    const [keyword, setKeyword] = useState('');
    const [activeCategory, setActiveCategory] = useState('all');
    const { storeName } = usePage<SharedProps>().props;
    const [retailCart, setCart] = useState<CartItem[]>([]);
    const cart = useMemo(() => withWholesale(retailCart), [retailCart]);
    const [scanError, setScanError] = useState('');
    const [discountValue, setDiscountValue] = useState(0);
    const [discountMode, setDiscountMode] = useState<'nominal' | 'percent'>('nominal');
    const [taxRate, setTaxRate] = useState(defaultTaxRate);
    const [payments, setPayments] = useState<Payment[]>([{ method: 'cash', amount: 0 }]);
    const [orderType, setOrderType] = useState('dine_in');
    const [tableNumber, setTableNumber] = useState('');
    const [customerName, setCustomerName] = useState('');
    const [orderNote, setOrderNote] = useState('');
    const [customer, setCustomer] = useState<Customer | null>(null);
    const [customerQuery, setCustomerQuery] = useState('');
    const [customerResults, setCustomerResults] = useState<Customer[]>([]);
    const [customerError, setCustomerError] = useState('');
    const [voucher, setVoucher] = useState<VoucherInfo | null>(null);
    const [voucherCode, setVoucherCode] = useState('');
    const [voucherError, setVoucherError] = useState('');
    const [redeemPoints, setRedeemPoints] = useState(0);
    const [modifierTarget, setModifierTarget] = useState<KasirProduct | null>(null);
    const [modifierSelection, setModifierSelection] = useState<Record<number, number[]>>({});
    const [submitting, setSubmitting] = useState(false);
    const [errors, setErrors] = useState<string[]>([]);
    const [receipt, setReceipt] = useState<Receipt | null>(null);
    const [mobileCartOpen, setMobileCartOpen] = useState(false);
    const [openBillId, setOpenBillId] = useState<number | null>(null);
    const [billsOpen, setBillsOpen] = useState(false);
    const [savingBill, setSavingBill] = useState(false);
    const searchRef = useRef<HTMLInputElement>(null);
    const activeBill = openBills.find((bill) => bill.id === openBillId) ?? null;

    useEffect(() => {
        if (prefill.table_number) setTableNumber(prefill.table_number);
        if (prefill.customer_name) setCustomerName(prefill.customer_name);
    }, [prefill.table_number, prefill.customer_name]);

    useEffect(() => {
        function onKeydown(event: KeyboardEvent) {
            const target = event.target as HTMLElement | null;
            const typing =
                target instanceof HTMLInputElement ||
                target instanceof HTMLTextAreaElement ||
                target instanceof HTMLSelectElement;
            const shortcut = event.ctrlKey || event.metaKey || event.altKey;
            if (event.key === '/' && !typing) {
                event.preventDefault();
                searchRef.current?.focus();
            } else if (/^[\w-]$/.test(event.key) && !typing && !shortcut) {
                // Scanners type like a keyboard, so the search box catches a scan from anywhere...
                searchRef.current?.focus();
            }
            if (event.key === 'Escape') {
                setMobileCartOpen(false);
                setModifierTarget(null);
            }
        }
        window.addEventListener('keydown', onKeydown);
        return () => window.removeEventListener('keydown', onKeydown);
    }, []);

    useEffect(() => {
        const term = customerQuery.trim();
        if (term === '' || customer) {
            setCustomerResults([]);
            return;
        }
        const timer = window.setTimeout(async () => {
            const result = await getJson<{ customers: Customer[] }>(`/customers/search?q=${encodeURIComponent(term)}`);
            setCustomerResults(result.ok ? result.data.customers : []);
        }, 300);
        return () => window.clearTimeout(timer);
    }, [customerQuery, customer]);

    const categories = useMemo(() => {
        const found = new Set<string>();
        for (const product of products) if (product.category) found.add(product.category);
        return [...found].sort();
    }, [products]);

    const filtered = useMemo(() => {
        const term = keyword.trim().toLowerCase();
        return products.filter((product) => {
            const inCategory = activeCategory === 'all' || product.category === activeCategory;
            const matches =
                term === '' ||
                product.name.toLowerCase().includes(term) ||
                product.sku.toLowerCase().includes(term) ||
                (product.barcode ?? '').toLowerCase().includes(term) ||
                (product.category ?? '').toLowerCase().includes(term);
            return inCategory && matches;
        });
    }, [products, keyword, activeCategory]);

    const subtotal = cart.reduce((sum, item) => sum + lineTotal(item), 0);
    const itemDiscountTotal = cart.reduce((sum, item) => sum + lineDiscount(item), 0);
    const netSubtotal = subtotal - itemDiscountTotal;
    const transactionDiscount =
        discountMode === 'percent'
            ? Math.min(Math.floor((netSubtotal * discountValue) / 100), netSubtotal)
            : Math.min(discountValue, netSubtotal);
    const afterTransactionDiscount = netSubtotal - transactionDiscount;
    const voucherShortfall = voucher !== null && afterTransactionDiscount < voucher.min_spend;
    const appliedVoucher = voucherShortfall ? null : voucher;
    const voucherDiscount = voucherDiscountOn(appliedVoucher, afterTransactionDiscount);
    const afterVoucher = afterTransactionDiscount - voucherDiscount;
    const pointValue = loyalty.point_value;
    const maxRedeemablePoints =
        customer && pointValue > 0 ? Math.min(customer.points, Math.floor(afterVoucher / pointValue)) : 0;
    const effectiveRedeemPoints = Math.min(redeemPoints, maxRedeemablePoints);
    const pointsDiscount = effectiveRedeemPoints * pointValue;
    const taxable = afterVoucher - pointsDiscount;
    const tax = Math.round((taxable * taxRate) / 100);
    const total = taxable + tax;
    const itemCount = cart.reduce((sum, item) => sum + item.qty, 0);

    function paymentAmount(payment: Payment): number {
        return payments.length === 1 && payment.method !== 'cash' ? total : payment.amount;
    }

    const paidTotal = payments.reduce((sum, payment) => sum + paymentAmount(payment), 0);
    const nonCashTotal = payments.reduce(
        (sum, payment) => (payment.method === 'cash' ? sum : sum + paymentAmount(payment)),
        0,
    );
    const change = paidTotal - total;
    const usesCredit = payments.some((payment) => payment.method === 'credit');
    const creditTotal = payments.reduce(
        (sum, payment) => (payment.method === 'credit' ? sum + paymentAmount(payment) : sum),
        0,
    );
    const needsCustomer = usesCredit && customer === null;
    const canSubmit = cart.length > 0 && paidTotal >= total && nonCashTotal <= total && !needsCustomer;

    function cartQty(productId: number): number {
        return cart.filter((item) => item.productId === productId).reduce((sum, item) => sum + item.qty, 0);
    }

    function addLine(product: KasirProduct, modifierIds: number[], modifierLabel: string | null, extra: number) {
        const normalized = [...modifierIds].sort((a, b) => a - b);
        const lineId = `${product.id}|${normalized.join(',')}`;
        setErrors([]);
        setScanError('');
        setCart((current) => {
            const existing = current.find((item) => item.lineId === lineId);
            if (existing) {
                const totalQty = current
                    .filter((item) => item.productId === product.id)
                    .reduce((sum, item) => sum + item.qty, 0);
                if (totalQty >= product.stock) return current;
                return current.map((item) => (item.lineId === lineId ? { ...item, qty: item.qty + 1 } : item));
            }
            return [
                ...current,
                {
                    lineId,
                    productId: product.id,
                    name: product.name,
                    price: product.price + extra,
                    ...wholesaleTerms(product),
                    stock: product.stock,
                    qty: 1,
                    discountValue: 0,
                    discountMode: 'nominal',
                    modifierIds: normalized,
                    modifierLabel,
                    note: '',
                },
            ];
        });
    }

    function pickProduct(product: KasirProduct) {
        if (product.stock <= 0) return;
        if (product.modifier_groups.length > 0) {
            setModifierTarget(product);
            setModifierSelection({});
            return;
        }
        addLine(product, [], null, 0);
    }

    function submitSearch() {
        const code = keyword.trim().toLowerCase();
        if (code === '') return;
        const scanned =
            products.find((product) => product.barcode?.toLowerCase() === code) ??
            products.find((product) => product.sku.toLowerCase() === code);
        const product = scanned ?? (filtered.length === 1 ? filtered[0] : undefined);

        if (!product) {
            setScanError(filtered.length === 0 ? `Barang dengan kode "${keyword.trim()}" tidak ditemukan.` : '');
            if (filtered.length === 0) setKeyword('');
            return;
        }
        if (cartQty(product.id) >= product.stock) {
            setScanError(`Stok ${product.name} tidak cukup (tersisa ${product.stock}).`);
        } else {
            setScanError('');
            pickProduct(product);
        }
        setKeyword('');
    }

    function toggleModifier(group: ModifierGroup, option: ModifierOption) {
        setModifierSelection((current) => {
            const selected = current[group.id] ?? [];
            if (group.is_multiple) {
                return {
                    ...current,
                    [group.id]: selected.includes(option.id)
                        ? selected.filter((id) => id !== option.id)
                        : [...selected, option.id],
                };
            }
            return { ...current, [group.id]: selected.includes(option.id) ? [] : [option.id] };
        });
    }

    function modifierExtra(product: KasirProduct): number {
        let extra = 0;
        for (const group of product.modifier_groups) {
            for (const id of modifierSelection[group.id] ?? []) {
                extra += group.options.find((option) => option.id === id)?.price ?? 0;
            }
        }
        return extra;
    }

    function modifierSelectionValid(product: KasirProduct): boolean {
        return product.modifier_groups.every(
            (group) =>
                !group.is_required || group.options.length === 0 || (modifierSelection[group.id] ?? []).length > 0,
        );
    }

    function confirmModifiers() {
        if (!modifierTarget || !modifierSelectionValid(modifierTarget)) return;
        const ids: number[] = [];
        const names: string[] = [];
        for (const group of modifierTarget.modifier_groups) {
            for (const id of modifierSelection[group.id] ?? []) {
                const option = group.options.find((candidate) => candidate.id === id);
                if (option) {
                    ids.push(option.id);
                    names.push(option.name);
                }
            }
        }
        addLine(modifierTarget, ids, names.length > 0 ? names.join(', ') : null, modifierExtra(modifierTarget));
        setModifierTarget(null);
        setModifierSelection({});
    }

    function changeQty(item: CartItem, delta: number) {
        setCart((current) =>
            current
                .map((line) => {
                    if (line.lineId !== item.lineId) return line;
                    const otherQty = current
                        .filter((other) => other.productId === line.productId && other.lineId !== line.lineId)
                        .reduce((sum, other) => sum + other.qty, 0);
                    const cap = Math.max(line.stock - otherQty, 0);
                    return { ...line, qty: Math.min(Math.max(line.qty + delta, 0), cap) };
                })
                .filter((line) => line.qty > 0),
        );
    }

    function updateItem(lineId: string, patch: Partial<CartItem>) {
        setCart((current) => current.map((item) => (item.lineId === lineId ? { ...item, ...patch } : item)));
    }

    function clearCart() {
        setCart([]);
        setDiscountValue(0);
        setPayments([{ method: 'cash', amount: 0 }]);
        setErrors([]);
    }

    function resetSale() {
        clearCart();
        setCustomer(null);
        setCustomerQuery('');
        setCustomerResults([]);
        setVoucher(null);
        setVoucherCode('');
        setVoucherError('');
        setRedeemPoints(0);
        setOrderNote('');
        setTableNumber('');
        setCustomerName('');
        setOpenBillId(null);
    }

    function updatePayment(index: number, patch: Partial<Payment>) {
        setPayments((current) =>
            current.map((payment, position) => (position === index ? { ...payment, ...patch } : payment)),
        );
    }

    function addPayment() {
        setPayments((current) => [...current, { method: 'qris', amount: 0 }]);
    }

    function removePayment(index: number) {
        setPayments((current) => current.filter((_, position) => position !== index));
    }

    function selectCustomer(next: Customer) {
        setCustomer(next);
        setCustomerQuery('');
        setCustomerResults([]);
        setCustomerError('');
        setRedeemPoints(0);
    }

    async function quickAddCustomer() {
        const name = customerQuery.trim();
        if (name === '') return;
        const result = await postJson<{ customer: Customer; errors?: Record<string, string[]>; message?: string }>(
            '/customers',
            { name },
        );
        if (result.ok) selectCustomer(result.data.customer);
        else setCustomerError(errorMessage(result.data, 'Gagal menambah pelanggan.'));
    }

    async function applyVoucher() {
        const code = voucherCode.trim();
        if (code === '' || cart.length === 0) return;
        const result = await getJson<VoucherInfo & { message?: string }>(
            `/vouchers/check?code=${encodeURIComponent(code)}&spend=${afterTransactionDiscount}`,
        );
        if (result.ok) {
            setVoucher({
                code: result.data.code,
                name: result.data.name,
                type: result.data.type,
                value: result.data.value,
                min_spend: result.data.min_spend,
                max_discount: result.data.max_discount,
                discount: result.data.discount,
            });
            setVoucherCode('');
            setVoucherError('');
        } else {
            setVoucher(null);
            setVoucherError(result.data.message ?? 'Voucher tidak dapat dipakai.');
        }
    }

    async function submit() {
        if (!canSubmit || submitting) return;
        setSubmitting(true);
        setErrors([]);
        const body = {
            items: cart.map((item) => ({
                product_id: item.productId,
                qty: item.qty,
                discount: lineDiscount(item),
                note: item.note.trim() === '' ? null : item.note.trim(),
                modifier_ids: item.modifierIds,
            })),
            payments: payments.map((payment) => ({ method: payment.method, amount: paymentAmount(payment) })),
            discount: transactionDiscount,
            tax_rate: taxRate,
            order_type: orderType,
            table_number: tableNumber.trim() === '' ? null : tableNumber.trim(),
            customer_name: customerName.trim() === '' ? null : customerName.trim(),
            order_note: orderNote.trim() === '' ? null : orderNote.trim(),
            customer_id: customer?.id ?? null,
            redeem_points: effectiveRedeemPoints,
            voucher_code: appliedVoucher?.code ?? null,
            open_bill_id: openBillId,
        };
        try {
            const result = await postJson<Receipt & { message?: string; errors?: Record<string, string[]> }>(
                '/kasir',
                body,
            );
            if (result.status === 422) {
                const messages = result.data.errors ? Object.values(result.data.errors).flat() : [];
                setErrors(messages.length > 0 ? messages : [result.data.message ?? 'Transaksi tidak valid.']);
                return;
            }
            if (!result.ok) {
                setErrors([`Transaksi gagal disimpan (${result.status}). Coba lagi.`]);
                return;
            }
            setReceipt(result.data);
            resetSale();
            setMobileCartOpen(false);
            router.reload({ only: ['products', 'openBills'] });
        } catch {
            setErrors(['Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.']);
        } finally {
            setSubmitting(false);
        }
    }

    async function saveBill() {
        if (cart.length === 0 || savingBill) return;
        setSavingBill(true);
        setErrors([]);
        const body = {
            open_bill_id: openBillId,
            order_type: orderType,
            table_number: orderType === 'dine_in' && tableNumber.trim() === '' ? null : tableNumber.trim() || null,
            customer_name: customerName.trim() === '' ? null : customerName.trim(),
            note: orderNote.trim() === '' ? null : orderNote.trim(),
            items: cart.map((item) => ({
                product_id: item.productId,
                qty: item.qty,
                discount: lineDiscount(item),
                note: item.note.trim() === '' ? null : item.note.trim(),
                modifier_ids: item.modifierIds,
            })),
        };
        try {
            const result = await postJson<{
                open_bill?: OpenBill;
                message?: string;
                errors?: Record<string, string[]>;
            }>('/open-bills', body);
            if (!result.ok) {
                const messages = result.data.errors ? Object.values(result.data.errors).flat() : [];
                setErrors(messages.length > 0 ? messages : [result.data.message ?? 'Pesanan terbuka gagal disimpan.']);
                return;
            }
            resetSale();
            router.reload({ only: ['openBills'] });
        } catch {
            setErrors(['Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.']);
        } finally {
            setSavingBill(false);
        }
    }

    /** The price now, before wholesale, because checkout charges current prices rather than saved ones. */
    function retailPrice(item: OpenBill['items'][number]): number {
        const product = products.find((candidate) => candidate.id === item.product_id);
        if (!product) return item.price;
        const options = product.modifier_groups.flatMap((group) => group.options);
        return (
            product.price +
            options
                .filter((option) => item.modifier_ids.includes(option.id))
                .reduce((sum, option) => sum + option.price, 0)
        );
    }

    function loadBill(bill: OpenBill) {
        setCart(
            bill.items.map((item) => ({
                lineId: `bill-${bill.id}-${item.id}`,
                productId: item.product_id,
                name: item.name,
                price: retailPrice(item),
                ...wholesaleTerms(products.find((product) => product.id === item.product_id)),
                stock: products.find((product) => product.id === item.product_id)?.stock ?? item.qty,
                qty: item.qty,
                discountValue: item.discount,
                discountMode: 'nominal' as const,
                modifierIds: item.modifier_ids,
                modifierLabel: item.modifiers,
                note: item.note ?? '',
            })),
        );
        setOrderType(bill.order_type);
        setTableNumber(bill.table_number ?? '');
        setCustomerName(bill.customer_name ?? '');
        setOrderNote(bill.note ?? '');
        setDiscountValue(0);
        setVoucher(null);
        setVoucherCode('');
        setVoucherError('');
        setRedeemPoints(0);
        setErrors([]);
        setOpenBillId(bill.id);
        setBillsOpen(false);
        setMobileCartOpen(true);
    }

    const cardClass = 'rounded-xl border border-slate-200 bg-white';
    const currencyInput =
        'h-6 w-14 rounded-md border border-slate-200 bg-white px-1 text-right text-[10px] font-medium text-slate-700 tabular-nums outline-none focus:border-cyan-500';
    const smallInput =
        'h-7 w-full rounded-md border border-slate-200 bg-white px-2 text-[11px] text-slate-700 outline-none focus:border-cyan-500';

    return (
        <AppLayout title="Kasir" padded={false}>
            <Head title="Kasir" />

            <div className="grid min-h-0 flex-1 gap-3 lg:grid-cols-[minmax(0,1fr)_352px]">
                <div className="flex min-h-0 flex-col">
                    {needsShift && (
                        <Link
                            href="/shifts"
                            className="mb-2 block rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-xs font-medium text-amber-800 transition hover:bg-amber-100"
                        >
                            Shift Anda belum dibuka. <span className="font-semibold underline">Buka shift</span> dulu
                            agar bisa mencatat penjualan.
                        </Link>
                    )}
                    <div className="relative">
                        <Icon
                            name="search"
                            className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-slate-400"
                        />
                        <input
                            ref={searchRef}
                            type="text"
                            value={keyword}
                            onChange={(event) => setKeyword(event.target.value)}
                            onKeyDown={(event) => {
                                if (event.key === 'Enter') {
                                    event.preventDefault();
                                    submitSearch();
                                }
                            }}
                            placeholder="Pindai barcode atau cari produk..."
                            className="h-9 w-full rounded-lg border border-slate-200 bg-white pr-10 pl-8 text-xs text-slate-800 outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15"
                        />
                        <kbd className="pointer-events-none absolute top-1/2 right-2 hidden -translate-y-1/2 rounded border border-slate-200 bg-slate-50 px-1.5 py-0.5 text-[10px] font-medium text-slate-400 sm:block">
                            /
                        </kbd>
                    </div>

                    {scanError && (
                        <p role="alert" className="mt-1.5 text-[11px] font-medium text-rose-600">
                            {scanError}
                        </p>
                    )}

                    <div className="mt-2 flex items-center gap-1.5 overflow-x-auto pb-0.5">
                        <button
                            type="button"
                            onClick={() => setActiveCategory('all')}
                            className={`shrink-0 rounded-full border px-2.5 py-1 text-[11px] font-medium transition ${activeCategory === 'all' ? 'border-cyan-500 bg-cyan-50 text-cyan-700' : 'border-slate-200 bg-white text-slate-500 hover:border-slate-300 hover:text-slate-700'}`}
                        >
                            Semua
                        </button>
                        {categories.map((category) => (
                            <button
                                key={category}
                                type="button"
                                onClick={() => setActiveCategory(category)}
                                className={`shrink-0 rounded-full border px-2.5 py-1 text-[11px] font-medium transition ${activeCategory === category ? 'border-cyan-500 bg-cyan-50 text-cyan-700' : 'border-slate-200 bg-white text-slate-500 hover:border-slate-300 hover:text-slate-700'}`}
                            >
                                {category}
                            </button>
                        ))}
                    </div>

                    <div className="mt-2.5 min-h-0 flex-1 overflow-y-auto pr-0.5">
                        {products.length === 0 ? (
                            <div className="flex h-full items-center justify-center rounded-xl border border-dashed border-slate-300 bg-white/60 p-8">
                                <div className="text-center">
                                    <Icon name="box" className="mx-auto block h-7 w-7 text-slate-300" />
                                    <p className="mt-2 text-xs font-medium text-slate-600">Belum ada produk aktif</p>
                                </div>
                            </div>
                        ) : filtered.length === 0 ? (
                            <div className="flex h-full items-center justify-center rounded-xl border border-dashed border-slate-300 bg-white/60 p-8">
                                <div className="text-center">
                                    <Icon name="search" className="mx-auto block h-7 w-7 text-slate-300" />
                                    <p className="mt-2 text-xs font-medium text-slate-600">
                                        Tidak ada produk yang cocok
                                    </p>
                                    <p className="mt-0.5 text-[11px] text-slate-400">
                                        Coba kata kunci lain, mis. "{keyword}"
                                    </p>
                                </div>
                            </div>
                        ) : (
                            <div className="grid grid-cols-2 gap-2.5 pb-1 sm:grid-cols-3 xl:grid-cols-4 2xl:grid-cols-5">
                                {filtered.map((product) => {
                                    const qty = cartQty(product.id);
                                    const soldOut = product.stock <= 0;
                                    return (
                                        <button
                                            key={product.id}
                                            type="button"
                                            disabled={soldOut}
                                            onClick={() => pickProduct(product)}
                                            className={`group relative flex flex-col rounded-xl border p-3 text-left transition duration-150 ${soldOut ? 'cursor-not-allowed border-dashed border-slate-200 bg-slate-50/70 opacity-70' : 'border-slate-200 bg-white hover:-translate-y-0.5 hover:border-cyan-300 hover:shadow-[0_2px_4px_rgba(15,23,42,0.04),0_16px_30px_-18px_rgba(8,145,178,0.35)]'}`}
                                        >
                                            <span
                                                className={`absolute top-2.5 right-2.5 rounded-full px-1.5 py-0.5 text-[10px] leading-none font-semibold ${soldOut ? 'bg-rose-50 text-rose-700 ring-1 ring-rose-200' : product.stock <= 5 ? 'bg-amber-50 text-amber-700 ring-1 ring-amber-200' : 'bg-slate-100 text-slate-500'}`}
                                            >
                                                {soldOut ? 'Habis' : `Stok ${product.stock}`}
                                            </span>
                                            {product.image ? (
                                                <div className="aspect-[4/3] w-full overflow-hidden rounded-xl bg-slate-100">
                                                    <img
                                                        src={product.image}
                                                        alt={product.name}
                                                        loading="lazy"
                                                        className="h-full w-full object-cover"
                                                    />
                                                </div>
                                            ) : (
                                                <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-cyan-50 text-sm font-semibold text-cyan-700">
                                                    {product.name.slice(0, 1).toUpperCase()}
                                                </div>
                                            )}
                                            <p
                                                className="mt-2.5 truncate text-[13px] font-medium text-slate-800"
                                                title={product.name}
                                            >
                                                {product.name}
                                            </p>
                                            <p className="truncate text-[10px] text-slate-400">
                                                {product.category ?? product.sku}
                                            </p>
                                            {product.has_expired && (
                                                <p className="truncate text-[10px] font-semibold text-rose-700">
                                                    Cek tanggal: ada yang lewat
                                                </p>
                                            )}
                                            <div className="mt-1.5 flex items-center justify-between gap-2">
                                                <p className="text-sm font-semibold text-slate-900 tabular-nums">
                                                    {rupiah(product.price)}
                                                </p>
                                                <span
                                                    className={`flex h-6 min-w-6 items-center justify-center rounded-lg px-1 text-[11px] font-bold transition ${qty > 0 ? 'bg-cyan-600 text-white shadow-[0_4px_10px_-4px_rgba(8,145,178,0.8)]' : soldOut ? 'border border-slate-200 bg-white text-slate-300' : 'border border-slate-200 bg-white text-slate-400 group-hover:border-cyan-400 group-hover:text-cyan-600'}`}
                                                >
                                                    {qty > 0 ? qty : '+'}
                                                </span>
                                            </div>
                                            {product.modifier_groups.length > 0 && (
                                                <p className="mt-1 text-[10px] font-medium text-cyan-600">
                                                    Punya varian/tambahan
                                                </p>
                                            )}
                                        </button>
                                    );
                                })}
                            </div>
                        )}
                    </div>
                </div>

                {mobileCartOpen && (
                    <div
                        className="fixed inset-0 z-30 bg-slate-900/40 backdrop-blur-sm lg:hidden"
                        onClick={() => setMobileCartOpen(false)}
                    />
                )}

                <div
                    className={`fixed inset-y-0 right-0 z-40 w-[92%] max-w-sm bg-slate-50 p-3 transition-transform duration-300 lg:static lg:z-auto lg:w-auto lg:max-w-none lg:bg-transparent lg:p-0 lg:transition-none ${mobileCartOpen ? 'translate-x-0' : 'translate-x-full lg:translate-x-0'}`}
                >
                    <div className={`${cardClass} flex h-full w-full flex-col overflow-hidden`}>
                        <div className="flex items-center justify-between border-b border-slate-100 px-3.5 py-2.5">
                            <div className="flex items-center gap-2">
                                <span className="relative text-slate-600">
                                    <Icon name="cart" className="h-4 w-4" />
                                    {itemCount > 0 && (
                                        <span className="absolute -top-1.5 -right-2 flex h-3.5 min-w-3.5 items-center justify-center rounded-full bg-cyan-600 px-1 text-[9px] leading-none font-bold text-white">
                                            {itemCount}
                                        </span>
                                    )}
                                </span>
                                <span className="text-[13px] font-semibold text-slate-800">Keranjang</span>
                                {activeBill && (
                                    <span className="truncate rounded-full bg-cyan-50 px-1.5 py-0.5 text-[9px] font-semibold text-cyan-700">
                                        {activeBill.code}
                                    </span>
                                )}
                            </div>
                            <div className="flex items-center gap-1">
                                <button
                                    type="button"
                                    onClick={() => setBillsOpen(true)}
                                    title="Pesanan terbuka"
                                    className="inline-flex h-7 items-center gap-1 rounded-md border border-slate-200 px-2 text-[10px] font-semibold text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                                >
                                    <Icon name="receipt" className="h-3 w-3" /> {openBills.length}
                                </button>
                                {cart.length > 0 && (
                                    <button
                                        type="button"
                                        onClick={clearCart}
                                        title="Kosongkan keranjang"
                                        className="flex h-7 w-7 items-center justify-center rounded-md text-slate-400 transition hover:bg-slate-100 hover:text-rose-600"
                                    >
                                        <Icon name="trash" className="h-3.5 w-3.5" />
                                    </button>
                                )}
                                <button
                                    type="button"
                                    title="Tutup"
                                    onClick={() => setMobileCartOpen(false)}
                                    className="flex h-7 w-7 items-center justify-center rounded-md text-xs text-slate-400 transition hover:bg-slate-100 hover:text-slate-600 lg:hidden"
                                >
                                    ×
                                </button>
                            </div>
                        </div>

                        <div className="min-h-0 flex-1 overflow-y-auto">
                            <div className="space-y-1.5 border-b border-slate-100 px-3.5 py-2.5">
                                <div className="grid grid-cols-3 gap-1 rounded-lg bg-slate-100 p-1">
                                    {orderTypes.map((type) => (
                                        <button
                                            key={type.value}
                                            type="button"
                                            onClick={() => setOrderType(type.value)}
                                            className={`rounded-md px-1 py-1 text-[10px] font-semibold transition ${orderType === type.value ? 'bg-white text-cyan-700 shadow-sm' : 'text-slate-500 hover:text-slate-700'}`}
                                        >
                                            {type.label}
                                        </button>
                                    ))}
                                </div>
                                <div
                                    className={`grid gap-1.5 ${orderType === 'dine_in' ? 'grid-cols-2' : 'grid-cols-1'}`}
                                >
                                    {orderType === 'dine_in' &&
                                        (tables.length > 0 ? (
                                            <select
                                                value={tableNumber}
                                                onChange={(event) => setTableNumber(event.target.value)}
                                                className={smallInput}
                                            >
                                                <option value="">Pilih meja</option>
                                                {tables.map((table) => (
                                                    <option key={table.number} value={table.number}>
                                                        Meja {table.number}
                                                        {table.capacity ? ` (${table.capacity})` : ''}
                                                    </option>
                                                ))}
                                            </select>
                                        ) : (
                                            <input
                                                type="text"
                                                value={tableNumber}
                                                onChange={(event) => setTableNumber(event.target.value)}
                                                maxLength={20}
                                                placeholder="No. meja"
                                                className={smallInput}
                                            />
                                        ))}
                                    <input
                                        type="text"
                                        value={customerName}
                                        onChange={(event) => setCustomerName(event.target.value)}
                                        maxLength={100}
                                        placeholder={orderType === 'delivery' ? 'Nama penerima' : 'Nama pelanggan'}
                                        className={smallInput}
                                    />
                                </div>
                                <input
                                    type="text"
                                    value={orderNote}
                                    onChange={(event) => setOrderNote(event.target.value)}
                                    maxLength={255}
                                    placeholder="Catatan pesanan (mis. tanpa sambal)"
                                    className={smallInput}
                                />

                                {customer ? (
                                    <div className="flex items-center justify-between gap-2 rounded-md border border-cyan-200 bg-cyan-50/70 px-2 py-1">
                                        <div className="min-w-0 text-[11px] leading-tight">
                                            <p className="truncate font-semibold text-cyan-800">{customer.name}</p>
                                            <p className="text-[10px] text-cyan-700">
                                                {(customer.phone || 'Tanpa no. HP') + ' · ' + customer.points + ' poin'}
                                                {customer.debt > 0 && ` · kasbon ${rupiah(customer.debt)}`}
                                            </p>
                                        </div>
                                        <button
                                            type="button"
                                            title="Lepas pelanggan"
                                            onClick={() => {
                                                setCustomer(null);
                                                setRedeemPoints(0);
                                            }}
                                            className="flex h-6 w-6 shrink-0 items-center justify-center rounded text-cyan-700 hover:bg-cyan-100"
                                        >
                                            ×
                                        </button>
                                    </div>
                                ) : (
                                    <div className="relative">
                                        <input
                                            type="text"
                                            value={customerQuery}
                                            onChange={(event) => setCustomerQuery(event.target.value)}
                                            placeholder="Cari member (nama / no. HP)"
                                            className={smallInput}
                                        />
                                        {customerQuery.trim() !== '' && (
                                            <div className="absolute inset-x-0 top-full z-20 mt-1 max-h-56 overflow-y-auto rounded-md border border-slate-200 bg-white shadow-lg">
                                                {customerResults.map((result) => (
                                                    <button
                                                        key={result.id}
                                                        type="button"
                                                        onClick={() => selectCustomer(result)}
                                                        className="flex w-full items-center justify-between gap-2 px-2 py-1.5 text-left text-[11px] hover:bg-slate-50"
                                                    >
                                                        <span className="min-w-0">
                                                            <span className="block truncate font-medium text-slate-800">
                                                                {result.name}
                                                            </span>
                                                            <span className="block text-[10px] text-slate-400">
                                                                {result.phone || 'Tanpa no. HP'}
                                                            </span>
                                                        </span>
                                                        <span className="shrink-0 text-[10px] font-semibold text-cyan-700">
                                                            {result.points} poin
                                                        </span>
                                                    </button>
                                                ))}
                                                <button
                                                    type="button"
                                                    onClick={quickAddCustomer}
                                                    className="flex w-full items-center gap-1 border-t border-slate-100 px-2 py-1.5 text-left text-[11px] font-semibold text-cyan-700 hover:bg-cyan-50"
                                                >
                                                    <Icon name="plus" className="h-3 w-3" /> Tambah pelanggan baru:{' '}
                                                    {customerQuery.trim()}
                                                </button>
                                            </div>
                                        )}
                                        {customerError && (
                                            <p className="mt-1 text-[10px] text-rose-600">{customerError}</p>
                                        )}
                                    </div>
                                )}
                            </div>

                            {cart.length === 0 ? (
                                <div className="flex flex-col items-center justify-center gap-1.5 p-8 text-center">
                                    <Icon name="cart" className="h-8 w-8 text-slate-300" />
                                    <p className="text-xs font-medium text-slate-400">
                                        Pilih produk untuk mulai transaksi
                                    </p>
                                </div>
                            ) : (
                                <div className="space-y-1.5 px-2.5 py-2">
                                    {cart.map((item) => (
                                        <div
                                            key={item.lineId}
                                            className="rounded-lg border border-slate-100 bg-slate-50/70 p-1.5"
                                        >
                                            <div className="flex items-center gap-2">
                                                <div className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md border border-slate-200 bg-white text-[11px] font-semibold text-slate-600">
                                                    {item.name.slice(0, 1).toUpperCase()}
                                                </div>
                                                <div className="min-w-0 flex-1 leading-tight">
                                                    <p className="truncate text-xs font-medium text-slate-800">
                                                        {item.name}
                                                    </p>
                                                    {item.modifierLabel && (
                                                        <p className="truncate text-[10px] text-cyan-700">
                                                            {item.modifierLabel}
                                                        </p>
                                                    )}
                                                    <p className="text-[10px] text-slate-400 tabular-nums">
                                                        {rupiah(item.price)}
                                                        {item.wholesaleMinQty !== null &&
                                                            cartQty(item.productId) >= item.wholesaleMinQty && (
                                                                <span className="font-semibold text-emerald-700">
                                                                    {' '}
                                                                    harga grosir
                                                                </span>
                                                            )}
                                                    </p>
                                                </div>
                                                <div className="flex shrink-0 items-center gap-1">
                                                    <button
                                                        type="button"
                                                        onClick={() => changeQty(item, -1)}
                                                        className="flex h-6 w-6 items-center justify-center rounded-md border border-slate-200 bg-white text-slate-500 transition hover:bg-slate-100 hover:text-slate-700"
                                                    >
                                                        <Icon name="minus" className="h-3 w-3" />
                                                    </button>
                                                    <span className="w-5 text-center text-xs font-semibold text-slate-800 tabular-nums">
                                                        {item.qty}
                                                    </span>
                                                    <button
                                                        type="button"
                                                        onClick={() => changeQty(item, 1)}
                                                        className="flex h-6 w-6 items-center justify-center rounded-md border border-slate-200 bg-white text-slate-500 transition hover:bg-slate-100 hover:text-slate-700"
                                                    >
                                                        <Icon name="plus" className="h-3 w-3" />
                                                    </button>
                                                </div>
                                            </div>
                                            <div className="mt-1 flex items-center justify-between gap-1.5 pl-9">
                                                <span className="text-[10px] text-slate-400 tabular-nums">
                                                    Netto{' '}
                                                    <span className="font-medium text-slate-600">
                                                        {rupiah(lineTotal(item) - lineDiscount(item))}
                                                    </span>
                                                </span>
                                                <div className="flex items-center gap-1">
                                                    <span className="text-[10px] text-slate-400">Diskon</span>
                                                    <input
                                                        type="text"
                                                        inputMode="numeric"
                                                        placeholder="0"
                                                        value={item.discountValue || ''}
                                                        onChange={(event) =>
                                                            updateItem(item.lineId, {
                                                                discountValue: Math.max(
                                                                    Number(event.target.value.replace(/[^0-9]/g, '')) ||
                                                                        0,
                                                                    0,
                                                                ),
                                                            })
                                                        }
                                                        className={currencyInput}
                                                    />
                                                    <button
                                                        type="button"
                                                        title="Ganti mode diskon item (Rp / %)"
                                                        onClick={() =>
                                                            updateItem(item.lineId, {
                                                                discountMode:
                                                                    item.discountMode === 'nominal'
                                                                        ? 'percent'
                                                                        : 'nominal',
                                                            })
                                                        }
                                                        className="h-6 min-w-6 rounded-md border border-slate-200 bg-slate-50 px-1 text-[9px] font-semibold text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                                                    >
                                                        {item.discountMode === 'nominal' ? 'Rp' : '%'}
                                                    </button>
                                                </div>
                                            </div>
                                            <div className="mt-1 pl-9">
                                                <input
                                                    type="text"
                                                    value={item.note}
                                                    onChange={(event) =>
                                                        updateItem(item.lineId, { note: event.target.value })
                                                    }
                                                    maxLength={255}
                                                    placeholder="Catatan item (mis. tanpa es)"
                                                    className="h-6 w-full rounded-md border border-slate-200 bg-white px-1.5 text-[10px] text-slate-600 outline-none focus:border-cyan-500"
                                                />
                                            </div>
                                        </div>
                                    ))}
                                </div>
                            )}
                        </div>

                        <div className="border-t border-slate-100 px-3.5 py-3">
                            <div className="space-y-1 border-b border-slate-100 pb-2.5">
                                <div className="flex items-center justify-between">
                                    <span className="text-[11px] font-semibold tracking-wide text-slate-500 uppercase">
                                        Subtotal
                                    </span>
                                    <span className="text-xs font-semibold text-slate-700 tabular-nums">
                                        {rupiah(subtotal)}
                                    </span>
                                </div>
                                {itemDiscountTotal > 0 && (
                                    <div className="flex items-center justify-between">
                                        <span className="text-[10px] font-medium text-slate-400">
                                            Setelah diskon item
                                        </span>
                                        <span className="text-[11px] font-semibold text-slate-600 tabular-nums">
                                            {rupiah(netSubtotal)}
                                        </span>
                                    </div>
                                )}
                                <div
                                    className={`grid grid-cols-2 gap-2 pt-1 ${cart.length === 0 ? 'pointer-events-none opacity-50' : ''}`}
                                >
                                    <div>
                                        <label className="mb-0.5 block text-[10px] font-medium text-slate-500">
                                            Diskon transaksi
                                        </label>
                                        <div className="flex gap-1">
                                            <input
                                                type="text"
                                                inputMode="numeric"
                                                placeholder="0"
                                                value={discountValue || ''}
                                                onChange={(event) =>
                                                    setDiscountValue(
                                                        Number(event.target.value.replace(/[^0-9]/g, '')) || 0,
                                                    )
                                                }
                                                className="h-7 w-full rounded-md border border-slate-200 bg-white px-1.5 text-right text-[11px] font-medium text-slate-800 tabular-nums outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15"
                                            />
                                            <button
                                                type="button"
                                                title="Ganti mode diskon (Rp / %)"
                                                onClick={() =>
                                                    setDiscountMode(discountMode === 'nominal' ? 'percent' : 'nominal')
                                                }
                                                className="h-7 min-w-8 rounded-md border border-slate-200 bg-slate-50 px-1.5 text-[10px] font-semibold text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                                            >
                                                {discountMode === 'nominal' ? 'Rp' : '%'}
                                            </button>
                                        </div>
                                    </div>
                                    <div>
                                        <label className="mb-0.5 block text-[10px] font-medium text-slate-500">
                                            PPN (%)
                                        </label>
                                        <input
                                            type="number"
                                            min={0}
                                            max={100}
                                            step={0.1}
                                            value={taxRate}
                                            onChange={(event) =>
                                                setTaxRate(Math.min(Math.max(Number(event.target.value) || 0, 0), 100))
                                            }
                                            className="h-7 w-full rounded-md border border-slate-200 bg-white px-1.5 text-right text-[11px] font-medium text-slate-800 tabular-nums outline-none focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15"
                                        />
                                    </div>
                                </div>

                                {itemDiscountTotal > 0 && (
                                    <div className="flex justify-between text-[11px] font-medium text-rose-600">
                                        <span>Diskon item</span>
                                        <span className="tabular-nums">- {rupiah(itemDiscountTotal)}</span>
                                    </div>
                                )}
                                {transactionDiscount > 0 && (
                                    <div className="flex justify-between text-[11px] font-medium text-rose-600">
                                        <span>Diskon{discountMode === 'percent' && <> ({discountValue}%)</>}</span>
                                        <span className="tabular-nums">- {rupiah(transactionDiscount)}</span>
                                    </div>
                                )}

                                <div className="pt-1">
                                    {voucher ? (
                                        <div className="space-y-0.5">
                                            <div className="flex items-center justify-between gap-2 text-[11px] font-medium text-violet-700">
                                                <span className="flex min-w-0 items-center gap-1">
                                                    <span className="truncate font-mono">{voucher.code}</span>
                                                    <button
                                                        type="button"
                                                        title="Lepas voucher"
                                                        onClick={() => {
                                                            setVoucher(null);
                                                            setVoucherError('');
                                                        }}
                                                        className="text-slate-400 hover:text-rose-600"
                                                    >
                                                        ×
                                                    </button>
                                                </span>
                                                <span className="tabular-nums">
                                                    {voucherShortfall
                                                        ? `min. ${rupiah(voucher.min_spend)}`
                                                        : voucherDiscount > 0
                                                          ? `- ${rupiah(voucherDiscount)}`
                                                          : '—'}
                                                </span>
                                            </div>
                                            {voucherShortfall && (
                                                <p className="text-[10px] text-rose-600">
                                                    Belanja belum mencapai minimal voucher.
                                                </p>
                                            )}
                                        </div>
                                    ) : (
                                        <div className="flex gap-1">
                                            <input
                                                type="text"
                                                value={voucherCode}
                                                onChange={(event) => setVoucherCode(event.target.value.toUpperCase())}
                                                onKeyDown={(event) => {
                                                    if (event.key === 'Enter') {
                                                        event.preventDefault();
                                                        void applyVoucher();
                                                    }
                                                }}
                                                maxLength={32}
                                                placeholder="Kode voucher"
                                                className="h-7 min-w-0 flex-1 rounded-md border border-slate-200 bg-white px-2 font-mono text-[11px] text-slate-700 uppercase outline-none focus:border-cyan-500"
                                            />
                                            <button
                                                type="button"
                                                onClick={applyVoucher}
                                                disabled={voucherCode.trim() === '' || cart.length === 0}
                                                className="h-7 rounded-md border border-slate-200 bg-white px-2 text-[11px] font-semibold text-slate-600 transition hover:border-cyan-400 hover:text-cyan-700 disabled:opacity-40"
                                            >
                                                Pakai
                                            </button>
                                        </div>
                                    )}
                                    {voucherError && <p className="mt-0.5 text-[10px] text-rose-600">{voucherError}</p>}
                                </div>

                                {customer && pointValue > 0 && customer.points > 0 && (
                                    <div className="flex items-center justify-between gap-2 text-[11px] font-medium text-cyan-700">
                                        <span className="flex items-center gap-1">
                                            Tukar poin
                                            <input
                                                type="text"
                                                inputMode="numeric"
                                                placeholder="0"
                                                value={redeemPoints || ''}
                                                onChange={(event) =>
                                                    setRedeemPoints(
                                                        Math.min(
                                                            Number(event.target.value.replace(/[^0-9]/g, '')) || 0,
                                                            maxRedeemablePoints,
                                                        ),
                                                    )
                                                }
                                                className="h-6 w-14 rounded-md border border-cyan-200 bg-white px-1 text-right text-[10px] text-slate-700 tabular-nums outline-none focus:border-cyan-500"
                                            />
                                            <span className="text-[10px] text-slate-400">
                                                maks {maxRedeemablePoints}
                                            </span>
                                        </span>
                                        {pointsDiscount > 0 && (
                                            <span className="tabular-nums">- {rupiah(pointsDiscount)}</span>
                                        )}
                                    </div>
                                )}

                                {tax > 0 && (
                                    <div className="flex justify-between text-[11px] font-medium text-slate-500">
                                        <span>PPN {taxRate}%</span>
                                        <span className="tabular-nums">{rupiah(tax)}</span>
                                    </div>
                                )}
                            </div>

                            <div className="mt-2 flex items-center justify-between">
                                <span className="text-[11px] font-semibold tracking-wide text-slate-500 uppercase">
                                    Total
                                </span>
                                <span className="text-base font-semibold text-slate-900 tabular-nums">
                                    {rupiah(total)}
                                </span>
                            </div>

                            <div
                                className={`mt-2 space-y-1.5 ${cart.length === 0 ? 'pointer-events-none opacity-50' : ''}`}
                            >
                                {payments.map((payment, index) => (
                                    <div key={index} className="rounded-lg border border-slate-200 bg-slate-50/70 p-2">
                                        <div className="flex items-center gap-1.5">
                                            <select
                                                value={payment.method}
                                                onChange={(event) =>
                                                    updatePayment(index, { method: event.target.value })
                                                }
                                                className="h-7 min-w-0 flex-1 rounded-md border border-slate-200 bg-white px-1.5 text-[11px] font-medium text-slate-700 outline-none focus:border-cyan-500"
                                            >
                                                {paymentMethods.map((method) => (
                                                    <option key={method.value} value={method.value}>
                                                        {method.label}
                                                    </option>
                                                ))}
                                            </select>
                                            <div className="flex items-center gap-1">
                                                <span className="text-[10px] font-medium text-slate-400">Rp</span>
                                                <input
                                                    type="text"
                                                    inputMode="numeric"
                                                    placeholder="0"
                                                    disabled={payments.length === 1 && payment.method !== 'cash'}
                                                    value={paymentAmount(payment) || ''}
                                                    onChange={(event) =>
                                                        updatePayment(index, {
                                                            amount:
                                                                Number(event.target.value.replace(/[^0-9]/g, '')) || 0,
                                                        })
                                                    }
                                                    className="h-7 w-24 rounded-md border border-slate-200 bg-white px-2 text-right text-[12px] font-semibold text-slate-900 tabular-nums outline-none transition focus:border-cyan-500 focus:ring-2 focus:ring-cyan-500/15 disabled:bg-slate-50 disabled:text-slate-500"
                                                />
                                            </div>
                                            {payments.length > 1 && (
                                                <button
                                                    type="button"
                                                    onClick={() => removePayment(index)}
                                                    title="Hapus metode pembayaran"
                                                    className="flex h-7 w-6 shrink-0 items-center justify-center rounded-md text-sm text-slate-400 transition hover:bg-white hover:text-rose-600"
                                                >
                                                    ×
                                                </button>
                                            )}
                                        </div>

                                        {payments.length === 1 && payment.method === 'cash' && (
                                            <div className="mt-1.5 grid grid-cols-5 gap-1">
                                                <button
                                                    type="button"
                                                    disabled={cart.length === 0}
                                                    onClick={() => updatePayment(index, { amount: total })}
                                                    className="h-7 rounded-md border border-cyan-600 bg-cyan-600 px-0.5 text-[10px] font-semibold text-white transition hover:bg-cyan-700 disabled:cursor-not-allowed disabled:opacity-40"
                                                >
                                                    Pas
                                                </button>
                                                {quickCash.map((money) => (
                                                    <button
                                                        key={money}
                                                        type="button"
                                                        onClick={() =>
                                                            updatePayment(index, {
                                                                amount: (payment.amount || 0) + money,
                                                            })
                                                        }
                                                        className="h-7 rounded-md border border-slate-200 bg-white px-0.5 text-[10px] font-medium text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                                                    >
                                                        +{number(money)}
                                                    </button>
                                                ))}
                                            </div>
                                        )}

                                        {payments.length === 1 && payment.method !== 'cash' && (
                                            <p className="mt-1.5 text-[10px] text-slate-500">
                                                {payment.method === 'credit'
                                                    ? 'Dicatat sebagai utang pelanggan sebesar total.'
                                                    : 'Non-tunai: uang pas sebesar total.'}
                                            </p>
                                        )}
                                    </div>
                                ))}

                                <button
                                    type="button"
                                    onClick={addPayment}
                                    className="h-7 w-full rounded-md border border-dashed border-slate-300 bg-white text-[10px] font-semibold text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                                >
                                    + Tambah pembayaran (split)
                                </button>
                            </div>

                            {cart.length > 0 && needsCustomer && (
                                <div className="mt-2 rounded-lg border border-amber-200 bg-amber-50 px-2.5 py-2 text-center text-[11px] font-semibold text-amber-800">
                                    Pilih pelanggan di atas dulu untuk mencatat kasbon.
                                </div>
                            )}
                            {cart.length > 0 && nonCashTotal > total && (
                                <div className="mt-2 rounded-lg border border-rose-200 bg-rose-50 px-2.5 py-2 text-center text-[11px] font-semibold text-rose-700">
                                    Pembayaran non-tunai melebihi total belanja.
                                </div>
                            )}
                            {cart.length > 0 && nonCashTotal <= total && paidTotal > 0 && paidTotal < total && (
                                <div className="mt-2 rounded-lg border border-rose-200 bg-rose-50 px-2.5 py-2 text-center text-[11px] font-semibold text-rose-700">
                                    Kurang {rupiah(total - paidTotal)}
                                </div>
                            )}
                            {cart.length > 0 && paidTotal >= total && nonCashTotal <= total && (
                                <div className="mt-2 flex items-center justify-between rounded-lg border border-emerald-200 bg-emerald-50 px-2.5 py-2">
                                    <span className="text-[11px] font-semibold tracking-wide text-emerald-700 uppercase">
                                        {change > 0 ? 'Kembalian' : usesCredit ? 'Jadi kasbon' : 'Uang pas'}
                                    </span>
                                    <span className="text-[13px] font-semibold text-emerald-700 tabular-nums">
                                        {rupiah(usesCredit && change === 0 ? creditTotal : change)}
                                    </span>
                                </div>
                            )}

                            {errors.length > 0 && (
                                <ul className="mt-2 space-y-0.5 rounded-lg border border-rose-200 bg-rose-50 px-2.5 py-2 text-[10px] font-medium text-rose-700">
                                    {errors.map((message) => (
                                        <li key={message}>{message}</li>
                                    ))}
                                </ul>
                            )}

                            {cart.length > 0 && (
                                <button
                                    type="button"
                                    onClick={saveBill}
                                    disabled={savingBill}
                                    className="mt-2.5 flex h-9 w-full items-center justify-center gap-1.5 rounded-xl border border-cyan-300 bg-white text-xs font-semibold text-cyan-700 transition hover:bg-cyan-50 disabled:opacity-50"
                                >
                                    {savingBill
                                        ? 'Menyimpan...'
                                        : activeBill
                                          ? `Perbarui Pesanan ${activeBill.code}`
                                          : 'Simpan Pesanan (belum bayar)'}
                                </button>
                            )}

                            <button
                                type="button"
                                onClick={submit}
                                disabled={!canSubmit || submitting}
                                className={`mt-2.5 flex h-10 w-full items-center justify-center gap-2 rounded-xl text-[13px] font-semibold transition ${canSubmit && !submitting ? 'bg-cyan-600 text-white shadow-[0_2px_4px_rgba(8,145,178,0.25),0_12px_20px_-12px_rgba(8,145,178,0.6)] hover:bg-cyan-700' : 'cursor-not-allowed bg-slate-200 text-slate-400'}`}
                            >
                                {submitting ? 'Memproses...' : activeBill ? 'Bayar Pesanan' : 'Bayar'}
                            </button>

                            {activeBill && (
                                <button
                                    type="button"
                                    onClick={() => {
                                        resetSale();
                                        router.reload({ only: ['openBills'] });
                                    }}
                                    className="mt-1.5 w-full text-center text-[10px] font-semibold text-slate-400 hover:text-slate-600"
                                >
                                    Batalkan edit {activeBill.code}
                                </button>
                            )}
                        </div>
                    </div>
                </div>

                <button
                    type="button"
                    onClick={() => setMobileCartOpen(true)}
                    className="fixed right-3 bottom-16 z-20 flex h-11 w-11 items-center justify-center rounded-full bg-cyan-600 text-white shadow-lg shadow-cyan-600/25 lg:hidden"
                >
                    <span className="relative">
                        <Icon name="cart" className="h-5 w-5" />
                        {itemCount > 0 && (
                            <span className="absolute -top-1.5 -right-2 flex h-4 min-w-4 items-center justify-center rounded-full bg-white px-1 text-[10px] font-bold text-cyan-600">
                                {itemCount}
                            </span>
                        )}
                    </span>
                </button>
            </div>

            {modifierTarget && (
                <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 p-4 backdrop-blur-sm">
                    <div className="flex max-h-[90vh] w-full max-w-sm flex-col overflow-hidden rounded-xl bg-white shadow-xl">
                        <div className="border-b border-slate-100 px-4 py-3">
                            <h2 className="text-[13px] font-semibold tracking-tight text-slate-900">
                                {modifierTarget.name}
                            </h2>
                            <p className="text-[11px] text-slate-400">Harga dasar {rupiah(modifierTarget.price)}</p>
                        </div>
                        <div className="min-h-0 flex-1 space-y-3 overflow-y-auto px-4 py-3">
                            {modifierTarget.modifier_groups.map((group) => {
                                const selected = modifierSelection[group.id] ?? [];
                                return (
                                    <div key={group.id}>
                                        <div className="mb-1 flex items-center justify-between">
                                            <p className="text-xs font-semibold text-slate-700">{group.name}</p>
                                            <span
                                                className={`text-[10px] font-medium ${group.is_required && selected.length === 0 ? 'text-rose-600' : 'text-slate-400'}`}
                                            >
                                                {(group.is_multiple ? 'Pilih beberapa' : 'Pilih satu') +
                                                    (group.is_required ? ' · wajib' : ' · opsional')}
                                            </span>
                                        </div>
                                        <div className="space-y-1">
                                            {group.options.map((option) => (
                                                <button
                                                    key={option.id}
                                                    type="button"
                                                    onClick={() => toggleModifier(group, option)}
                                                    className={`flex w-full items-center justify-between rounded-lg border px-2.5 py-2 text-left text-xs transition ${selected.includes(option.id) ? 'border-cyan-500 bg-cyan-50 text-cyan-800' : 'border-slate-200 text-slate-700 hover:border-cyan-300'}`}
                                                >
                                                    <span className="font-medium">{option.name}</span>
                                                    <span className="text-slate-500 tabular-nums">
                                                        {option.price > 0 ? `+${rupiah(option.price)}` : 'Gratis'}
                                                    </span>
                                                </button>
                                            ))}
                                        </div>
                                    </div>
                                );
                            })}
                        </div>
                        <div className="flex items-center gap-2 border-t border-slate-100 px-4 py-3">
                            <button
                                type="button"
                                onClick={() => setModifierTarget(null)}
                                className="inline-flex h-9 flex-1 items-center justify-center rounded-lg border border-slate-200 bg-white text-xs font-semibold text-slate-600 transition hover:border-cyan-300"
                            >
                                Batal
                            </button>
                            <button
                                type="button"
                                disabled={!modifierSelectionValid(modifierTarget)}
                                onClick={confirmModifiers}
                                className="inline-flex h-9 flex-1 items-center justify-center rounded-lg bg-cyan-600 text-xs font-semibold text-white transition hover:bg-cyan-700 disabled:cursor-not-allowed disabled:opacity-40"
                            >
                                Tambah · {rupiah(modifierTarget.price + modifierExtra(modifierTarget))}
                            </button>
                        </div>
                    </div>
                </div>
            )}

            {receipt && (
                <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 p-4 backdrop-blur-sm">
                    <div className="w-full max-w-[340px] overflow-hidden rounded-xl bg-white shadow-xl">
                        <div className="p-4">
                            <div className="text-center">
                                <span className="mx-auto flex h-9 w-9 items-center justify-center rounded-full bg-emerald-50 text-emerald-600">
                                    <Icon name="check" className="h-4 w-4" />
                                </span>
                                <h2 className="mt-2 text-[13px] font-semibold tracking-tight text-slate-900">
                                    Transaksi Berhasil
                                </h2>
                                <p className="mt-0.5 text-[11px] text-slate-400">Struk pembayaran</p>
                            </div>
                            <div className="mt-3 flex justify-between font-mono text-[10px] text-slate-400">
                                <span>No: {receipt.receipt_no}</span>
                                <span>{receipt.date}</span>
                            </div>
                            <div className="mt-1 font-mono text-[10px] text-slate-500">{receipt.order_label}</div>
                            {receipt.order_note && (
                                <div className="mt-0.5 font-mono text-[10px] text-slate-400">
                                    Catatan: {receipt.order_note}
                                </div>
                            )}
                            <hr className="my-2 border-dashed border-slate-200" />
                            <table className="w-full text-[11px]">
                                <tbody className="text-slate-600">
                                    {receipt.items.map((item, index) => (
                                        <tr key={index} className="align-top">
                                            <td className="py-1">
                                                <span className="font-medium text-slate-800">{item.name}</span>
                                                <br />
                                                <small className="text-slate-400 tabular-nums">
                                                    {rupiah(item.price)} x {item.qty}
                                                </small>
                                                {item.modifiers && (
                                                    <div>
                                                        <small className="text-cyan-700">+ {item.modifiers}</small>
                                                    </div>
                                                )}
                                                {item.note && (
                                                    <div>
                                                        <small className="text-slate-400">Catatan: {item.note}</small>
                                                    </div>
                                                )}
                                                {item.discount > 0 && (
                                                    <div>
                                                        <small className="text-rose-500 tabular-nums">
                                                            Diskon - {rupiah(item.discount)}
                                                        </small>
                                                    </div>
                                                )}
                                            </td>
                                            <td className="py-1 text-right whitespace-nowrap tabular-nums">
                                                {rupiah(item.net_subtotal)}
                                            </td>
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                            <hr className="my-2 border-dashed border-slate-200" />
                            <div className="space-y-1 text-[11px] font-medium text-slate-600">
                                <div className="flex justify-between">
                                    <span>Subtotal</span>
                                    <span className="tabular-nums">{rupiah(receipt.subtotal)}</span>
                                </div>
                                {receipt.discount > 0 && (
                                    <div className="flex justify-between text-rose-600">
                                        <span>Total diskon</span>
                                        <span className="tabular-nums">- {rupiah(receipt.discount)}</span>
                                    </div>
                                )}
                                {receipt.voucher_discount > 0 && (
                                    <div className="flex justify-between text-[10px] text-violet-700">
                                        <span>termasuk voucher {receipt.voucher_code}</span>
                                        <span className="tabular-nums">{rupiah(receipt.voucher_discount)}</span>
                                    </div>
                                )}
                                {receipt.points_discount > 0 && (
                                    <div className="flex justify-between text-[10px] text-cyan-700">
                                        <span>termasuk tukar {receipt.points_redeemed} poin</span>
                                        <span className="tabular-nums">{rupiah(receipt.points_discount)}</span>
                                    </div>
                                )}
                                {receipt.tax > 0 && (
                                    <div className="flex justify-between">
                                        <span>PPN {receipt.tax_rate}%</span>
                                        <span className="tabular-nums">{rupiah(receipt.tax)}</span>
                                    </div>
                                )}
                                <div className="flex justify-between border-t border-dashed border-slate-200 pt-1">
                                    <span>Total</span>
                                    <span className="tabular-nums">{rupiah(receipt.total)}</span>
                                </div>
                                {receipt.payments.length > 1 ? (
                                    receipt.payments.map((payment, index) => (
                                        <div key={index} className="flex justify-between">
                                            <span>{payment.method_label}</span>
                                            <span className="tabular-nums">{rupiah(payment.amount)}</span>
                                        </div>
                                    ))
                                ) : (
                                    <div className="flex justify-between">
                                        <span>{receipt.payment_method_label}</span>
                                        <span className="tabular-nums">{rupiah(receipt.cash)}</span>
                                    </div>
                                )}
                                {receipt.change > 0 && (
                                    <div className="flex justify-between text-xs font-semibold text-emerald-700">
                                        <span>Kembalian</span>
                                        <span className="tabular-nums">{rupiah(receipt.change)}</span>
                                    </div>
                                )}
                                {receipt.customer && (
                                    <div className="mt-1 rounded-md bg-cyan-50 px-2 py-1 text-[10px] text-cyan-800">
                                        <span>
                                            {receipt.customer.name}
                                            {receipt.points_earned > 0 && ` · +${receipt.points_earned} poin`}
                                        </span>
                                        <span className="block">Saldo poin: {receipt.customer.points}</span>
                                        {receipt.customer.debt > 0 && (
                                            <span className="block font-semibold">
                                                Sisa kasbon: {rupiah(receipt.customer.debt)}
                                            </span>
                                        )}
                                    </div>
                                )}
                            </div>
                        </div>
                        <a
                            href={whatsappUrl(
                                receipt.customer?.phone ?? null,
                                receiptMessage({
                                    storeName,
                                    receiptNo: receipt.receipt_no,
                                    date: receipt.date,
                                    items: receipt.items.map((item) => ({
                                        name: item.name,
                                        qty: item.qty,
                                        total: item.subtotal,
                                    })),
                                    discount: receipt.discount,
                                    tax: receipt.tax,
                                    total: receipt.total,
                                    payments: receipt.payments.map((payment) => ({
                                        label: payment.method_label,
                                        amount: payment.amount,
                                    })),
                                    change: receipt.change,
                                }),
                            )}
                            target="_blank"
                            rel="noopener"
                            className="mx-4 mb-2 flex h-9 items-center justify-center rounded-lg border border-emerald-200 bg-emerald-50 text-xs font-semibold text-emerald-700 transition hover:bg-emerald-100"
                        >
                            Kirim struk lewat WhatsApp
                        </a>
                        <div className="flex gap-2 p-4 pt-0">
                            <a
                                href={receipt.receipt_url}
                                target="_blank"
                                rel="noopener"
                                className="inline-flex h-9 flex-1 items-center justify-center gap-1.5 rounded-lg border border-slate-200 bg-white text-xs font-semibold text-slate-600 transition hover:border-cyan-300 hover:text-cyan-700"
                            >
                                <Icon name="printer" className="h-3.5 w-3.5" /> Cetak Struk
                            </a>
                            <button
                                type="button"
                                onClick={() => {
                                    setReceipt(null);
                                    setMobileCartOpen(false);
                                }}
                                className="inline-flex h-9 flex-1 items-center justify-center rounded-lg bg-cyan-600 text-xs font-semibold text-white transition hover:bg-cyan-700"
                            >
                                Transaksi Baru
                            </button>
                        </div>
                    </div>
                </div>
            )}

            {billsOpen && (
                <OpenBillsPanel
                    bills={openBills}
                    activeBillId={openBillId}
                    onClose={() => setBillsOpen(false)}
                    onLoad={loadBill}
                    onChanged={() => router.reload({ only: ['openBills'] })}
                />
            )}
        </AppLayout>
    );
}
