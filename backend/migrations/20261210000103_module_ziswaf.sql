-- Modul ZISWAF & Donasi: program, penerimaan, dan penyaluran dana.

CREATE SCHEMA IF NOT EXISTS m_ziswaf;

-- Program penghimpunan dana.
CREATE TABLE m_ziswaf.zis_programs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(160) NOT NULL,
    fund_kind VARCHAR(12) NOT NULL CHECK (fund_kind IN ('ZAKAT', 'INFAK', 'SEDEKAH', 'WAKAF', 'DONASI')),
    target_minor BIGINT CHECK (target_minor IS NULL OR target_minor > 0),
    description TEXT,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'CLOSED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE m_ziswaf.zis_programs ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_ziswaf.zis_programs FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_zis_programs ON m_ziswaf.zis_programs
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_zis_programs_scope ON m_ziswaf.zis_programs (scope_type, scope_id, created_at DESC, id DESC);

-- Penerimaan dana per program.
CREATE TABLE m_ziswaf.zis_receipts (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    program_id UUID NOT NULL REFERENCES m_ziswaf.zis_programs(id) ON DELETE RESTRICT,
    donor_name VARCHAR(160) NOT NULL,
    donor_phone VARCHAR(32),
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    received_on DATE NOT NULL,
    method VARCHAR(12) NOT NULL DEFAULT 'CASH' CHECK (method IN ('CASH', 'TRANSFER', 'QRIS', 'OTHER')),
    note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE m_ziswaf.zis_receipts ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_ziswaf.zis_receipts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_zis_receipts ON m_ziswaf.zis_receipts
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_zis_receipts_scope ON m_ziswaf.zis_receipts (scope_type, scope_id, created_at DESC, id DESC);

-- Penyaluran dana per program.
CREATE TABLE m_ziswaf.zis_distributions (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    program_id UUID NOT NULL REFERENCES m_ziswaf.zis_programs(id) ON DELETE RESTRICT,
    recipient_name VARCHAR(160) NOT NULL,
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    distributed_on DATE NOT NULL,
    note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE m_ziswaf.zis_distributions ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_ziswaf.zis_distributions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_zis_distributions ON m_ziswaf.zis_distributions
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_zis_distributions_scope ON m_ziswaf.zis_distributions (scope_type, scope_id, created_at DESC, id DESC);


-- Hak pakai skema setara skema modul lain (migrasi 000080/000082).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_ziswaf TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_ziswaf TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_ziswaf TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_ziswaf
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_ziswaf
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_ziswaf TO edutren_migrator;
    END IF;
END $$;
