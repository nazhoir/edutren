-- Auto-sync schema state, S3/R2 storage bridge metadata, platform email/storage config,
-- and latest version check tracking (no secret values stored in plaintext).

ALTER TABLE core_private_files
    ADD COLUMN IF NOT EXISTS storage_backend TEXT NOT NULL DEFAULT 'local',
    ADD COLUMN IF NOT EXISTS external_key TEXT;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'core_private_files_storage_backend_chk'
    ) THEN
        ALTER TABLE core_private_files
            ADD CONSTRAINT core_private_files_storage_backend_chk
            CHECK (storage_backend IN ('local', 's3', 'edutren_bridge'));
    END IF;
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'core_private_files_external_key_chk'
    ) THEN
        ALTER TABLE core_private_files
            ADD CONSTRAINT core_private_files_external_key_chk
            CHECK (storage_backend = 'local' OR external_key IS NOT NULL);
    END IF;
END $$;

CREATE INDEX IF NOT EXISTS core_private_files_nonlocal_backend_idx
    ON core_private_files (storage_backend) WHERE storage_backend <> 'local';
CREATE UNIQUE INDEX IF NOT EXISTS core_private_files_external_key_idx
    ON core_private_files (storage_backend, external_key) WHERE external_key IS NOT NULL;

CREATE TABLE IF NOT EXISTS core_version_state (
    id              INTEGER PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    latest_version  TEXT,
    release_title   TEXT,
    release_notes   TEXT,
    update_required BOOLEAN NOT NULL DEFAULT FALSE,
    checked_at      TIMESTAMPTZ,
    last_error      TEXT,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS core_platform_config (
    key        TEXT PRIMARY KEY,
    value      JSONB NOT NULL DEFAULT '{}'::jsonb,
    secret_enc TEXT,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
