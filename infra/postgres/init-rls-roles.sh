#!/bin/sh
# T-020: role aplikasi (DML, tunduk RLS) dan role migrasi (pemilik skema).
# Dijalankan otomatis oleh image PostgreSQL saat volume data pertama kali dibuat.
set -e

psql -v ON_ERROR_STOP=1 --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" <<EOSQL
DO \$\$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'postren_app') THEN
        CREATE ROLE postren_app LOGIN NOINHERIT NOBYPASSRLS PASSWORD '${POSTREN_APP_PASSWORD}';
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'postren_migrator') THEN
        CREATE ROLE postren_migrator LOGIN NOINHERIT PASSWORD '${POSTREN_MIGRATOR_PASSWORD}';
    END IF;
END \$\$;

ALTER DATABASE ${POSTGRES_DB} OWNER TO postren_migrator;
ALTER SCHEMA public OWNER TO postren_migrator;
GRANT ALL ON SCHEMA public TO postren_migrator;

CREATE EXTENSION IF NOT EXISTS pgcrypto;
CREATE EXTENSION IF NOT EXISTS citext;
CREATE EXTENSION IF NOT EXISTS btree_gist;
EOSQL
