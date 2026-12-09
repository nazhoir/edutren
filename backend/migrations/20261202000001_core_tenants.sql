CREATE EXTENSION IF NOT EXISTS pgcrypto;
CREATE EXTENSION IF NOT EXISTS citext;

CREATE TABLE core_foundations (
    id UUID PRIMARY KEY,
    code VARCHAR(32) NOT NULL UNIQUE,
    name VARCHAR(200) NOT NULL,
    legal_deed_no VARCHAR(100),
    npwp VARCHAR(30),
    address TEXT,
    logo_key TEXT,
    subscription_tier VARCHAR(30) NOT NULL DEFAULT 'ONE_APP_FREE',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ
);

CREATE TABLE core_institutions (
    id UUID PRIMARY KEY,
    foundation_id UUID REFERENCES core_foundations(id),
    governance_mode VARCHAR(20) NOT NULL CHECK (governance_mode IN ('STANDALONE', 'MANAGED', 'AFFILIATED')),
    category VARCHAR(20) NOT NULL CHECK (category IN ('FORMAL', 'PESANTREN', 'NON_FORMAL', 'HIGHER_ED')),
    sub_type VARCHAR(40),
    reg_number VARCHAR(50),
    code VARCHAR(32) NOT NULL UNIQUE,
    name VARCHAR(200) NOT NULL,
    timezone VARCHAR(40) NOT NULL DEFAULT 'Asia/Jakarta',
    latitude DOUBLE PRECISION,
    longitude DOUBLE PRECISION,
    geofence_radius_m INTEGER NOT NULL DEFAULT 100,
    terminology_overrides JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ,
    CONSTRAINT chk_standalone_no_foundation CHECK (
        (governance_mode = 'STANDALONE' AND foundation_id IS NULL)
        OR (governance_mode IN ('MANAGED', 'AFFILIATED') AND foundation_id IS NOT NULL)
    )
);

CREATE INDEX idx_institutions_foundation_active
    ON core_institutions (foundation_id)
    WHERE deleted_at IS NULL AND foundation_id IS NOT NULL;

CREATE TABLE core_foundation_institution_links (
    id UUID PRIMARY KEY,
    foundation_id UUID NOT NULL REFERENCES core_foundations(id),
    institution_id UUID NOT NULL REFERENCES core_institutions(id),
    proposed_mode VARCHAR(20) NOT NULL CHECK (proposed_mode IN ('MANAGED', 'AFFILIATED')),
    status VARCHAR(30) NOT NULL CHECK (
        status IN ('PENDING_INSTITUTION', 'PENDING_FOUNDATION', 'ACTIVE', 'DETACH_REQUESTED', 'DETACHED')
    ),
    sharing_policy JSONB NOT NULL DEFAULT '{"share_person_directory": true, "share_finance_reports": false}'::jsonb,
    initiated_by_user_id UUID NOT NULL,
    approved_by_user_id UUID,
    linked_at TIMESTAMPTZ,
    detached_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_org_links_active
    ON core_foundation_institution_links (foundation_id, institution_id)
    WHERE status = 'ACTIVE';
