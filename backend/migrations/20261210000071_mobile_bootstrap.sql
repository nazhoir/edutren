-- T-270/T-272/T-273: bootstrap aplikasi mobile. Kebijakan fitur per merek
-- (bisa ditarik tanpa rilis toko) dan kebijakan OTA per merek/platform.
-- Keduanya ber-tenant; bootstrap hanya membaca baris yang lingkupnya cocok.

CREATE TABLE core_mobile_feature_policies (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    -- NULL = berlaku untuk semua merek/modul/peran dalam lingkup.
    brand_slug VARCHAR(60),
    module_code VARCHAR(60),
    feature_code VARCHAR(80) NOT NULL,
    role_code VARCHAR(60),
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    -- Versi aplikasi minimum; klien lebih tua tidak menerima fitur ini.
    min_app_version VARCHAR(20),
    rollout_percent SMALLINT NOT NULL DEFAULT 100
        CHECK (rollout_percent BETWEEN 0 AND 100),
    channel VARCHAR(20) NOT NULL DEFAULT 'production'
        CHECK (channel IN ('development', 'preview', 'production')),
    updated_by UUID REFERENCES core_users (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- NULL diperlakukan sebagai '' supaya satu kombinasi hanya punya satu baris.
CREATE UNIQUE INDEX uq_mobile_feature_policies
    ON core_mobile_feature_policies (
        scope_type,
        scope_id,
        COALESCE(brand_slug, ''),
        COALESCE(module_code, ''),
        feature_code,
        COALESCE(role_code, ''),
        channel
    );
CREATE INDEX idx_mobile_feature_policies_scope
    ON core_mobile_feature_policies (scope_type, scope_id, module_code);

ALTER TABLE core_mobile_feature_policies ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_mobile_feature_policies FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mobile_feature_policies ON core_mobile_feature_policies
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE core_mobile_ota_channels (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    brand_slug VARCHAR(60) NOT NULL,
    platform VARCHAR(10) NOT NULL CHECK (platform IN ('android', 'ios')),
    channel VARCHAR(20) NOT NULL
        CHECK (channel IN ('development', 'preview', 'production')),
    -- `runtimeVersion`: naik saat modul native berubah; build JS harus cocok.
    runtime_version VARCHAR(40) NOT NULL,
    min_app_version VARCHAR(20),
    rollout_percent SMALLINT NOT NULL DEFAULT 100
        CHECK (rollout_percent BETWEEN 0 AND 100),
    -- Mematikan baris = menarik pembaruan (rollback) tanpa menghapus riwayat.
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    release_notes TEXT,
    updated_by UUID REFERENCES core_users (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id, brand_slug, platform, channel)
);

CREATE INDEX idx_mobile_ota_channels_scope
    ON core_mobile_ota_channels (scope_type, scope_id, brand_slug, platform);

ALTER TABLE core_mobile_ota_channels ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_mobile_ota_channels FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mobile_ota_channels ON core_mobile_ota_channels
    USING (postren_scope_allowed(scope_type, scope_id));
