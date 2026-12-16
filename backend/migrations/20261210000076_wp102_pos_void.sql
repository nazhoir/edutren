-- WP-10.2 (T-046): dompet pada penjualan POS dan permintaan void ber-approval.

ALTER TABLE mod_pos_sales
    ADD COLUMN IF NOT EXISTS wallet_id UUID,
    ADD COLUMN IF NOT EXISTS voided_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS void_reason TEXT;

CREATE TABLE mod_pos_void_requests (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    sale_id UUID NOT NULL REFERENCES mod_pos_sales (id) ON DELETE CASCADE,
    reason TEXT NOT NULL,
    approval_id UUID,
    status VARCHAR(16) NOT NULL DEFAULT 'PENDING'
        CHECK (status IN ('PENDING', 'APPLIED', 'REJECTED')),
    requested_by_user_id UUID REFERENCES core_users (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    applied_at TIMESTAMPTZ
);

CREATE UNIQUE INDEX idx_pos_void_requests_pending
    ON mod_pos_void_requests (sale_id) WHERE status = 'PENDING';

ALTER TABLE mod_pos_void_requests ENABLE ROW LEVEL SECURITY;
ALTER TABLE mod_pos_void_requests FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_pos_void_requests ON mod_pos_void_requests
    USING (edutren_scope_allowed(scope_type, scope_id));
