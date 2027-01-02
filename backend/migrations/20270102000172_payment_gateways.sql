-- Payment providers a workspace connects itself (Midtrans, Xendit, DOKU), which ways to pay go
-- through which provider, and what an online payment needs to be followed until it is settled.
-- `mode` TEST talks to the provider's sandbox, where no real money moves. `hook_token` names the
-- connection in the address that receives the provider's notifications.
CREATE TABLE m_invoicing.mod_payment_gateways (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    provider VARCHAR(20) NOT NULL CHECK (provider IN ('MIDTRANS', 'XENDIT', 'DOKU')),
    mode VARCHAR(10) NOT NULL CHECK (mode IN ('TEST', 'LIVE')),
    credentials_ciphertext TEXT NOT NULL,
    key_hint VARCHAR(20) NOT NULL,
    hook_token VARCHAR(64) NOT NULL UNIQUE,
    status VARCHAR(10) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'ERROR')),
    last_error VARCHAR(500),
    checked_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    notified_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id, provider)
);

-- A row means the way to pay is switched on.
CREATE TABLE m_invoicing.mod_payment_channels (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    method VARCHAR(20) NOT NULL,
    gateway_id UUID NOT NULL REFERENCES m_invoicing.mod_payment_gateways (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id, method)
);

ALTER TABLE m_invoicing.mod_payment_gateways ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_invoicing.mod_payment_gateways FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_payment_gateways ON m_invoicing.mod_payment_gateways
    USING (edutren_scope_allowed(scope_type::text, scope_id));
ALTER TABLE m_invoicing.mod_payment_channels ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_invoicing.mod_payment_channels FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_payment_channels ON m_invoicing.mod_payment_channels
    USING (edutren_scope_allowed(scope_type::text, scope_id));

-- `external_id` is the provider's own number; `note` says why money that came in is not on the bill.
ALTER TABLE m_invoicing.mod_invoice_payment_charges
    ADD COLUMN gateway_id UUID REFERENCES m_invoicing.mod_payment_gateways (id) ON DELETE SET NULL,
    ADD COLUMN method VARCHAR(20),
    ADD COLUMN external_id VARCHAR(120),
    ADD COLUMN payment_url TEXT,
    ADD COLUMN expires_at TIMESTAMPTZ,
    ADD COLUMN checked_at TIMESTAMPTZ,
    ADD COLUMN note VARCHAR(300);
ALTER TABLE m_invoicing.mod_invoice_payment_charges
    DROP CONSTRAINT mod_invoice_payment_charges_channel_check;
ALTER TABLE m_invoicing.mod_invoice_payment_charges
    ADD CONSTRAINT mod_invoice_payment_charges_channel_check
    CHECK (channel IN ('VA', 'QRIS', 'EWALLET', 'RETAIL', 'CARD'));
ALTER TABLE m_invoicing.mod_invoice_payment_charges
    DROP CONSTRAINT mod_invoice_payment_charges_status_check;
ALTER TABLE m_invoicing.mod_invoice_payment_charges
    ADD CONSTRAINT mod_invoice_payment_charges_status_check
    CHECK (status IN ('PENDING', 'PAID', 'EXPIRED', 'FAILED', 'UNAPPLIED'));
CREATE INDEX idx_mod_invoice_payment_charges_pending
    ON m_invoicing.mod_invoice_payment_charges (created_at) WHERE status = 'PENDING';

ALTER TABLE m_invoicing.mod_invoice_payments DROP CONSTRAINT mod_invoice_payments_channel_check;
ALTER TABLE m_invoicing.mod_invoice_payments ADD CONSTRAINT mod_invoice_payments_channel_check
    CHECK (channel IN ('CASH', 'TRANSFER', 'VA', 'QRIS', 'WALLET', 'EWALLET', 'RETAIL', 'CARD'));

INSERT INTO core_notification_templates (code, title_template, body_template) VALUES
    ('invoicing.online.paid', 'Pembayaran {{amount}} diterima',
     '{{title}} untuk {{student}} dibayar lewat {{method}}. Kuitansinya bisa diunduh di daftar tagihan.'),
    ('invoicing.online.unapplied', 'Uang masuk perlu diperiksa: {{student}}',
     '{{amount}} untuk {{title}} sudah masuk lewat {{method}}, tetapi belum tercatat di tagihan. {{reason}}')
ON CONFLICT (code) DO NOTHING;
