-- ACT-04: identitas lembaga (DINIYAH PDF/MDT/SPM, NSM/NSPP/NSMD, kalender Hijriah)
-- dan nomor induk yayasan (NIY) pada core_persons.

ALTER TABLE core_institutions
    DROP CONSTRAINT IF EXISTS core_institutions_category_check;

ALTER TABLE core_institutions
    ADD CONSTRAINT core_institutions_category_check
    CHECK (category IN ('FORMAL', 'PESANTREN', 'DINIYAH', 'NON_FORMAL', 'HIGHER_ED'));

ALTER TABLE core_institutions
    ADD COLUMN IF NOT EXISTS short_name VARCHAR(60),
    ADD COLUMN IF NOT EXISTS npsn VARCHAR(20),
    ADD COLUMN IF NOT EXISTS nsm VARCHAR(20),
    ADD COLUMN IF NOT EXISTS nspp VARCHAR(20),
    ADD COLUMN IF NOT EXISTS nsmd VARCHAR(20),
    ADD COLUMN IF NOT EXISTS diniyah_type VARCHAR(10)
        CHECK (diniyah_type IS NULL OR diniyah_type IN ('PDF', 'MDT', 'SPM')),
    ADD COLUMN IF NOT EXISTS parent_institution_id UUID REFERENCES core_institutions (id) ON DELETE RESTRICT,
    ADD COLUMN IF NOT EXISTS calendar VARCHAR(10) NOT NULL DEFAULT 'MASEHI'
        CHECK (calendar IN ('MASEHI', 'HIJRI'));

CREATE INDEX IF NOT EXISTS idx_institutions_parent
    ON core_institutions (parent_institution_id)
    WHERE parent_institution_id IS NOT NULL;

ALTER TABLE core_persons
    ADD COLUMN IF NOT EXISTS foundation_number VARCHAR(40);

CREATE UNIQUE INDEX IF NOT EXISTS uq_persons_foundation_number
    ON core_persons (owner_foundation_id, foundation_number)
    WHERE owner_foundation_id IS NOT NULL AND foundation_number IS NOT NULL AND deleted_at IS NULL;
