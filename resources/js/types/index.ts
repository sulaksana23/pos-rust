export type AuthUser = {
    id: number;
    name: string;
    email: string;
    role: 'admin' | 'kasir';
    is_admin: boolean;
};

export type SharedProps = {
    version: string;
    /** Today in the shop's time zone, as YYYY-MM-DD. */
    today: string;
    storeName: string;
    name: string;
    auth: { user: AuthUser | null };
    status: string | null;
};

export type PaginationLink = {
    url: string | null;
    label: string;
    page?: number;
    active: boolean;
};

export type Paginator<T> = {
    data: T[];
    current_page: number;
    per_page: number;
    total: number;
    last_page: number;
    from: number | null;
    to: number | null;
    links: PaginationLink[];
    next_page_url: string | null;
    prev_page_url: string | null;
};
