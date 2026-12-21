-- ID Cards: optional private file storage ref for uploaded assets (m_id_cards only).
-- Purely additive (expand-only) and backwards compatible with existing inline base64 rows.

ALTER TABLE m_id_cards.mod_id_card_assets
    ADD COLUMN IF NOT EXISTS storage_ref VARCHAR(120);
