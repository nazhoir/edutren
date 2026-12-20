-- Modul Toko Online Wali: katalog, pesanan wali, dan rincian pesanan.

CREATE SCHEMA IF NOT EXISTS m_parent_shop;

-- Produk yang bisa dipesan wali.
CREATE TABLE m_parent_shop.shp_products (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(160) NOT NULL,
    description TEXT,
    price_minor BIGINT NOT NULL CHECK (price_minor >= 0),
    stock INTEGER NOT NULL DEFAULT 0 CHECK (stock >= 0),
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE m_parent_shop.shp_products ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_parent_shop.shp_products FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_shp_products ON m_parent_shop.shp_products
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_shp_products_scope ON m_parent_shop.shp_products (scope_type, scope_id, created_at DESC, id DESC);

-- Pesanan wali.
CREATE TABLE m_parent_shop.shp_orders (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    order_no VARCHAR(40) NOT NULL,
    buyer_person_id UUID REFERENCES core_persons(id) ON DELETE SET NULL,
    buyer_name VARCHAR(160) NOT NULL,
    recipient_name VARCHAR(160),
    total_minor BIGINT NOT NULL DEFAULT 0 CHECK (total_minor >= 0),
    note TEXT,
    status VARCHAR(16) NOT NULL DEFAULT 'PENDING' CHECK (status IN ('PENDING', 'READY', 'DELIVERED', 'CANCELLED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id, order_no)
);

ALTER TABLE m_parent_shop.shp_orders ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_parent_shop.shp_orders FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_shp_orders ON m_parent_shop.shp_orders
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_shp_orders_scope ON m_parent_shop.shp_orders (scope_type, scope_id, created_at DESC, id DESC);

-- Rincian pesanan.
CREATE TABLE m_parent_shop.shp_order_items (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    order_id UUID NOT NULL REFERENCES m_parent_shop.shp_orders(id) ON DELETE CASCADE,
    product_id UUID NOT NULL REFERENCES m_parent_shop.shp_products(id) ON DELETE RESTRICT,
    qty INTEGER NOT NULL CHECK (qty > 0),
    price_minor BIGINT NOT NULL CHECK (price_minor >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE m_parent_shop.shp_order_items ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_parent_shop.shp_order_items FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_shp_order_items ON m_parent_shop.shp_order_items
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_shp_order_items_scope ON m_parent_shop.shp_order_items (scope_type, scope_id, created_at DESC, id DESC);


-- Hak pakai skema setara skema modul lain (migrasi 000080/000082).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_parent_shop TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_parent_shop TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_parent_shop TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_parent_shop
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_parent_shop
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_parent_shop TO edutren_migrator;
    END IF;
END $$;
