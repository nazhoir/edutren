-- T-040/T-042/T-043: integritas pembayaran, mandat auto-debit, dan koreksi tagihan.
-- T-033: status klaim yang sudah diganti lewat slip gaji.

-- T-040: setiap pembayaran tercatat sebagai baris sendiri; nilai tagihan tidak
-- pernah ditulis absolut lagi. `idempotency_key` mencegah pembayaran ganda untuk
-- tagihan yang sama.
CREATE TABLE mod_invoice_payments (
    id UUID PRIMARY KEY,
    invoice_id UUID NOT NULL REFERENCES mod_invoices(id) ON DELETE CASCADE,
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    channel VARCHAR(20) NOT NULL CHECK (channel IN ('CASH', 'VA', 'QRIS', 'WALLET')),
    reference VARCHAR(120),
    idempotency_key VARCHAR(120) NOT NULL,
    paid_by_user_id UUID NOT NULL REFERENCES core_users(id),
    paid_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (invoice_id, idempotency_key)
);

CREATE INDEX idx_invoice_payments_invoice ON mod_invoice_payments (invoice_id, paid_at DESC);

ALTER TABLE mod_invoice_payments ENABLE ROW LEVEL SECURITY;
ALTER TABLE mod_invoice_payments FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_child_invoice_payments ON mod_invoice_payments
    USING (EXISTS (SELECT 1 FROM mod_invoices p
                   WHERE p.id = mod_invoice_payments.invoice_id
                     AND postren_scope_allowed(p.scope_type, p.scope_id)));

-- T-043: pembatalan (VOID) dan credit note sebagai satu entitas penyesuaian yang
-- menunggu approval sebelum berlaku.
ALTER TABLE mod_invoices DROP CONSTRAINT IF EXISTS mod_invoices_status_check;
ALTER TABLE mod_invoices
    ADD CONSTRAINT mod_invoices_status_check
        CHECK (status IN ('UNPAID', 'PARTIAL', 'PAID', 'VOID', 'CREDITED'));
ALTER TABLE mod_invoices
    ADD COLUMN IF NOT EXISTS voided_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS void_reason TEXT;

CREATE TABLE mod_invoice_adjustments (
    id UUID PRIMARY KEY,
    invoice_id UUID NOT NULL REFERENCES mod_invoices(id),
    kind VARCHAR(20) NOT NULL CHECK (kind IN ('VOID', 'CREDIT_NOTE')),
    amount_minor BIGINT CHECK (amount_minor > 0),
    reason TEXT NOT NULL,
    refund_wallet_id UUID REFERENCES mod_wallets(id),
    approval_id UUID REFERENCES mod_approval_requests(id),
    requested_by_user_id UUID NOT NULL REFERENCES core_users(id),
    status VARCHAR(20) NOT NULL DEFAULT 'PENDING'
        CHECK (status IN ('PENDING', 'APPLIED', 'REJECTED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    applied_at TIMESTAMPTZ,
    CONSTRAINT chk_adjustment_amount CHECK (
        (kind = 'VOID' AND amount_minor IS NULL)
        OR (kind = 'CREDIT_NOTE' AND amount_minor IS NOT NULL)
    )
);

CREATE INDEX idx_invoice_adjustments_invoice ON mod_invoice_adjustments (invoice_id, created_at DESC);

ALTER TABLE mod_invoice_adjustments ENABLE ROW LEVEL SECURITY;
ALTER TABLE mod_invoice_adjustments FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_child_invoice_adjustments ON mod_invoice_adjustments
    USING (EXISTS (SELECT 1 FROM mod_invoices p
                   WHERE p.id = mod_invoice_adjustments.invoice_id
                     AND postren_scope_allowed(p.scope_type, p.scope_id)));

-- T-033: klaim yang sudah masuk slip gaji tidak boleh dibayar manual lagi.
ALTER TABLE mod_expense_claims DROP CONSTRAINT IF EXISTS mod_expense_claims_status_check;
ALTER TABLE mod_expense_claims
    ADD CONSTRAINT mod_expense_claims_status_check
        CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED', 'PAID', 'REIMBURSED_IN_PAYROLL'));

-- T-042: mandat wali untuk mendebit dompet otomatis membayar tagihan.
CREATE TABLE mod_wallet_mandates (
    id UUID PRIMARY KEY,
    wallet_id UUID NOT NULL REFERENCES mod_wallets(id),
    guardian_person_id UUID NOT NULL REFERENCES core_persons(id),
    period_limit_minor BIGINT NOT NULL CHECK (period_limit_minor > 0),
    active BOOLEAN NOT NULL DEFAULT TRUE,
    expires_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (wallet_id, guardian_person_id)
);

ALTER TABLE mod_wallet_mandates ENABLE ROW LEVEL SECURITY;
ALTER TABLE mod_wallet_mandates FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_child_wallet_mandates ON mod_wallet_mandates
    USING (EXISTS (SELECT 1 FROM mod_wallets p
                   WHERE p.id = mod_wallet_mandates.wallet_id
                     AND postren_scope_allowed(p.scope_type, p.scope_id)));
