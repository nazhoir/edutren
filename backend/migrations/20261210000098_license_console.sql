-- Lisensi dari console Edutren (api.edutren.com, token PASETO v4.public).
--
-- Kontrak: edutren-website/docs/LICENSE-API.md. Jawaban aktivasi dan heartbeat
-- membawa pemilik token (entity), hak paket (entitlements), kebijakan laporan
-- (license.*, lock_after), dan pemberitahuan pembaruan. Kolom baru menyimpan nilai
-- terakhir per token; status lama (VALID/EXPIRED/REVOKED/PENDING) tetap dipakai.

ALTER TABLE core_license_status
    ADD COLUMN environment TEXT,
    ADD COLUMN entity JSONB,
    ADD COLUMN entitlements JSONB,
    ADD COLUMN sso JSONB,
    ADD COLUMN update_info JSONB,
    ADD COLUMN warning JSONB,
    ADD COLUMN lock_after TIMESTAMPTZ,
    ADD COLUMN heartbeat_interval_seconds BIGINT,
    ADD COLUMN warn_after_hours BIGINT,
    ADD COLUMN lock_after_hours BIGINT;

COMMENT ON COLUMN core_license_status.environment IS
    'development untuk lisensi pengembangan; NULL untuk token produksi.';
COMMENT ON COLUMN core_license_status.lock_after IS
    'Batas dari console: tanpa laporan berhasil setelah waktu ini, instalasi dikunci.';

-- ID instalasi yang dikirim ke console (installation_id). Dibuat sekali bila
-- EDUTREN_INSTALLATION_ID kosong, lalu dipakai untuk setiap aktivasi dan heartbeat.
CREATE TABLE core_license_installation (
    singleton BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (singleton),
    installation_id TEXT NOT NULL CHECK (installation_id ~ '^[A-Za-z0-9._:-]{8,128}$'),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
