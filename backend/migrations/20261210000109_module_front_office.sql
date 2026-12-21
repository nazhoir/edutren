-- Modul Buku Tamu: tamu yang datang dan pegawai yang dituju.

CREATE SCHEMA IF NOT EXISTS m_front_office;

-- Kunjungan tamu.
CREATE TABLE m_front_office.fo_visitors (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    visitor_name VARCHAR(160) NOT NULL,
    organization VARCHAR(160),
    phone VARCHAR(32),
    purpose VARCHAR(240) NOT NULL,
    host_person_id UUID REFERENCES core_persons(id) ON DELETE SET NULL,
    host_name VARCHAR(160),
    checked_in_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    checked_out_at TIMESTAMPTZ,
    status VARCHAR(8) NOT NULL DEFAULT 'IN' CHECK (status IN ('IN', 'OUT')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE m_front_office.fo_visitors ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_front_office.fo_visitors FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_fo_visitors ON m_front_office.fo_visitors
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_fo_visitors_scope ON m_front_office.fo_visitors (scope_type, scope_id, created_at DESC, id DESC);
CREATE INDEX idx_fo_visitors_in ON m_front_office.fo_visitors (scope_type, scope_id, checked_in_at DESC);


-- Hak pakai skema setara skema modul lain (migrasi 000080/000082).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_front_office TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_front_office TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_front_office TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_front_office
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_front_office
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_front_office TO edutren_migrator;
    END IF;
END $$;
