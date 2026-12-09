-- T-020/T-021: role aplikasi non-pemilik + FORCE ROW LEVEL SECURITY.
--
-- `postren_app` hanya boleh DML; RLS berlaku penuh (bukan pemilik tabel, bukan
-- superuser, tanpa BYPASSRLS). Konteks tenant diisi per koneksi oleh pool
-- (`create_pg_pool` -> `app.current_foundation_id`/`app.current_institution_id`).
-- `postren_migrator` adalah pemilik skema untuk menjalankan migrasi.

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'postren_app') THEN
        CREATE ROLE postren_app LOGIN NOINHERIT NOBYPASSRLS;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'postren_migrator') THEN
        CREATE ROLE postren_migrator LOGIN NOINHERIT NOBYPASSRLS;
    END IF;
END $$;

GRANT USAGE ON SCHEMA public TO postren_app;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO postren_app;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO postren_app;
GRANT EXECUTE ON ALL FUNCTIONS IN SCHEMA public TO postren_app;

ALTER DEFAULT PRIVILEGES IN SCHEMA public
    GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO postren_app;
ALTER DEFAULT PRIVILEGES IN SCHEMA public
    GRANT USAGE, SELECT ON SEQUENCES TO postren_app;
ALTER DEFAULT PRIVILEGES IN SCHEMA public
    GRANT EXECUTE ON FUNCTIONS TO postren_app;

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
