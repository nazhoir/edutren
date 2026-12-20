-- Pemisahan modul E-Vote dari Kesiswaan (student_affairs).
--
-- Tabel E-Vote pindah ke skema `m_evote`; nama tabel dipertahankan agar data,
-- foreign key, indeks, trigger `person_id`, dan kebijakan RLS yang sudah ada
-- tetap berlaku. `ALTER TABLE ... SET SCHEMA` tidak melepas RLS/FORCE maupun
-- policy, jadi tidak ada perubahan kebijakan tenancy di sini.
--
-- Kueri aplikasi memakai nama skema eksplisit (`m_evote.<tabel>`), dan skema
-- ikut masuk `MODULE_SCHEMAS` (edutren-core/src/db.rs) supaya `search_path`
-- koneksi pool mencakupnya.

CREATE SCHEMA IF NOT EXISTS m_evote;

ALTER TABLE m_student_affairs.saf_evote_elections SET SCHEMA m_evote;
ALTER TABLE m_student_affairs.saf_evote_voter_roll SET SCHEMA m_evote;
ALTER TABLE m_student_affairs.saf_evote_ballots SET SCHEMA m_evote;

-- Hak pakai skema baru setara skema modul lain (migrasi 000080).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_evote TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_evote TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_evote TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_evote
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_evote
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_evote TO edutren_migrator;
    END IF;
END $$;
