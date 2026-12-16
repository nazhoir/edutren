-- T-227/T-290: role DB per modul untuk sidecar dengan hak terbatas.
-- Jalankan sebagai superuser setelah migrasi skema modul (000079+).
-- Idempoten: skema `m_<modul>` yang ada menjadi sumber daftar modul.
--
-- Role memakai LOGIN tanpa kata sandi; autentikasi di Linux lewat `peer`
-- (`pg_hba.conf` `local ... peer map=edutren_mod`, `pg_ident.conf` memetakan
-- pengguna OS modul ke `edutren_mod_<modul>`). Di dev (TCP) uji lewat
-- `SET ROLE edutren_mod_<modul>` dari koneksi superuser.
DO $$
DECLARE
    sch text;
    mod text;
    role_name text;
BEGIN
    FOR sch IN
        SELECT nspname FROM pg_namespace
         WHERE nspname LIKE 'm\_%' ORDER BY nspname
    LOOP
        mod := substr(sch, 3);
        role_name := 'edutren_mod_' || mod;
        IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = role_name) THEN
            EXECUTE format(
                'CREATE ROLE %I LOGIN NOINHERIT NOBYPASSRLS', role_name);
        END IF;
        EXECUTE format('GRANT USAGE ON SCHEMA %I TO %I', sch, role_name);
        EXECUTE format(
            'GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA %I TO %I',
            sch, role_name);
        EXECUTE format(
            'GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA %I TO %I',
            sch, role_name);
        EXECUTE format(
            'ALTER DEFAULT PRIVILEGES IN SCHEMA %I GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO %I',
            sch, role_name);
        EXECUTE format(
            'ALTER DEFAULT PRIVILEGES IN SCHEMA %I GRANT USAGE, SELECT ON SEQUENCES TO %I',
            sch, role_name);
    END LOOP;
END $$;
