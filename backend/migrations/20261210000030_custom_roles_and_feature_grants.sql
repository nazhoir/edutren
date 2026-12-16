-- ACT-10: peran kustom dan override akses fitur per peran (view/create/edit/delete).

CREATE TABLE core_custom_roles (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    code VARCHAR(60) NOT NULL,
    label VARCHAR(120) NOT NULL,
    description TEXT,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, code)
);

ALTER TABLE core_custom_roles ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_custom_roles FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_core_custom_roles ON core_custom_roles
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE core_custom_role_permissions (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    role_id UUID NOT NULL REFERENCES core_custom_roles (id) ON DELETE CASCADE,
    permission VARCHAR(40) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (role_id, permission)
);

ALTER TABLE core_custom_role_permissions ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_custom_role_permissions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_core_custom_role_permissions ON core_custom_role_permissions
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE core_role_feature_grants (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    role_code VARCHAR(60) NOT NULL,
    feature_key VARCHAR(120) NOT NULL,
    can_view BOOLEAN NOT NULL DEFAULT FALSE,
    can_create BOOLEAN NOT NULL DEFAULT FALSE,
    can_edit BOOLEAN NOT NULL DEFAULT FALSE,
    can_delete BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, role_code, feature_key)
);

CREATE INDEX idx_role_feature_grants_lookup
    ON core_role_feature_grants (scope_id, role_code);

ALTER TABLE core_role_feature_grants ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_role_feature_grants FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_core_role_feature_grants ON core_role_feature_grants
    USING (postren_scope_allowed(scope_type, scope_id));
