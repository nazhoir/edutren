#!/bin/sh
# The application role (DML, subject to RLS) and the migration role (schema owner).
# Run automatically by the PostgreSQL image when the data volume is first created.
set -e

psql -v ON_ERROR_STOP=1 \
    -v app_pw="$EDUTREN_APP_PASSWORD" \
    -v mig_pw="$EDUTREN_MIGRATOR_PASSWORD" \
    -v target_db="$POSTGRES_DB" \
    --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" <<'EOSQL'
SELECT format('CREATE ROLE edutren_app LOGIN NOINHERIT NOBYPASSRLS PASSWORD %L', :'app_pw')
WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') \gexec

SELECT format('CREATE ROLE edutren_migrator LOGIN NOINHERIT PASSWORD %L', :'mig_pw')
WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') \gexec

SELECT format('ALTER DATABASE %I OWNER TO edutren_migrator', :'target_db') \gexec
ALTER SCHEMA public OWNER TO edutren_migrator;
GRANT ALL ON SCHEMA public TO edutren_migrator;

CREATE EXTENSION IF NOT EXISTS pgcrypto;
CREATE EXTENSION IF NOT EXISTS citext;
CREATE EXTENSION IF NOT EXISTS btree_gist;
EOSQL
