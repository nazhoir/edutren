-- Billing items: one charge, the students it applies to, and when it is issued.
CREATE TABLE m_invoicing.mod_billing_items (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(120) NOT NULL,
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    audience JSONB NOT NULL,
    schedule_kind VARCHAR(12) NOT NULL
        CHECK (schedule_kind IN ('MANUAL', 'DAILY', 'WEEKLY', 'MONTHLY', 'SEMESTER', 'YEARLY', 'DATES')),
    starts_on DATE,
    ends_on DATE,
    weekdays SMALLINT[] NOT NULL DEFAULT '{}',
    run_dates DATE[] NOT NULL DEFAULT '{}',
    due_days INTEGER NOT NULL DEFAULT 14 CHECK (due_days BETWEEN 0 AND 365),
    status VARCHAR(10) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'PAUSED', 'ENDED')),
    next_run_on DATE,
    last_run_on DATE,
    created_by UUID REFERENCES core_users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (ends_on IS NULL OR starts_on IS NULL OR ends_on >= starts_on)
);
CREATE INDEX idx_mod_billing_items_scope ON m_invoicing.mod_billing_items (scope_type, scope_id, id);
CREATE INDEX idx_mod_billing_items_due
    ON m_invoicing.mod_billing_items (next_run_on) WHERE status = 'ACTIVE';

ALTER TABLE m_invoicing.mod_billing_items ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_invoicing.mod_billing_items FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_billing_items ON m_invoicing.mod_billing_items
    USING (edutren_scope_allowed(scope_type, scope_id));

-- One row per item and period; a later issue for the same period adds to it.
CREATE TABLE m_invoicing.mod_billing_runs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    billing_item_id UUID NOT NULL REFERENCES m_invoicing.mod_billing_items (id) ON DELETE CASCADE,
    billing_period VARCHAR(10) NOT NULL,
    title VARCHAR(200) NOT NULL,
    invoice_count INTEGER NOT NULL DEFAULT 0,
    total_minor BIGINT NOT NULL DEFAULT 0,
    automatic BOOLEAN NOT NULL DEFAULT FALSE,
    last_error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (billing_item_id, billing_period)
);

ALTER TABLE m_invoicing.mod_billing_runs ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_invoicing.mod_billing_runs FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_billing_runs ON m_invoicing.mod_billing_runs
    USING (edutren_scope_allowed(scope_type, scope_id));

-- No foreign key: an institution archive carries the bills but not the Foundation's items.
ALTER TABLE m_invoicing.mod_invoices
    ADD COLUMN billing_item_id UUID,
    ADD COLUMN billing_period VARCHAR(10);

-- A student gets one bill per item and period, also when the first one was voided.
CREATE UNIQUE INDEX uq_mod_invoices_billing
    ON m_invoicing.mod_invoices (billing_item_id, billing_period, student_id)
    WHERE billing_item_id IS NOT NULL;
