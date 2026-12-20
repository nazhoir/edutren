-- K-67: satu instalasi = satu ruang kerja, semua modul dan aplikasi mobile resmi gratis.
-- Migrasi ini mencabut struktur yang hanya dipakai model lama:
--   1. hak akses berbayar per ruang kerja (One-App-Free, langganan mobile);
--   2. modul federasi lintas instalasi (`m_federation`);
--   3. mode lembaga AFFILIATED serta undangan/tautan/token integrasi Yayasan antar-instalasi.
-- Kunci merek white-label tetap memakai `core_mobile_brand_configs`.

-- 1. Hak akses berbayar.
DROP TABLE IF EXISTS core_workspace_entitlements;
ALTER TABLE core_foundations DROP COLUMN IF EXISTS subscription_tier;

-- 2. Modul federasi.
DROP SCHEMA IF EXISTS m_federation CASCADE;
DELETE FROM core_workspace_modules WHERE module_code = 'federation';
DELETE FROM core_module_group_members WHERE module_id = 'federation';
DELETE FROM core_module_operations WHERE module_id = 'federation';
DELETE FROM core_module_migrations WHERE module_id = 'federation';
DELETE FROM core_module_catalog WHERE module_id = 'federation';
DELETE FROM core_module_ports WHERE service = 'mod-federation';
DELETE FROM core_module_placements WHERE service = 'mod-federation';

-- 3. Lembaga di instalasi Yayasan selalu MANAGED; lembaga keluar memakai ekspor arsip.
UPDATE core_institutions SET governance_mode = 'MANAGED', updated_at = NOW()
 WHERE governance_mode = 'AFFILIATED';
ALTER TABLE core_institutions DROP CONSTRAINT IF EXISTS core_institutions_governance_mode_check;
ALTER TABLE core_institutions
    ADD CONSTRAINT core_institutions_governance_mode_check
    CHECK (governance_mode IN ('STANDALONE', 'MANAGED'));

DROP TABLE IF EXISTS core_foundation_institution_links;
ALTER TABLE core_foundations DROP COLUMN IF EXISTS integration_secret_hash;
ALTER TABLE core_institutions
    DROP COLUMN IF EXISTS linked_foundation_code,
    DROP COLUMN IF EXISTS linked_foundation_name,
    DROP COLUMN IF EXISTS linked_foundation_url,
    DROP COLUMN IF EXISTS linked_foundation_verified_at;
