-- ACT-11: kebijakan persetujuan CRUD berjenjang dan kolom metadata pada mod_approval_requests.

CREATE TABLE mod_approval_policies (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    feature_key VARCHAR(120) NOT NULL,
    actions TEXT[] NOT NULL DEFAULT ARRAY['create', 'edit', 'delete'],
    approver_roles TEXT[] NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (cardinality(approver_roles) >= 1),
    UNIQUE (scope_id, feature_key)
);

ALTER TABLE mod_approval_policies ENABLE ROW LEVEL SECURITY;
ALTER TABLE mod_approval_policies FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_approval_policies ON mod_approval_policies
    USING (postren_scope_allowed(scope_type, scope_id));

ALTER TABLE mod_approval_requests
    ADD COLUMN IF NOT EXISTS feature_key VARCHAR(120),
    ADD COLUMN IF NOT EXISTS action VARCHAR(16)
        CHECK (action IS NULL OR action IN ('create', 'edit', 'delete')),
    ADD COLUMN IF NOT EXISTS payload JSONB,
    ADD COLUMN IF NOT EXISTS title VARCHAR(240);
