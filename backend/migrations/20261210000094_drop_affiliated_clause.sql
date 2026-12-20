-- K-67: lembaga tidak lagi memiliki mode AFFILIATED. Migrasi 20261210000093 telah
-- mengganti CHECK governance_mode, tetapi CHECK chk_standalone_no_foundation masih
-- menyebut 'AFFILIATED'. Migrasi ini menyelaraskannya: STANDALONE tanpa yayasan,
-- MANAGED wajib di bawah yayasan.
ALTER TABLE core_institutions DROP CONSTRAINT IF EXISTS chk_standalone_no_foundation;
ALTER TABLE core_institutions
    ADD CONSTRAINT chk_standalone_no_foundation
    CHECK (
        (governance_mode = 'STANDALONE' AND foundation_id IS NULL)
        OR (governance_mode = 'MANAGED' AND foundation_id IS NOT NULL)
    );
