-- WP-10.2 (T-045/T-044): tagihan VA/QRIS penyedia pembayaran dan tagihan
-- induk yayasan dengan alokasi per lembaga.

CREATE TABLE mod_invoice_payment_charges (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    invoice_id UUID NOT NULL REFERENCES mod_invoices (id) ON DELETE CASCADE,
    provider VARCHAR(40) NOT NULL,
    provider_ref VARCHAR(120) NOT NULL,
    channel VARCHAR(16) NOT NULL CHECK (channel IN ('VA', 'QRIS')),
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    status VARCHAR(16) NOT NULL DEFAULT 'PENDING'
        CHECK (status IN ('PENDING', 'PAID', 'EXPIRED', 'FAILED')),
    idempotency_key VARCHAR(120) NOT NULL,
    created_by_user_id UUID NOT NULL REFERENCES core_users (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    paid_at TIMESTAMPTZ,
    UNIQUE (scope_id, idempotency_key),
    UNIQUE (provider, provider_ref)
);

CREATE INDEX idx_invoice_payment_charges_invoice
    ON mod_invoice_payment_charges (invoice_id);

ALTER TABLE mod_invoice_payment_charges ENABLE ROW LEVEL SECURITY;
ALTER TABLE mod_invoice_payment_charges FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_invoice_payment_charges ON mod_invoice_payment_charges
    USING (edutren_scope_allowed(scope_type, scope_id));

ALTER TABLE mod_invoices
    ADD COLUMN IF NOT EXISTS parent_invoice_id UUID REFERENCES mod_invoices (id) ON DELETE CASCADE;

CREATE TABLE mod_invoice_allocations (
    id UUID PRIMARY KEY,
    parent_invoice_id UUID NOT NULL REFERENCES mod_invoices (id) ON DELETE CASCADE,
    institution_id UUID NOT NULL,
    child_invoice_id UUID REFERENCES mod_invoices (id) ON DELETE SET NULL,
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (parent_invoice_id, institution_id)
);

ALTER TABLE mod_invoice_allocations ENABLE ROW LEVEL SECURITY;
ALTER TABLE mod_invoice_allocations FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_invoice_allocations ON mod_invoice_allocations
    USING (EXISTS (
        SELECT 1 FROM mod_invoices p
        WHERE p.id = mod_invoice_allocations.parent_invoice_id
          AND edutren_scope_allowed(p.scope_type, p.scope_id)
    ));
