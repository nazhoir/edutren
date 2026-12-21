-- Modul Asisten AI (integrasi layanan luar, tahap rencana). Tahap ini hanya
-- menyimpan pengaturan tanpa rahasia; pemanggilan layanan luar belum ada.
-- Rencana lengkap: docs/modules/ai_assistant.md bagian Rencana integrasi.

CREATE SCHEMA IF NOT EXISTS m_ai_assistant;

-- Pengaturan Asisten AI per ruang kerja (tanpa rahasia).
CREATE TABLE m_ai_assistant.ai_settings (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    allow_staff BOOLEAN NOT NULL DEFAULT TRUE,
    allow_guardians BOOLEAN NOT NULL DEFAULT FALSE,
    daily_question_limit INTEGER NOT NULL DEFAULT 50 CHECK (daily_question_limit BETWEEN 1 AND 10000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id)
);

ALTER TABLE m_ai_assistant.ai_settings ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_ai_assistant.ai_settings FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_ai_settings ON m_ai_assistant.ai_settings
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_ai_settings_scope ON m_ai_assistant.ai_settings (scope_type, scope_id, created_at DESC, id DESC);


-- Hak pakai skema setara skema modul lain (migrasi 000080/000082).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_ai_assistant TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_ai_assistant TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_ai_assistant TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_ai_assistant
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_ai_assistant
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_ai_assistant TO edutren_migrator;
    END IF;
END $$;
