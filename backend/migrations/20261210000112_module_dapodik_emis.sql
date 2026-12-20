-- Modul Konektor Dapodik & EMIS (integrasi layanan luar, tahap rencana). Tahap ini hanya
-- menyimpan pengaturan tanpa rahasia; pemanggilan layanan luar belum ada.
-- Rencana lengkap: docs/modules/dapodik_emis.md bagian Rencana integrasi.

CREATE SCHEMA IF NOT EXISTS m_dapodik_emis;

-- Pengaturan Konektor Dapodik & EMIS per ruang kerja (tanpa rahasia).
CREATE TABLE m_dapodik_emis.dpd_settings (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    npsn VARCHAR(16),
    nsm VARCHAR(16),
    sync_students BOOLEAN NOT NULL DEFAULT TRUE,
    sync_employees BOOLEAN NOT NULL DEFAULT TRUE,
    sync_study_groups BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id)
);

ALTER TABLE m_dapodik_emis.dpd_settings ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_dapodik_emis.dpd_settings FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_dpd_settings ON m_dapodik_emis.dpd_settings
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_dpd_settings_scope ON m_dapodik_emis.dpd_settings (scope_type, scope_id, created_at DESC, id DESC);


-- Hak pakai skema setara skema modul lain (migrasi 000080/000082).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_dapodik_emis TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_dapodik_emis TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_dapodik_emis TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_dapodik_emis
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_dapodik_emis
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_dapodik_emis TO edutren_migrator;
    END IF;
END $$;
