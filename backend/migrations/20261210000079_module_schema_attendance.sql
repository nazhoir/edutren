-- T-222(d): pemisahan skema per modul, inkremen pertama (attendance).
--
-- Tabel modul dipindah ke skema `m_<modul>`. Kueri aplikasi tetap ditulis tanpa
-- kualifikasi karena `search_path` setiap koneksi pool menyertakan skema ini
-- (`edutren-core/src/db.rs`, `MODULE_SCHEMAS`). Skema `public` tetap dipakai
-- tabel inti dan modul yang belum dipindah.
CREATE SCHEMA IF NOT EXISTS m_attendance;

ALTER TABLE public.mod_attendance SET SCHEMA m_attendance;

-- Role aplikasi non-pemilik butuh USAGE pada skema baru; hak DML tabel ikut
-- terbawa saat tabel berpindah skema.
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        EXECUTE 'GRANT USAGE ON SCHEMA m_attendance TO edutren_app';
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        EXECUTE 'GRANT USAGE ON SCHEMA m_attendance TO edutren_migrator';
    END IF;
END $$;
