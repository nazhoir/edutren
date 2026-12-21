-- Per-foundation and per-institution backup scheduler configuration and archive history.
-- When paid backup entitlement is active on core_license_status, archives upload to the
-- customer's dedicated backup bucket on edutren-website. Otherwise, plain .zip archives
-- are stored on the local server under EDUTREN_PRIVATE_STORAGE_DIR/backups and remain
-- downloadable through the admin panel.

CREATE TABLE IF NOT EXISTS core_backup_configs (
    scope_type      VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id        UUID NOT NULL,
    enabled         BOOLEAN NOT NULL DEFAULT FALSE,
    cron            VARCHAR(64) NOT NULL DEFAULT '0 19 * * *',
    timezone        VARCHAR(48) NOT NULL DEFAULT 'Asia/Jakarta',
    datasets        JSONB NOT NULL DEFAULT '["org","settings","users","people","academic","finance","hr","correspondence","audit"]'::jsonb,
    retention_count INTEGER NOT NULL DEFAULT 7 CHECK (retention_count BETWEEN 1 AND 60),
    last_run_at     TIMESTAMPTZ,
    next_run_at     TIMESTAMPTZ,
    last_status     VARCHAR(20) CHECK (last_status IS NULL OR last_status IN ('SUCCEEDED', 'FAILED')),
    last_error      TEXT,
    locked_by       VARCHAR(120),
    locked_until    TIMESTAMPTZ,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (scope_type, scope_id)
);

CREATE INDEX IF NOT EXISTS core_backup_configs_due_idx
    ON core_backup_configs (next_run_at)
    WHERE enabled;

ALTER TABLE core_backup_configs ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_backup_configs FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_core_backup_configs ON core_backup_configs
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE IF NOT EXISTS core_backups (
    id                 UUID PRIMARY KEY,
    scope_type         VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id           UUID NOT NULL,
    trigger_kind       VARCHAR(20) NOT NULL CHECK (trigger_kind IN ('manual', 'schedule')),
    delivery_mode      VARCHAR(20) NOT NULL CHECK (delivery_mode IN ('local_zip', 'cloud_bucket')),
    file_name          VARCHAR(180) NOT NULL,
    local_path         TEXT,
    remote_backup_id   UUID,
    remote_bucket_name VARCHAR(120),
    size_bytes         BIGINT NOT NULL DEFAULT 0 CHECK (size_bytes >= 0),
    sha256             VARCHAR(64) NOT NULL DEFAULT '',
    datasets           JSONB NOT NULL DEFAULT '[]'::jsonb,
    row_count          BIGINT NOT NULL DEFAULT 0 CHECK (row_count >= 0),
    status             VARCHAR(20) NOT NULL CHECK (status IN ('SUCCEEDED', 'FAILED')),
    error              TEXT,
    created_by         UUID REFERENCES core_users (id) ON DELETE SET NULL,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS core_backups_scope_created_idx
    ON core_backups (scope_type, scope_id, created_at DESC);

ALTER TABLE core_backups ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_backups FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_core_backups ON core_backups
    USING (edutren_scope_allowed(scope_type, scope_id));
