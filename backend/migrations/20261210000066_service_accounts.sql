-- T-244: akun layanan untuk integrasi (API key) dengan izin terbatas, rotasi,
-- dan audit. Kunci hanya disimpan sebagai hash SHA-256; nilai mentah muncul
-- sekali saat dibuat/dirotasi.
CREATE TABLE core_service_accounts (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    code VARCHAR(60) NOT NULL,
    name VARCHAR(160) NOT NULL,
    description TEXT,
    -- Peran menentukan izin efektif; peran ber-izin `manage` (admin) ditolak
    -- oleh lapisan aplikasi (T-244: tanpa hak admin).
    role_code VARCHAR(40) NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_by UUID REFERENCES core_users (id),
    last_used_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_service_accounts_scope_code UNIQUE (scope_type, scope_id, code)
);

CREATE INDEX idx_service_accounts_scope
    ON core_service_accounts (scope_type, scope_id);

CREATE TABLE core_api_keys (
    id UUID PRIMARY KEY,
    service_account_id UUID NOT NULL REFERENCES core_service_accounts (id) ON DELETE CASCADE,
    -- Awalan kunci (bukan rahasia) untuk ditampilkan di UI: `pk_xxxxxxxx`.
    key_prefix VARCHAR(20) NOT NULL,
    key_hash VARCHAR(128) NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    rotated_from UUID REFERENCES core_api_keys (id),
    last_used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_api_keys_account ON core_api_keys (service_account_id);

ALTER TABLE core_service_accounts ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_service_accounts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_service_accounts ON core_service_accounts
    USING (postren_scope_allowed(scope_type, scope_id));

-- Kunci dibaca lewat subquery ke akunnya agar isolasi tenant tetap berlaku.
ALTER TABLE core_api_keys ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_api_keys FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_api_keys ON core_api_keys
    USING (EXISTS (
        SELECT 1 FROM core_service_accounts a
         WHERE a.id = core_api_keys.service_account_id
           AND postren_scope_allowed(a.scope_type, a.scope_id)
    ));
