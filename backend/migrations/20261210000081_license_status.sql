-- T-309: status lisensi Edutren yang dipakai ruang kerja.
--
-- Token sendiri tidak disimpan di sini (hanya SHA-256), karena token mentah
-- sudah ada di `core_foundations.edutren_license_token` /
-- `core_institutions.edutren_license_token`.
--
-- Baris dibuat saat ruang kerja memakai token (status PENDING) lalu diperbarui
-- job `core.license_status` dari `EDUTREN_LICENSE_VERIFY_URL`.
-- Tabel ini lintas ruang kerja dan tidak memuat data tenant, jadi tidak ber-RLS
-- (sama seperti `core_audit_logs`).

CREATE TABLE core_license_status (
    id UUID PRIMARY KEY,
    token_hash TEXT NOT NULL UNIQUE,
    license_id TEXT,
    org_name TEXT,
    org_type TEXT,
    status TEXT NOT NULL DEFAULT 'PENDING'
        CHECK (status IN ('PENDING', 'VALID', 'EXPIRED', 'REVOKED', 'UNVERIFIED')),
    expires_at TIMESTAMPTZ,
    checked_at TIMESTAMPTZ,
    last_attempt_at TIMESTAMPTZ,
    last_error TEXT,
    revoked_reason TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX core_license_status_status_idx ON core_license_status (status);

COMMENT ON COLUMN core_license_status.checked_at IS
    'Cek daring sukses terakhir; dipakai menghitung masa tenggang UNVERIFIED.';
COMMENT ON COLUMN core_license_status.last_error IS
    'Galat cek terakhir (tanpa token), untuk diagnosis admin.';
