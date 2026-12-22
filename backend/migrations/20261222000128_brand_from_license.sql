-- The app brand is set on the Edutren dashboard and arrives with the license report, so paid
-- brand features cannot be switched on from the installation itself.
ALTER TABLE core_mobile_brand_configs
    ADD COLUMN logo_sha256 CHAR(64) CHECK (logo_sha256 ~ '^[0-9a-f]{64}$'),
    ADD COLUMN icon_sha256 CHAR(64) CHECK (icon_sha256 ~ '^[0-9a-f]{64}$'),
    ADD COLUMN store_url VARCHAR(300),
    ADD COLUMN pwa_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN store_app BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN from_license BOOLEAN NOT NULL DEFAULT FALSE;

COMMENT ON COLUMN core_mobile_brand_configs.store_app IS
    'The workspace has its own Play Store app; only such a brand locks the app to the workspace.';

-- Rows entered before this migration exist only for workspaces with their own app.
UPDATE core_mobile_brand_configs SET store_app = TRUE;

-- Public images (logo and icon) copied from the dashboard, addressed by content hash.
CREATE TABLE core_brand_assets (
    sha256 CHAR(64) PRIMARY KEY CHECK (sha256 ~ '^[0-9a-f]{64}$'),
    mime_type VARCHAR(40) NOT NULL CHECK (mime_type IN ('image/png', 'image/jpeg', 'image/webp')),
    content BYTEA NOT NULL CHECK (octet_length(content) <= 1048576),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
