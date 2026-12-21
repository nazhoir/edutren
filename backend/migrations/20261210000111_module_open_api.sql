-- Modul API & Webhook: langganan webhook dan antrean pengirimannya. Rahasia
-- penanda tangan hanya disimpan sebagai hash; nilainya ditampilkan sekali saat
-- dibuat. Pengiriman ke URL luar dijalankan pekerja terpisah (tahap berikutnya).

CREATE SCHEMA IF NOT EXISTS m_open_api;

-- Langganan webhook.
CREATE TABLE m_open_api.oapi_webhooks (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(120) NOT NULL,
    target_url VARCHAR(500) NOT NULL,
    events TEXT[] NOT NULL DEFAULT ARRAY[]::TEXT[],
    secret_hash VARCHAR(128) NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'PAUSED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (target_url LIKE 'https://%')
);

ALTER TABLE m_open_api.oapi_webhooks ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_open_api.oapi_webhooks FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_oapi_webhooks ON m_open_api.oapi_webhooks
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_oapi_webhooks_scope ON m_open_api.oapi_webhooks (scope_type, scope_id, created_at DESC, id DESC);

-- Antrean dan riwayat pengiriman webhook.
CREATE TABLE m_open_api.oapi_deliveries (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    webhook_id UUID NOT NULL REFERENCES m_open_api.oapi_webhooks(id) ON DELETE CASCADE,
    event VARCHAR(80) NOT NULL,
    payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    attempts INTEGER NOT NULL DEFAULT 0,
    response_code INTEGER,
    delivered_at TIMESTAMPTZ,
    status VARCHAR(16) NOT NULL DEFAULT 'QUEUED' CHECK (status IN ('QUEUED', 'DELIVERED', 'FAILED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE m_open_api.oapi_deliveries ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_open_api.oapi_deliveries FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_oapi_deliveries ON m_open_api.oapi_deliveries
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_oapi_deliveries_scope ON m_open_api.oapi_deliveries (scope_type, scope_id, created_at DESC, id DESC);


-- Hak pakai skema setara skema modul lain (migrasi 000080/000082).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_open_api TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_open_api TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_open_api TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_open_api
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_open_api
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_open_api TO edutren_migrator;
    END IF;
END $$;
