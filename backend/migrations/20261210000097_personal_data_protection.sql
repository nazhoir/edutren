-- F1.06: perlindungan data pribadi (UU PDP).
--
-- 1. Retensi: lama simpan log audit dan masa tunggu sebelum data orang yang dihapus
--    dianonimkan, diatur superadmin bersama setelan keamanan lain (migrasi 096).
-- 2. Log audit tetap append-only (NFR-INT-04). Satu-satunya pengecualian: job retensi
--    yang menyalakan `edutren.audit_purge` di transaksinya boleh menghapus baris yang
--    lebih tua dari batas bawah keras 365 hari. UPDATE tetap ditolak.
-- 3. Berkas privat (KTP, KK, ijazah, SK, nota, lampiran pelamar) disimpan di luar basis
--    data dan di luar aset publik; tabel ini hanya metadata. Unduhan lewat tautan
--    bertanda tangan berumur paling lama 10 menit (NFR-SEC-04).

ALTER TABLE core_security_settings
    ADD COLUMN IF NOT EXISTS audit_retention_days INTEGER NOT NULL DEFAULT 1825
        CHECK (audit_retention_days BETWEEN 365 AND 3650),
    ADD COLUMN IF NOT EXISTS deleted_person_retention_days INTEGER NOT NULL DEFAULT 30
        CHECK (deleted_person_retention_days BETWEEN 7 AND 3650);

CREATE OR REPLACE FUNCTION edutren_audit_append_only() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE'
       AND current_setting('edutren.audit_purge', true) = 'on'
       AND OLD.created_at < NOW() - INTERVAL '365 days' THEN
        RETURN OLD;
    END IF;
    RAISE EXCEPTION 'core_audit_logs bersifat append-only (NFR-INT-04)';
END $$;

CREATE TABLE IF NOT EXISTS core_private_files (
    id              UUID PRIMARY KEY,
    scope_type      VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id        UUID NOT NULL,
    purpose         VARCHAR(40) NOT NULL CHECK (purpose IN (
                        'PERSON_DOCUMENT', 'EMPLOYEE_DOCUMENT', 'EXPENSE_RECEIPT',
                        'APPLICANT_ATTACHMENT')),
    file_name       VARCHAR(255) NOT NULL,
    mime_type       VARCHAR(100) NOT NULL,
    size_bytes      BIGINT NOT NULL CHECK (size_bytes > 0),
    sha256          CHAR(64) NOT NULL,
    storage_key     TEXT NOT NULL UNIQUE,
    created_by      UUID REFERENCES core_users(id) ON DELETE SET NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_core_private_files_scope
    ON core_private_files (scope_type, scope_id, created_at DESC);

ALTER TABLE core_private_files ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_private_files FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_core_private_files ON core_private_files
    USING (edutren_scope_allowed(scope_type, scope_id));
