-- T-246: MFA opsional (TOTP + kode pemulihan) dengan kebijakan per peran.
-- Tabel milik pengguna tidak ber-RLS seperti `core_users`/`core_refresh_tokens`
-- (dibaca saat login sebelum konteks tenant diketahui).
CREATE TABLE core_user_mfa (
    user_id UUID PRIMARY KEY REFERENCES core_users (id) ON DELETE CASCADE,
    -- Rahasia TOTP base32; hanya dibaca server. NULL kan berarti belum dikonfirmasi.
    secret VARCHAR(64) NOT NULL,
    confirmed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE core_mfa_recovery_codes (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES core_users (id) ON DELETE CASCADE,
    code_hash VARCHAR(128) NOT NULL,
    used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_mfa_recovery_code UNIQUE (user_id, code_hash)
);

CREATE INDEX idx_mfa_recovery_user ON core_mfa_recovery_codes (user_id);

-- Kebijakan per peran dalam ruang kerja: baris hanya ada untuk peran yang wajib
-- MFA; tanpa baris berarti opsional.
CREATE TABLE core_mfa_role_policies (
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    role_code VARCHAR(40) NOT NULL,
    updated_by UUID REFERENCES core_users (id),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (scope_type, scope_id, role_code)
);

ALTER TABLE core_mfa_role_policies ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_mfa_role_policies FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mfa_policies ON core_mfa_role_policies
    USING (edutren_scope_allowed(scope_type, scope_id));
