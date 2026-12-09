-- Token workspace: lisensi Postren disimpan dulu (verifikasi menyusul), dan
-- token integrasi Yayasan diverifikasi online ke instance Yayasan pemiliknya.
ALTER TABLE core_foundations ADD COLUMN IF NOT EXISTS postren_license_token TEXT;
ALTER TABLE core_foundations ADD COLUMN IF NOT EXISTS integration_secret_hash TEXT;

CREATE INDEX IF NOT EXISTS idx_foundations_integration_secret
    ON core_foundations (integration_secret_hash)
    WHERE integration_secret_hash IS NOT NULL;

ALTER TABLE core_institutions ADD COLUMN IF NOT EXISTS postren_license_token TEXT;
ALTER TABLE core_institutions ADD COLUMN IF NOT EXISTS linked_foundation_code VARCHAR(32);
ALTER TABLE core_institutions ADD COLUMN IF NOT EXISTS linked_foundation_name VARCHAR(200);
ALTER TABLE core_institutions ADD COLUMN IF NOT EXISTS linked_foundation_url TEXT;
ALTER TABLE core_institutions ADD COLUMN IF NOT EXISTS linked_foundation_verified_at TIMESTAMPTZ;
