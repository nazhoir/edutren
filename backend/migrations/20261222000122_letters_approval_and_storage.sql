-- Letters: link to approval queue request and optional private file storage ref for assets (m_letters only).
-- Purely additive (expand-only) and backwards compatible with existing inline base64 rows.

ALTER TABLE m_letters.mod_letters
    ADD COLUMN IF NOT EXISTS approval_request_id UUID;

CREATE INDEX IF NOT EXISTS idx_mod_letters_approval_request
    ON m_letters.mod_letters (approval_request_id)
    WHERE approval_request_id IS NOT NULL;

ALTER TABLE m_letters.ltr_assets
    ADD COLUMN IF NOT EXISTS storage_ref VARCHAR(120);
