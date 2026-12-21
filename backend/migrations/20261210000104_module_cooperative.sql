-- Modul Koperasi & Unit Usaha: anggota, simpanan, dan pinjaman anggota.

CREATE SCHEMA IF NOT EXISTS m_cooperative;

-- Anggota koperasi.
CREATE TABLE m_cooperative.kop_members (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    person_id UUID REFERENCES core_persons(id) ON DELETE SET NULL,
    member_no VARCHAR(40) NOT NULL,
    full_name VARCHAR(160) NOT NULL,
    joined_on DATE NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id, member_no)
);

ALTER TABLE m_cooperative.kop_members ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_cooperative.kop_members FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_kop_members ON m_cooperative.kop_members
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_kop_members_scope ON m_cooperative.kop_members (scope_type, scope_id, created_at DESC, id DESC);

-- Mutasi simpanan anggota (setor dan tarik).
CREATE TABLE m_cooperative.kop_savings (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    member_id UUID NOT NULL REFERENCES m_cooperative.kop_members(id) ON DELETE RESTRICT,
    saving_kind VARCHAR(10) NOT NULL CHECK (saving_kind IN ('POKOK', 'WAJIB', 'SUKARELA')),
    direction VARCHAR(3) NOT NULL CHECK (direction IN ('IN', 'OUT')),
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    recorded_on DATE NOT NULL,
    note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE m_cooperative.kop_savings ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_cooperative.kop_savings FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_kop_savings ON m_cooperative.kop_savings
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_kop_savings_scope ON m_cooperative.kop_savings (scope_type, scope_id, created_at DESC, id DESC);

-- Pinjaman anggota.
CREATE TABLE m_cooperative.kop_loans (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    member_id UUID NOT NULL REFERENCES m_cooperative.kop_members(id) ON DELETE RESTRICT,
    principal_minor BIGINT NOT NULL CHECK (principal_minor > 0),
    tenor_months INTEGER NOT NULL CHECK (tenor_months BETWEEN 1 AND 120),
    paid_minor BIGINT NOT NULL DEFAULT 0 CHECK (paid_minor >= 0),
    disbursed_on DATE NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'PAID_OFF', 'WRITTEN_OFF')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (paid_minor <= principal_minor)
);

ALTER TABLE m_cooperative.kop_loans ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_cooperative.kop_loans FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_kop_loans ON m_cooperative.kop_loans
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_kop_loans_scope ON m_cooperative.kop_loans (scope_type, scope_id, created_at DESC, id DESC);


-- Hak pakai skema setara skema modul lain (migrasi 000080/000082).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_cooperative TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_cooperative TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_cooperative TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_cooperative
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_cooperative
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_cooperative TO edutren_migrator;
    END IF;
END $$;
