import { Head } from '@inertiajs/react';

import Icon from '../../components/Icon';
import ProductForm, { type BranchPrice, type ProductValues } from '../../components/ProductForm';
import AppLayout from '../../layouts/AppLayout';

export default function Edit({
    product,
    categoryOptions,
    branchPrices,
}: {
    product: ProductValues;
    categoryOptions: string[];
    branchPrices: BranchPrice[];
}) {
    return (
        <AppLayout title="Edit Produk">
            <Head title={`Edit ${product.name}`} />

            <div className="mb-3">
                <h2 className="flex items-center gap-2 text-[15px] font-semibold tracking-tight text-slate-900">
                    <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-cyan-50 text-cyan-600">
                        <Icon name="pencil" className="h-4 w-4" />
                    </span>
                    Edit Produk
                </h2>
                <p className="mt-0.5 text-xs text-slate-500">
                    {product.name} · <span className="font-mono">{product.sku}</span>
                </p>
            </div>

            <ProductForm
                product={product}
                categoryOptions={categoryOptions}
                branchPrices={branchPrices}
                action={`/products/${product.id}`}
                method="put"
            />
        </AppLayout>
    );
}
