-- Letter Builder: reusable letterheads, assets, signer profiles, expanded templates,
-- version history snapshots, verification tokens, and lifecycle fields (m_letters only).
-- Purely additive (expand-only) and backwards compatible with existing rows.

CREATE TABLE IF NOT EXISTS m_letters.ltr_letterheads (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(160) NOT NULL,
    mode VARCHAR(16) NOT NULL DEFAULT 'MANUAL' CHECK (mode IN ('MANUAL', 'IMAGE')),
    config_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    is_default BOOLEAN NOT NULL DEFAULT FALSE,
    created_by UUID REFERENCES core_users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, name)
);

ALTER TABLE m_letters.ltr_letterheads ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_letters.ltr_letterheads FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_ltr_letterheads ON m_letters.ltr_letterheads
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE IF NOT EXISTS m_letters.ltr_assets (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    kind VARCHAR(24) NOT NULL CHECK (kind IN (
        'LETTERHEAD', 'LOGO', 'SIGNATURE', 'STAMP', 'QR_LOGO', 'BODY_IMAGE'
    )),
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

CREATE INDEX IF NOT EXISTS idx_ltr_assets_scope_kind
    ON m_letters.ltr_assets (scope_type, scope_id, kind, created_at DESC);

ALTER TABLE m_letters.ltr_assets ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_letters.ltr_assets FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_ltr_assets ON m_letters.ltr_assets
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE IF NOT EXISTS m_letters.ltr_signer_profiles (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    label VARCHAR(160) NOT NULL,
    opening_phrase VARCHAR(120),
    role_title VARCHAR(160) NOT NULL,
    full_name VARCHAR(160) NOT NULL,
    identity_label VARCHAR(40) DEFAULT 'NIP',
    identity_number VARCHAR(80),
    rank_title VARCHAR(120),
    signature_asset_id UUID REFERENCES m_letters.ltr_assets (id) ON DELETE SET NULL,
    stamp_asset_id UUID REFERENCES m_letters.ltr_assets (id) ON DELETE SET NULL,
    extra_info VARCHAR(240),
    is_default BOOLEAN NOT NULL DEFAULT FALSE,
    created_by UUID REFERENCES core_users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, label)
);

ALTER TABLE m_letters.ltr_signer_profiles ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_letters.ltr_signer_profiles FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_ltr_signer_profiles ON m_letters.ltr_signer_profiles
    USING (edutren_scope_allowed(scope_type, scope_id));

ALTER TABLE m_letters.ltr_templates
    ADD COLUMN IF NOT EXISTS description VARCHAR(300),
    ADD COLUMN IF NOT EXISTS is_favorite BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS is_default BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS access_role VARCHAR(40),
    ADD COLUMN IF NOT EXISTS letterhead_id UUID REFERENCES m_letters.ltr_letterheads (id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS number_kind VARCHAR(40),
    ADD COLUMN IF NOT EXISTS design_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN IF NOT EXISTS signers_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN IF NOT EXISTS qr_config_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN IF NOT EXISTS header_text TEXT,
    ADD COLUMN IF NOT EXISTS footer_text TEXT;

ALTER TABLE m_letters.ltr_templates
    DROP CONSTRAINT IF EXISTS ltr_templates_category_check;
ALTER TABLE m_letters.ltr_templates
    ADD CONSTRAINT ltr_templates_category_check CHECK (category IN (
        'KETERANGAN', 'REKOMENDASI', 'TUGAS', 'UNDANGAN', 'KEPUTUSAN',
        'PANGGILAN', 'PEMBERITAHUAN', 'IZIN', 'MUTASI', 'EDARAN',
        'PERMOHONAN', 'BERITA_ACARA'
    ));

ALTER TABLE m_letters.mod_letters
    DROP CONSTRAINT IF EXISTS mod_letters_status_check;
ALTER TABLE m_letters.mod_letters
    ADD CONSTRAINT mod_letters_status_check CHECK (status IN (
        'DRAFT', 'PENDING', 'FINAL', 'APPROVED', 'SIGNED', 'PUBLISHED', 'REVOKED', 'CANCELLED'
    ));

ALTER TABLE m_letters.mod_letters
    ADD COLUMN IF NOT EXISTS letterhead_id UUID REFERENCES m_letters.ltr_letterheads (id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS attachment VARCHAR(120),
    ADD COLUMN IF NOT EXISTS recipient_role VARCHAR(160),
    ADD COLUMN IF NOT EXISTS recipient_address TEXT,
    ADD COLUMN IF NOT EXISTS design_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN IF NOT EXISTS signers_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN IF NOT EXISTS qr_config_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN IF NOT EXISTS header_text TEXT,
    ADD COLUMN IF NOT EXISTS footer_text TEXT,
    ADD COLUMN IF NOT EXISTS number_manual BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS verification_token VARCHAR(64),
    ADD COLUMN IF NOT EXISTS version_no INTEGER NOT NULL DEFAULT 1,
    ADD COLUMN IF NOT EXISTS revised_from_id UUID REFERENCES m_letters.mod_letters (id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS published_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS published_by UUID REFERENCES core_users (id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS cancelled_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS cancelled_by UUID REFERENCES core_users (id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS cancellation_reason TEXT,
    ADD COLUMN IF NOT EXISTS updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW();

CREATE UNIQUE INDEX IF NOT EXISTS uq_mod_letters_verification_token
    ON m_letters.mod_letters (verification_token)
    WHERE verification_token IS NOT NULL;

CREATE TABLE IF NOT EXISTS m_letters.ltr_letter_revisions (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    letter_id UUID NOT NULL REFERENCES m_letters.mod_letters (id) ON DELETE CASCADE,
    version_no INTEGER NOT NULL,
    status VARCHAR(20) NOT NULL,
    title VARCHAR(200) NOT NULL,
    body TEXT NOT NULL,
    design_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    signers_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    qr_config_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    change_note VARCHAR(300),
    created_by UUID REFERENCES core_users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (letter_id, version_no)
);

CREATE INDEX IF NOT EXISTS idx_ltr_revisions_letter
    ON m_letters.ltr_letter_revisions (letter_id, version_no DESC);

ALTER TABLE m_letters.ltr_letter_revisions ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_letters.ltr_letter_revisions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_ltr_letter_revisions ON m_letters.ltr_letter_revisions
    USING (edutren_scope_allowed(scope_type, scope_id));
