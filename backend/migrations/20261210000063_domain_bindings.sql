-- T-230: pengikatan domain ber-target (WORKSPACE | GROUP | MODULE) menggantikan
-- `core_workspace_domains` sebagai sumber perutean berbasis Host. Prioritas
-- penentuan: target paling spesifik (MODULE > GROUP > WORKSPACE) dan
-- `path_prefix` terpanjang; satu `is_primary` per target.
CREATE TABLE core_domain_bindings (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    target_type VARCHAR(20) NOT NULL CHECK (target_type IN ('WORKSPACE', 'GROUP', 'MODULE')),
    target_code VARCHAR(40),
    hostname VARCHAR(253) NOT NULL,
    path_prefix VARCHAR(120) NOT NULL DEFAULT '/',
    kind VARCHAR(20) NOT NULL DEFAULT 'PLATFORM_SUBDOMAIN'
        CHECK (kind IN ('PLATFORM_SUBDOMAIN', 'CUSTOM')),
    is_primary BOOLEAN NOT NULL DEFAULT TRUE,
    -- T-232: hanya hostname VERIFIED yang dilayani dan mendapat sertifikat.
    verification_status VARCHAR(20) NOT NULL DEFAULT 'PENDING'
        CHECK (verification_status IN ('PENDING', 'VERIFIED', 'FAILED')),
    verification_token VARCHAR(80),
    tls_status VARCHAR(20) NOT NULL DEFAULT 'PENDING'
        CHECK (tls_status IN ('PENDING', 'ACTIVE', 'FAILED')),
    sso_mode VARCHAR(20) NOT NULL DEFAULT 'LOCAL',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_domain_bindings_target CHECK (
        (target_type = 'WORKSPACE' AND target_code IS NULL)
        OR (target_type IN ('GROUP', 'MODULE') AND target_code IS NOT NULL)
    ),
    CONSTRAINT chk_domain_bindings_path CHECK (path_prefix LIKE '/%')
);

-- Hostname unik global (blueprint §6.2).
CREATE UNIQUE INDEX uq_domain_bindings_host_path
    ON core_domain_bindings (hostname, path_prefix);

CREATE UNIQUE INDEX uq_domain_bindings_primary
    ON core_domain_bindings (scope_type, scope_id, target_type, target_code)
    NULLS NOT DISTINCT
    WHERE is_primary;

CREATE INDEX idx_domain_bindings_scope
    ON core_domain_bindings (scope_type, scope_id);

-- Migrasi data lama: domain utama menjadi WORKSPACE, subdomain modul menjadi
-- MODULE. `core_workspace_domains` dibiarkan sebagai arsip historis.
INSERT INTO core_domain_bindings (
    id, scope_type, scope_id, target_type, target_code, hostname, path_prefix,
    kind, is_primary, verification_status, tls_status, created_at, updated_at
)
SELECT id, scope_type, scope_id,
       CASE WHEN module_code IS NULL THEN 'WORKSPACE' ELSE 'MODULE' END,
       module_code, hostname, '/',
       'PLATFORM_SUBDOMAIN', TRUE, 'VERIFIED', 'ACTIVE', created_at, updated_at
FROM core_workspace_domains;

ALTER TABLE core_domain_bindings ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_domain_bindings FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_domain_bindings ON core_domain_bindings
    USING (edutren_scope_allowed(scope_type, scope_id));
