-- WP-2.3 / T-052: akses kasus BK terbatas (K-19).

-- T-052 / K-19: konselor penanggung jawab dan akses per kasus.
ALTER TABLE bk_cases
    ADD COLUMN IF NOT EXISTS counselor_user_id UUID REFERENCES core_users (id) ON DELETE SET NULL;
CREATE INDEX IF NOT EXISTS idx_bk_cases_counselor ON bk_cases (counselor_user_id);

CREATE TABLE bk_case_access (
    case_id UUID NOT NULL REFERENCES bk_cases (id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES core_users (id) ON DELETE CASCADE,
    granted_by UUID NOT NULL REFERENCES core_users (id),
    granted_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ,
    PRIMARY KEY (case_id, user_id)
);

ALTER TABLE bk_case_access ENABLE ROW LEVEL SECURITY;
ALTER TABLE bk_case_access FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_child_bk_case_access ON bk_case_access
    USING (EXISTS (SELECT 1 FROM bk_cases c
                   WHERE c.id = bk_case_access.case_id
                     AND postren_scope_allowed(c.scope_type, c.scope_id)));
