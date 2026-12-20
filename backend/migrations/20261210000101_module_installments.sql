-- Modul Cicilan & Tunggakan. Rencana cicilan menyimpan id tagihan dari modul
-- Invoicing sebagai rujukan lunak (tanpa foreign key lintas modul); jadwal
-- angsuran dan pembayarannya milik modul ini.

CREATE SCHEMA IF NOT EXISTS m_installments;

-- Rencana cicilan satu tagihan.
CREATE TABLE m_installments.ins_plans (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    invoice_ref UUID,
    payer_person_id UUID REFERENCES core_persons(id) ON DELETE SET NULL,
    title VARCHAR(200) NOT NULL,
    total_minor BIGINT NOT NULL CHECK (total_minor > 0),
    installment_count INTEGER NOT NULL CHECK (installment_count BETWEEN 1 AND 60),
    first_due_on DATE NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'COMPLETED', 'CANCELLED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE m_installments.ins_plans ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_installments.ins_plans FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_ins_plans ON m_installments.ins_plans
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_ins_plans_scope ON m_installments.ins_plans (scope_type, scope_id, created_at DESC, id DESC);

-- Jadwal angsuran per rencana.
CREATE TABLE m_installments.ins_schedules (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    plan_id UUID NOT NULL REFERENCES m_installments.ins_plans(id) ON DELETE CASCADE,
    seq INTEGER NOT NULL CHECK (seq >= 1),
    due_on DATE NOT NULL,
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    paid_minor BIGINT NOT NULL DEFAULT 0 CHECK (paid_minor >= 0),
    paid_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (plan_id, seq),
    CHECK (paid_minor <= amount_minor)
);

ALTER TABLE m_installments.ins_schedules ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_installments.ins_schedules FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_ins_schedules ON m_installments.ins_schedules
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_ins_schedules_scope ON m_installments.ins_schedules (scope_type, scope_id, created_at DESC, id DESC);
CREATE INDEX idx_ins_schedules_due ON m_installments.ins_schedules (scope_type, scope_id, due_on);


-- Hak pakai skema setara skema modul lain (migrasi 000080/000082).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_installments TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_installments TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_installments TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_installments
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_installments
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_installments TO edutren_migrator;
    END IF;
END $$;
