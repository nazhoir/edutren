-- T-242: IdP eksternal (Google Workspace, Microsoft Entra) sebagai upstream.
-- Rahasia klien tidak disimpan di database: operator mengisinya lewat env
-- (`EDUTREN_SSO_GOOGLE_CLIENT_ID/SECRET`, `EDUTREN_SSO_MICROSOFT_*`), sehingga
-- tabel ini hanya memuat kebijakan per ruang kerja.
CREATE TABLE core_sso_upstream_policies (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    provider VARCHAR(20) NOT NULL CHECK (provider IN ('GOOGLE', 'MICROSOFT')),
    -- Daftar domain email yang boleh masuk (kosong = semua domain).
    allowed_domains TEXT[] NOT NULL DEFAULT '{}',
    -- false = pengguna harus sudah punya akun Edutren dengan email itu.
    auto_provision BOOLEAN NOT NULL DEFAULT FALSE,
    is_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_sso_upstream_policy UNIQUE (scope_type, scope_id, provider)
);

CREATE INDEX idx_sso_upstream_policies_scope
    ON core_sso_upstream_policies (scope_type, scope_id);

-- Tiket login sekali pakai: jembatan dari callback upstream (browser) ke
-- penukaran sesi platform di frontend, tanpa menaruh token di URL.
CREATE TABLE core_sso_login_tickets (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    provider VARCHAR(20) NOT NULL,
    user_id UUID NOT NULL,
    ticket_hash VARCHAR(128) NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    consumed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_sso_login_tickets_user ON core_sso_login_tickets (user_id);
CREATE INDEX idx_sso_login_tickets_scope
    ON core_sso_login_tickets (scope_type, scope_id);

ALTER TABLE core_sso_upstream_policies ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_sso_upstream_policies FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_sso_upstream_policies ON core_sso_upstream_policies
    USING (edutren_scope_allowed(scope_type, scope_id));

ALTER TABLE core_sso_login_tickets ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_sso_login_tickets FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_sso_login_tickets ON core_sso_login_tickets
    USING (edutren_scope_allowed(scope_type, scope_id));
