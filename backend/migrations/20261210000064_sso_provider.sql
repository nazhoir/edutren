-- T-240/T-241: penyedia OIDC `sso` minimal. Klien terdaftar per target domain
-- (WORKSPACE | GROUP | MODULE), kode otorisasi sekali pakai dengan PKCE, dan sesi
-- login terpusat yang dipakai bersama seluruh domain berbasis sama.
CREATE TABLE core_sso_clients (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    -- `client_id` publik (bukan rahasia) dan hash `client_secret` (Argon2id).
    client_id VARCHAR(120) NOT NULL UNIQUE,
    client_secret_hash TEXT,
    name VARCHAR(160) NOT NULL,
    target_type VARCHAR(20) NOT NULL CHECK (target_type IN ('WORKSPACE', 'GROUP', 'MODULE')),
    target_code VARCHAR(40),
    redirect_uris TEXT[] NOT NULL DEFAULT '{}',
    post_logout_redirect_uris TEXT[] NOT NULL DEFAULT '{}',
    -- `aud` pada access token; default sama dengan `client_id`.
    audience VARCHAR(120) NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_sso_clients_target CHECK (
        (target_type = 'WORKSPACE' AND target_code IS NULL)
        OR (target_type IN ('GROUP', 'MODULE') AND target_code IS NOT NULL)
    )
);

CREATE UNIQUE INDEX uq_sso_clients_target
    ON core_sso_clients (scope_type, scope_id, target_type, target_code)
    NULLS NOT DISTINCT;

-- Sesi login terpusat (cookie HttpOnly hanya di domain login). `token_version`
-- mengikuti `core_users` sehingga pencabutan sesi (T-061) berlaku juga di SSO.
CREATE TABLE core_sso_sessions (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    user_id UUID NOT NULL,
    session_hash VARCHAR(128) NOT NULL UNIQUE,
    token_version INTEGER NOT NULL DEFAULT 0,
    user_agent VARCHAR(300),
    ip_address VARCHAR(64),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_seen_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ
);

CREATE INDEX idx_sso_sessions_user ON core_sso_sessions (user_id);
CREATE INDEX idx_sso_sessions_scope ON core_sso_sessions (scope_type, scope_id);

-- Kode otorisasi sekali pakai. Hanya hash yang disimpan; PKCE S256 wajib.
CREATE TABLE core_sso_auth_codes (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    client_id VARCHAR(120) NOT NULL,
    session_id UUID NOT NULL,
    user_id UUID NOT NULL,
    code_hash VARCHAR(128) NOT NULL UNIQUE,
    redirect_uri TEXT NOT NULL,
    code_challenge VARCHAR(128) NOT NULL,
    code_challenge_method VARCHAR(10) NOT NULL DEFAULT 'S256'
        CHECK (code_challenge_method IN ('S256', 'plain')),
    scope TEXT NOT NULL DEFAULT 'openid profile',
    nonce VARCHAR(200),
    -- `auth_time` OIDC: kapan pengguna benar-benar login.
    authenticated_at TIMESTAMPTZ NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    consumed_at TIMESTAMPTZ
);

CREATE INDEX idx_sso_auth_codes_client ON core_sso_auth_codes (client_id);

-- Klien otomatis untuk setiap binding domain yang sudah ada (T-241). Satu klien
-- per target; hostname utama (atau yang paling tua) menjadi redirect URI.
INSERT INTO core_sso_clients (
    id, scope_type, scope_id, client_id, name, target_type, target_code,
    redirect_uris, audience
)
SELECT gen_random_uuid(), s.scope_type, s.scope_id, s.client_id, s.hostname,
       s.target_type, s.target_code, s.redirect_uris, s.client_id
FROM (
    SELECT DISTINCT ON (b.scope_type, b.scope_id, b.target_type, b.target_code)
           b.scope_type,
           b.scope_id,
           b.hostname,
           b.target_type,
           b.target_code,
           'edutren-' || lower(b.target_type) || '-' || replace(b.id::text, '-', '')
               AS client_id,
           ARRAY['https://' || b.hostname || '/auth/callback'] AS redirect_uris
    FROM core_domain_bindings b
    WHERE b.verification_status = 'VERIFIED'
    ORDER BY b.scope_type, b.scope_id, b.target_type, b.target_code,
             b.is_primary DESC, b.created_at
) s
ON CONFLICT (client_id) DO NOTHING;

ALTER TABLE core_sso_clients ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_sso_clients FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_sso_clients ON core_sso_clients
    USING (edutren_scope_allowed(scope_type, scope_id));

ALTER TABLE core_sso_sessions ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_sso_sessions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_sso_sessions ON core_sso_sessions
    USING (edutren_scope_allowed(scope_type, scope_id));

ALTER TABLE core_sso_auth_codes ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_sso_auth_codes FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_sso_auth_codes ON core_sso_auth_codes
    USING (edutren_scope_allowed(scope_type, scope_id));
