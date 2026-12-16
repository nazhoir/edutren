#!/bin/sh
# T-020: role aplikasi (DML, tunduk RLS) dan role migrasi (pemilik skema).
# Dijalankan otomatis oleh image PostgreSQL saat volume data pertama kali dibuat.
set -e

psql -v ON_ERROR_STOP=1 --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" <<EOSQL
DO \$\$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        CREATE ROLE edutren_app LOGIN NOINHERIT NOBYPASSRLS PASSWORD '${EDUTREN_APP_PASSWORD}';
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        CREATE ROLE edutren_migrator LOGIN NOINHERIT PASSWORD '${EDUTREN_MIGRATOR_PASSWORD}';
    END IF;
END \$\$;

ALTER DATABASE ${POSTGRES_DB} OWNER TO edutren_migrator;
ALTER SCHEMA public OWNER TO edutren_migrator;
GRANT ALL ON SCHEMA public TO edutren_migrator;

CREATE EXTENSION IF NOT EXISTS pgcrypto;
CREATE EXTENSION IF NOT EXISTS citext;
CREATE EXTENSION IF NOT EXISTS btree_gist;
EOSQL
