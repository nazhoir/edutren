-- Poin Pelanggaran menjadi modul sendiri (`discipline`) untuk semua jenis lembaga,
-- terpisah dari BK dan dari Kesiswaan (keputusan pemilik 2026-12-21).
--
-- 1. Tabel poin dan surat peringatan pindah dari `m_student_affairs` ke
--    `m_discipline`. Nama tabel dipertahankan (seperti E-Vote di migrasi 000082),
--    jadi data, foreign key, indeks, trigger `person_id`, RLS, dan policy tetap.
-- 2. Poin mendapat kolom `sanction` dan `status` penanganan, yang sebelumnya hanya
--    ada di catatan pelanggaran pesantren.
-- 3. Catatan pelanggaran pesantren (`m_boarding.pst_violations`) disalin utuh ke
--    poin (id, lembaga, siswa, tanggal, kategori, uraian, sanksi, poin, status, dan
--    waktu dibuat tetap), lalu tabel lamanya dihapus supaya pelanggaran tidak lagi
--    tercatat di dua tempat. Penyalinan dan penghapusan ada dalam satu migrasi
--    (satu transaksi): bila satu baris gagal disalin, tidak ada yang dihapus.
-- 4. Ruang kerja yang memasang Kesiswaan atau Pesantren mendapat modul ini
--    (aktif bila modul asalnya aktif), supaya tidak ada yang kehilangan akses ke
--    catatannya.
-- 5. Kolom `referred_at` mencatat kapan poin dirujuk ke BK. BK menerima rujukan
--    lewat outbox, bukan lewat query lintas skema (lihat migrasi 000116).
--
-- Data tetap milik lembaga masing-masing (`scope_type`, `scope_id`); yayasan tetap
-- tidak membaca data lembaga.

SELECT set_config('app.bypass_rls', 'on', true);

CREATE SCHEMA IF NOT EXISTS m_discipline;

ALTER TABLE m_student_affairs.saf_discipline_points SET SCHEMA m_discipline;
ALTER TABLE m_student_affairs.saf_warning_letters SET SCHEMA m_discipline;

-- Poin pesantren bertipe INTEGER tanpa batas (0 untuk pelanggaran tanpa poin), jadi
-- kolom diperlebar dan batas 1-100 dilepas agar setiap catatan pesantren tersalin
-- dengan nilai aslinya. Batas catatan baru (0-100) dijaga handler modul.
ALTER TABLE m_discipline.saf_discipline_points
    DROP CONSTRAINT IF EXISTS saf_discipline_points_points_check;
ALTER TABLE m_discipline.saf_discipline_points ALTER COLUMN points TYPE INTEGER;

ALTER TABLE m_discipline.saf_discipline_points ADD COLUMN sanction TEXT;
ALTER TABLE m_discipline.saf_discipline_points
    ADD COLUMN status VARCHAR(16) NOT NULL DEFAULT 'OPEN'
        CHECK (status IN ('OPEN', 'PROCESSED', 'CLOSED'));
-- Catatan lama sekolah tidak punya alur penanganan: dianggap selesai.
UPDATE m_discipline.saf_discipline_points SET status = 'CLOSED';
-- Waktu catatan dirujuk ke BK (event `discipline.point.referred.v1`).
ALTER TABLE m_discipline.saf_discipline_points ADD COLUMN referred_at TIMESTAMPTZ;

CREATE INDEX IF NOT EXISTS idx_saf_points_status
    ON m_discipline.saf_discipline_points (scope_id, status);

-- Kategori pesantren paling panjang 40, uraian dipindah ke catatan (`note`).
INSERT INTO m_discipline.saf_discipline_points
    (id, scope_type, scope_id, student_id, person_id, points, category, note,
     recorded_on, sanction, status, created_at)
SELECT v.id, v.scope_type, v.scope_id, v.student_id, v.person_id, v.points,
       v.category, v.description, v.occurred_on, v.sanction, v.status, v.created_at
FROM m_boarding.pst_violations v;

-- Modul terpasang di setiap ruang kerja yang memasang Kesiswaan atau Pesantren,
-- termasuk yang sedang dinonaktifkan (datanya tetap ada, K-67): aktif bila salah
-- satu modul asal aktif, selain itu terpasang nonaktif agar admin cukup
-- mengaktifkannya. Ruang kerja yang modul asalnya sudah dibersihkan dilewati.
INSERT INTO core_workspace_modules
    (id, scope_type, scope_id, module_code, is_enabled,
     installed_by_user_id, installed_version, state)
SELECT DISTINCT ON (host.scope_type, host.scope_id)
       gen_random_uuid(), host.scope_type, host.scope_id, 'discipline', host.is_enabled,
       host.installed_by_user_id, host.installed_version,
       CASE WHEN host.is_enabled THEN 'ACTIVE' ELSE 'INACTIVE' END
FROM core_workspace_modules host
WHERE host.module_code IN ('student_affairs', 'boarding') AND host.state <> 'PURGED'
ORDER BY host.scope_type, host.scope_id, host.is_enabled DESC
ON CONFLICT (scope_type, scope_id, module_code)
DO UPDATE SET
    is_enabled = core_workspace_modules.is_enabled OR EXCLUDED.is_enabled,
    state = CASE
        WHEN core_workspace_modules.is_enabled OR EXCLUDED.is_enabled THEN 'ACTIVE'
        ELSE core_workspace_modules.state
    END,
    updated_at = NOW();

DROP TABLE m_boarding.pst_violations;

-- Hak pakai skema baru setara skema modul lain (migrasi 000080/000082).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_discipline TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_discipline TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_discipline TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_discipline
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_discipline
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_discipline TO edutren_migrator;
    END IF;
END $$;
