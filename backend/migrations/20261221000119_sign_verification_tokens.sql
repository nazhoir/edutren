-- Digital signature: unguessable verification token and non-sensitive document metadata (m_sign only).
-- Purely additive (expand-only) and backwards compatible with existing rows.

ALTER TABLE m_sign.mod_sign_documents
    ADD COLUMN IF NOT EXISTS verification_token VARCHAR(64),
    ADD COLUMN IF NOT EXISTS document_meta_json JSONB NOT NULL DEFAULT '{}'::jsonb;

CREATE UNIQUE INDEX IF NOT EXISTS uq_mod_sign_documents_verification_token
    ON m_sign.mod_sign_documents (verification_token)
    WHERE verification_token IS NOT NULL;
