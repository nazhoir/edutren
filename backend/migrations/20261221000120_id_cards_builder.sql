-- ID Card Builder: reusable assets, extended template metadata, and unguessable public QR tokens (m_id_cards only).
-- Purely additive (expand-only) and backwards compatible with existing rows.

CREATE TABLE IF NOT EXISTS m_id_cards.mod_id_card_assets (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    kind VARCHAR(24) NOT NULL CHECK (kind IN ('LOGO', 'BACKGROUND', 'SIGNATURE', 'STAMP', 'DECORATION')),
    name VARCHAR(160) NOT NULL,
    mime_type VARCHAR(64) NOT NULL CHECK (mime_type IN (
        'image/png', 'image/jpeg', 'image/webp', 'image/svg+xml'
    )),
    size_bytes INTEGER NOT NULL CHECK (size_bytes > 0),
    sha256_hex VARCHAR(64) NOT NULL,
    data_base64 TEXT NOT NULL,
    created_by UUID REFERENCES core_users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_id_card_assets_scope_kind
    ON m_id_cards.mod_id_card_assets (scope_type, scope_id, kind, created_at DESC);

ALTER TABLE m_id_cards.mod_id_card_assets ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_id_cards.mod_id_card_assets FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_id_card_assets ON m_id_cards.mod_id_card_assets
    USING (edutren_scope_allowed(scope_type, scope_id));

ALTER TABLE m_id_cards.mod_id_card_templates
    ADD COLUMN IF NOT EXISTS category VARCHAR(40) NOT NULL DEFAULT 'GENERAL',
    ADD COLUMN IF NOT EXISTS description VARCHAR(300),
    ADD COLUMN IF NOT EXISTS width_mm DOUBLE PRECISION,
    ADD COLUMN IF NOT EXISTS height_mm DOUBLE PRECISION,
    ADD COLUMN IF NOT EXISTS is_default BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS is_favorite BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS access_role VARCHAR(40),
    ADD COLUMN IF NOT EXISTS show_photo_on_verify BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN IF NOT EXISTS updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW();

ALTER TABLE m_id_cards.mod_id_cards
    ADD COLUMN IF NOT EXISTS public_token VARCHAR(64);

UPDATE m_id_cards.mod_id_cards
SET public_token = encode(gen_random_bytes(24), 'hex')
WHERE public_token IS NULL;

CREATE UNIQUE INDEX IF NOT EXISTS uq_mod_id_cards_public_token
    ON m_id_cards.mod_id_cards (public_token)
    WHERE public_token IS NOT NULL;
