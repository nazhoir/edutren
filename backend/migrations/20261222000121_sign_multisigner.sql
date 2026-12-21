-- Digital signature: multi-signer co-signature table (m_sign only).
-- Keeps mod_sign_documents.status IN ('SEALED', 'REVOKED') untouched so the
-- BR-GOV-02 immutability trigger remains intact.

CREATE TABLE IF NOT EXISTS m_sign.mod_sign_signers (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    document_id UUID NOT NULL REFERENCES m_sign.mod_sign_documents (id) ON DELETE RESTRICT,
    signer_user_id UUID REFERENCES core_users (id) ON DELETE SET NULL,
    signer_name VARCHAR(160) NOT NULL,
    signer_role VARCHAR(120),
    step_order INT NOT NULL DEFAULT 1 CHECK (step_order >= 1),
    status VARCHAR(20) NOT NULL DEFAULT 'PENDING'
        CHECK (status IN ('PENDING', 'SIGNED', 'DECLINED')),
    signed_at TIMESTAMPTZ,
    ip_address VARCHAR(64),
    user_agent TEXT,
    note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_mod_sign_signers_doc_order
    ON m_sign.mod_sign_signers (document_id, step_order, created_at);

CREATE INDEX IF NOT EXISTS idx_mod_sign_signers_scope_user
    ON m_sign.mod_sign_signers (scope_type, scope_id, signer_user_id, status);

ALTER TABLE m_sign.mod_sign_signers ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_sign.mod_sign_signers FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_sign_signers ON m_sign.mod_sign_signers
    USING (edutren_scope_allowed(scope_type, scope_id));
