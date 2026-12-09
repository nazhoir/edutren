CREATE TABLE core_persons (
    id UUID PRIMARY KEY,
    owner_foundation_id UUID REFERENCES core_foundations(id),
    owner_institution_id UUID REFERENCES core_institutions(id),
    nik VARCHAR(20) NOT NULL,
    kk_number VARCHAR(20),
    citizenship VARCHAR(10) NOT NULL DEFAULT 'WNI',
    full_name VARCHAR(200) NOT NULL,
    birth_place VARCHAR(100) NOT NULL,
    birth_date DATE NOT NULL,
    gender CHAR(1) NOT NULL CHECK (gender IN ('L', 'P')),
    religion VARCHAR(30),
    blood_type VARCHAR(5),
    email CITEXT,
    phone VARCHAR(25),
    address_line TEXT,
    mother_name VARCHAR(200),
    father_name VARCHAR(200),
    marital_status VARCHAR(20),
    spouse_name VARCHAR(200),
    photo_key TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ
);

CREATE UNIQUE INDEX uq_persons_foundation_nik
    ON core_persons (owner_foundation_id, nik)
    WHERE owner_foundation_id IS NOT NULL AND deleted_at IS NULL;

CREATE UNIQUE INDEX uq_persons_institution_nik
    ON core_persons (owner_institution_id, nik)
    WHERE owner_institution_id IS NOT NULL AND owner_foundation_id IS NULL AND deleted_at IS NULL;

CREATE TABLE core_users (
    id UUID PRIMARY KEY,
    email CITEXT UNIQUE,
    phone VARCHAR(25) UNIQUE,
    full_name VARCHAR(200) NOT NULL,
    password_hash TEXT NOT NULL,
    person_id UUID REFERENCES core_persons(id),
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    last_login_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_user_contact CHECK (email IS NOT NULL OR phone IS NOT NULL)
);

CREATE TABLE core_refresh_tokens (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES core_users(id) ON DELETE CASCADE,
    token_hash VARCHAR(128) NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_refresh_tokens_user_active
    ON core_refresh_tokens (user_id)
    WHERE revoked_at IS NULL;

CREATE TABLE core_context_memberships (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES core_users(id) ON DELETE CASCADE,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION', 'GUARDIAN', 'STUDENT')),
    foundation_id UUID REFERENCES core_foundations(id),
    institution_id UUID REFERENCES core_institutions(id),
    role_code VARCHAR(50) NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_context_memberships_user
    ON core_context_memberships (user_id)
    WHERE is_active = TRUE;

CREATE TABLE core_workspace_modules (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    module_code VARCHAR(50) NOT NULL,
    is_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    installed_by_user_id UUID REFERENCES core_users(id),
    installed_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id, module_code)
);

CREATE INDEX idx_workspace_modules_enabled
    ON core_workspace_modules (scope_type, scope_id, module_code)
    WHERE is_enabled = TRUE;

CREATE TABLE core_workspace_entitlements (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    plan_type VARCHAR(30) NOT NULL DEFAULT 'ONE_APP_FREE',
    max_paid_modules SMALLINT NOT NULL DEFAULT 1,
    mobile_app_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    custom_branding_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    valid_until TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id)
);

CREATE TABLE core_mobile_brand_configs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    brand_slug VARCHAR(60) NOT NULL UNIQUE,
    app_display_name VARCHAR(60) NOT NULL,
    android_package_name VARCHAR(120),
    ios_bundle_id VARCHAR(120),
    primary_color_hex VARCHAR(10) NOT NULL DEFAULT '#0F766E',
    icon_asset_key TEXT,
    splash_asset_key TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id)
);

CREATE TABLE core_sequences (
    id UUID PRIMARY KEY,
    scope_id UUID NOT NULL,
    sequence_key VARCHAR(60) NOT NULL,
    period_key VARCHAR(20) NOT NULL,
    current_value BIGINT NOT NULL DEFAULT 0,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, sequence_key, period_key)
);

CREATE TABLE core_audit_logs (
    id UUID NOT NULL,
    actor_user_id UUID,
    foundation_id UUID,
    institution_id UUID,
    entity_table VARCHAR(80) NOT NULL,
    entity_id UUID NOT NULL,
    action VARCHAR(40) NOT NULL,
    before_state JSONB,
    after_state JSONB,
    ip_address VARCHAR(64),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (id, created_at)
) PARTITION BY RANGE (created_at);

CREATE TABLE core_audit_logs_default PARTITION OF core_audit_logs DEFAULT;

CREATE INDEX idx_audit_logs_entity
    ON core_audit_logs (entity_table, entity_id, created_at DESC);

-- PostgreSQL Row-Level Security (RLS) baseline for tenant-scoped tables
ALTER TABLE core_persons ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_persons ON core_persons
    USING (
        current_setting('app.bypass_rls', true) = 'on'
        OR (owner_institution_id IS NOT NULL AND owner_institution_id::text = current_setting('app.current_institution_id', true))
        OR (owner_foundation_id IS NOT NULL AND owner_foundation_id::text = current_setting('app.current_foundation_id', true))
    );
