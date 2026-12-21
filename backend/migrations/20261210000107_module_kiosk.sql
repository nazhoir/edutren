-- Modul Anjungan Mandiri: perangkat layar mandiri dan sinyal hidupnya.

CREATE SCHEMA IF NOT EXISTS m_kiosk;

-- Perangkat anjungan mandiri.
CREATE TABLE m_kiosk.ksk_devices (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(120) NOT NULL,
    location VARCHAR(160),
    device_code VARCHAR(16) NOT NULL,
    features TEXT[] NOT NULL DEFAULT ARRAY['BALANCE', 'SCHEDULE', 'ATTENDANCE']::TEXT[],
    last_seen_at TIMESTAMPTZ,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id, device_code)
);

ALTER TABLE m_kiosk.ksk_devices ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_kiosk.ksk_devices FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_ksk_devices ON m_kiosk.ksk_devices
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_ksk_devices_scope ON m_kiosk.ksk_devices (scope_type, scope_id, created_at DESC, id DESC);


-- Hak pakai skema setara skema modul lain (migrasi 000080/000082).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_kiosk TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_kiosk TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_kiosk TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_kiosk
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_kiosk
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_kiosk TO edutren_migrator;
    END IF;
END $$;
