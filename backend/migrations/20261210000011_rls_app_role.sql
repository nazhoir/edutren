-- T-020/T-021: role aplikasi non-pemilik + FORCE ROW LEVEL SECURITY.
--
-- `edutren_app` hanya boleh DML; RLS berlaku penuh (bukan pemilik tabel, bukan
-- superuser, tanpa BYPASSRLS). Konteks tenant diisi per koneksi oleh pool
-- (`create_pg_pool` -> `app.current_foundation_id`/`app.current_institution_id`).
-- `edutren_migrator` adalah pemilik skema untuk menjalankan migrasi.

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        CREATE ROLE edutren_app LOGIN NOINHERIT NOBYPASSRLS;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        CREATE ROLE edutren_migrator LOGIN NOINHERIT NOBYPASSRLS;
    END IF;
END $$;

GRANT USAGE ON SCHEMA public TO edutren_app;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO edutren_app;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO edutren_app;
GRANT EXECUTE ON ALL FUNCTIONS IN SCHEMA public TO edutren_app;

ALTER DEFAULT PRIVILEGES IN SCHEMA public
    GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
ALTER DEFAULT PRIVILEGES IN SCHEMA public
    GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
ALTER DEFAULT PRIVILEGES IN SCHEMA public
    GRANT EXECUTE ON FUNCTIONS TO edutren_app;

-- Pemilik tabel (role migrasi) juga tunduk pada RLS.
DO $$
DECLARE
    target record;
BEGIN
    FOR target IN
        SELECT c.relname
        FROM pg_class c
        JOIN pg_namespace n ON n.oid = c.relnamespace
        WHERE n.nspname = 'public'
          AND c.relkind = 'r'
          AND c.relrowsecurity
    LOOP
        EXECUTE format('ALTER TABLE public.%I FORCE ROW LEVEL SECURITY', target.relname);
    END LOOP;
END $$;
