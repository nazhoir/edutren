-- ACT-24: toko/koperasi (POS) multi-outlet terpisah dari keuangan.

CREATE TABLE pos_outlets (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(120) NOT NULL,
    kind VARCHAR(20) NOT NULL CHECK (kind IN ('KOPERASI', 'KANTIN', 'TOKO_KITAB', 'MINIMARKET')),
    location VARCHAR(200),
    manager_employee_id UUID REFERENCES mod_employees (id) ON DELETE SET NULL,
    opening_hours VARCHAR(120),
    status VARCHAR(16) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'CLOSED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pos_outlets ENABLE ROW LEVEL SECURITY;
ALTER TABLE pos_outlets FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pos_outlets ON pos_outlets
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE pos_categories (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(100) NOT NULL,
    description TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pos_categories ENABLE ROW LEVEL SECURITY;
ALTER TABLE pos_categories FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pos_categories ON pos_categories
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE pos_products (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    outlet_id UUID NOT NULL REFERENCES pos_outlets (id) ON DELETE RESTRICT,
    category_id UUID REFERENCES pos_categories (id) ON DELETE SET NULL,
    sku VARCHAR(50) NOT NULL,
    barcode VARCHAR(80),
    name VARCHAR(160) NOT NULL,
    unit VARCHAR(12) NOT NULL DEFAULT 'PCS' CHECK (unit IN ('PCS', 'PAK', 'BOTOL', 'BOX', 'KG', 'LUSIN', 'EKS')),
    cost_minor BIGINT NOT NULL DEFAULT 0 CHECK (cost_minor >= 0),
    price_minor BIGINT NOT NULL CHECK (price_minor >= 0),
    stock_qty INTEGER NOT NULL DEFAULT 0,
    min_stock INTEGER NOT NULL DEFAULT 5,
    is_consignment BOOLEAN NOT NULL DEFAULT FALSE,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, sku)
);

ALTER TABLE pos_products ENABLE ROW LEVEL SECURITY;
ALTER TABLE pos_products FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pos_products ON pos_products
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE pos_suppliers (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(160) NOT NULL,
    kind VARCHAR(20) NOT NULL CHECK (kind IN ('DISTRIBUTOR', 'PRODUSEN', 'KONSINYASI')),
    contact_name VARCHAR(120),
    phone VARCHAR(30),
    address TEXT,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pos_suppliers ENABLE ROW LEVEL SECURITY;
ALTER TABLE pos_suppliers FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pos_suppliers ON pos_suppliers
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE pos_purchases (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    purchase_number VARCHAR(50),
    outlet_id UUID NOT NULL REFERENCES pos_outlets (id) ON DELETE RESTRICT,
    supplier_id UUID NOT NULL REFERENCES pos_suppliers (id) ON DELETE RESTRICT,
    ordered_on DATE NOT NULL,
    received_on DATE,
    total_minor BIGINT NOT NULL DEFAULT 0 CHECK (total_minor >= 0),
    payment_status VARCHAR(16) NOT NULL DEFAULT 'UNPAID' CHECK (payment_status IN ('UNPAID', 'PAID')),
    status VARCHAR(16) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'ORDERED', 'RECEIVED', 'CANCELLED')),
    note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pos_purchases ENABLE ROW LEVEL SECURITY;
ALTER TABLE pos_purchases FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pos_purchases ON pos_purchases
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE pos_purchase_items (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    purchase_id UUID NOT NULL REFERENCES pos_purchases (id) ON DELETE CASCADE,
    product_id UUID NOT NULL REFERENCES pos_products (id) ON DELETE RESTRICT,
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    cost_minor BIGINT NOT NULL CHECK (cost_minor >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pos_purchase_items ENABLE ROW LEVEL SECURITY;
ALTER TABLE pos_purchase_items FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pos_purchase_items ON pos_purchase_items
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE pos_stock_moves (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    product_id UUID NOT NULL REFERENCES pos_products (id) ON DELETE CASCADE,
    moved_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    kind VARCHAR(20) NOT NULL CHECK (kind IN ('PEMBELIAN', 'PENJUALAN', 'RETUR', 'OPNAME', 'RUSAK', 'KONSINYASI')),
    quantity INTEGER NOT NULL,
    reference VARCHAR(120),
    note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pos_stock_moves ENABLE ROW LEVEL SECURITY;
ALTER TABLE pos_stock_moves FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pos_stock_moves ON pos_stock_moves
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE pos_shifts (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    outlet_id UUID NOT NULL REFERENCES pos_outlets (id) ON DELETE RESTRICT,
    cashier_user_id UUID NOT NULL REFERENCES core_users (id) ON DELETE RESTRICT,
    opened_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    closed_at TIMESTAMPTZ,
    opening_cash_minor BIGINT NOT NULL DEFAULT 0,
    sales_total_minor BIGINT NOT NULL DEFAULT 0,
    expected_cash_minor BIGINT NOT NULL DEFAULT 0,
    closing_cash_minor BIGINT,
    difference_minor BIGINT,
    deposited_minor BIGINT,
    status VARCHAR(16) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'CLOSED', 'DEPOSITED', 'VERIFIED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pos_shifts ENABLE ROW LEVEL SECURITY;
ALTER TABLE pos_shifts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pos_shifts ON pos_shifts
    USING (edutren_scope_allowed(scope_type, scope_id));

ALTER TABLE mod_pos_sales
    ADD COLUMN IF NOT EXISTS status VARCHAR(16) NOT NULL DEFAULT 'COMPLETED'
        CHECK (status IN ('COMPLETED', 'VOIDED')),
    ADD COLUMN IF NOT EXISTS outlet_id UUID REFERENCES pos_outlets (id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS shift_id UUID REFERENCES pos_shifts (id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS buyer_name VARCHAR(160);

ALTER TABLE mod_pos_sale_items
    ADD COLUMN IF NOT EXISTS product_id UUID REFERENCES pos_products (id) ON DELETE SET NULL;
