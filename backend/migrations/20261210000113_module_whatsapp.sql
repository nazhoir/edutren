-- Modul Notifikasi WhatsApp (integrasi layanan luar, tahap rencana). Tahap ini hanya
-- menyimpan pengaturan tanpa rahasia; pemanggilan layanan luar belum ada.
-- Rencana lengkap: docs/modules/whatsapp.md bagian Rencana integrasi.

CREATE SCHEMA IF NOT EXISTS m_whatsapp;

-- Pengaturan Notifikasi WhatsApp per ruang kerja (tanpa rahasia).
CREATE TABLE m_whatsapp.wa_settings (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    sender_label VARCHAR(120),
    notify_invoices BOOLEAN NOT NULL DEFAULT TRUE,
    notify_attendance BOOLEAN NOT NULL DEFAULT FALSE,
    notify_permits BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id)
);

ALTER TABLE m_whatsapp.wa_settings ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_whatsapp.wa_settings FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_wa_settings ON m_whatsapp.wa_settings
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_wa_settings_scope ON m_whatsapp.wa_settings (scope_type, scope_id, created_at DESC, id DESC);

-- Templat pesan WhatsApp.
CREATE TABLE m_whatsapp.wa_templates (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    event VARCHAR(40) NOT NULL CHECK (event IN ('INVOICE_DUE', 'INVOICE_PAID', 'ATTENDANCE_ABSENT', 'PERMIT_APPROVED', 'ANNOUNCEMENT')),
    body TEXT NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id, event)
);

ALTER TABLE m_whatsapp.wa_templates ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_whatsapp.wa_templates FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_wa_templates ON m_whatsapp.wa_templates
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_wa_templates_scope ON m_whatsapp.wa_templates (scope_type, scope_id, created_at DESC, id DESC);


-- Hak pakai skema setara skema modul lain (migrasi 000080/000082).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_whatsapp TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_whatsapp TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_whatsapp TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_whatsapp
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_whatsapp
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_whatsapp TO edutren_migrator;
    END IF;
END $$;
