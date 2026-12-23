-- Goods on consignment: who owns them, what the shop owes for the ones it sold, and the payments.
SELECT set_config('app.bypass_rls', 'on', true);

ALTER TABLE m_pos.pos_products
    ADD COLUMN consignor_id UUID REFERENCES m_pos.pos_suppliers (id) ON DELETE RESTRICT;
CREATE INDEX idx_pos_products_consignor
    ON m_pos.pos_products (consignor_id) WHERE consignor_id IS NOT NULL;

-- The last supplier that delivered the goods is the one who put them on consignment.
UPDATE m_pos.pos_products p
SET consignor_id = (
    SELECT b.supplier_id
    FROM m_pos.pos_purchase_items i
    JOIN m_pos.pos_purchases b ON b.id = i.purchase_id
    WHERE i.product_id = p.id AND b.status = 'RECEIVED'
    ORDER BY b.received_on DESC NULLS LAST, b.id DESC
    LIMIT 1
)
WHERE p.is_consignment;

CREATE TABLE m_pos.pos_consignment_payouts (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    payout_number VARCHAR(50) NOT NULL,
    supplier_id UUID NOT NULL REFERENCES m_pos.pos_suppliers (id) ON DELETE RESTRICT,
    paid_on DATE NOT NULL,
    total_minor BIGINT NOT NULL CHECK (total_minor > 0),
    -- What was paid for, as it was that day: product_id, product_name, quantity, amount_minor.
    items JSONB NOT NULL,
    status VARCHAR(10) NOT NULL DEFAULT 'PAID' CHECK (status IN ('PAID', 'CANCELLED')),
    note VARCHAR(500),
    paid_by_user_id UUID REFERENCES core_users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE UNIQUE INDEX uq_pos_consignment_payouts_number
    ON m_pos.pos_consignment_payouts (scope_type, scope_id, payout_number);
CREATE INDEX idx_pos_consignment_payouts_supplier
    ON m_pos.pos_consignment_payouts (supplier_id);

ALTER TABLE m_pos.pos_consignment_payouts ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_pos.pos_consignment_payouts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pos_consignment_payouts ON m_pos.pos_consignment_payouts
    USING (edutren_scope_allowed(scope_type, scope_id));

-- One row per product of a sale, and its negative when that sale is voided. The rows without a
-- payout are what the shop still owes.
CREATE TABLE m_pos.pos_consignment_dues (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    product_id UUID NOT NULL REFERENCES m_pos.pos_products (id) ON DELETE RESTRICT,
    sale_id UUID NOT NULL REFERENCES m_pos.mod_pos_sales (id) ON DELETE CASCADE,
    -- Empty while nobody filled in the consignor of the product.
    supplier_id UUID REFERENCES m_pos.pos_suppliers (id) ON DELETE RESTRICT,
    quantity BIGINT NOT NULL,
    amount_minor BIGINT NOT NULL,
    payout_id UUID REFERENCES m_pos.pos_consignment_payouts (id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_pos_consignment_dues_open
    ON m_pos.pos_consignment_dues (scope_type, scope_id, supplier_id) WHERE payout_id IS NULL;
CREATE INDEX idx_pos_consignment_dues_sale ON m_pos.pos_consignment_dues (sale_id);
CREATE INDEX idx_pos_consignment_dues_payout ON m_pos.pos_consignment_dues (payout_id);

ALTER TABLE m_pos.pos_consignment_dues ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_pos.pos_consignment_dues FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pos_consignment_dues ON m_pos.pos_consignment_dues
    USING (edutren_scope_allowed(scope_type, scope_id));

-- Sales that were voided after the drawer had been counted.
ALTER TABLE m_pos.pos_shifts
    ADD COLUMN voided_total_minor BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN voided_cash_minor BIGINT NOT NULL DEFAULT 0;
