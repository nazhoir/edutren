#!/usr/bin/env bash
# Creates/updates per-module database roles (F3.05): `edutren_mod_<module>` for every `m_<module>` schema.
#
# Privileges per role:
#   - the `m_<module>` schema: DML on all tables and sequences (default privileges for the schema owner)
#   - the `public` schema: DML on core tables, EXCEPT credential/session tables (the DENY list below)
#   - no USAGE on other modules' schemas, so a module process cannot read other schemas
#
# The password is derived from EDUTREN_MODULE_DB_SECRET (the same as backend/crates/edutren-core/src/module_db.rs):
#   password = HMAC-SHA256(EDUTREN_MODULE_DB_SECRET, <module>) in hex.
# The secret and passwords are never printed and never put in process arguments (read from env / stdin).
#
# Usage (from the repo root):
#   EDUTREN_MODULE_DB_SECRET=...  infra/postgres/module-db-roles.sh [--container NAME] [--db NAME]
#
#   --container NAME  run psql inside a podman container (dev mode), e.g. edutren-db
#   --db NAME         the target database (required, e.g. edutren_dev or the production database)
#   without --container, the local psql is used with the PG* variables (PGHOST, PGPORT, PGUSER, PGPASSWORD).
#
# Idempotent: can be rerun after new migrations. New core tables not yet in DENY automatically
# get DML privileges; add them to DENY when they hold credentials.
set -euo pipefail

CONTAINER=""
DB=""
while [ $# -gt 0 ]; do
    case "$1" in
        --container) CONTAINER="${2:-}"; shift 2 ;;
        --db) DB="${2:-}"; shift 2 ;;
        *) echo "argumen tidak dikenal" >&2; exit 2 ;;
    esac
done

[ -n "$DB" ] || { echo "--db wajib diisi" >&2; exit 2; }
[[ "$DB" =~ ^[a-zA-Z0-9_]+$ ]] || { echo "nama basis data tidak valid" >&2; exit 2; }
SECRET="${EDUTREN_MODULE_DB_SECRET:-}"
[ "${#SECRET}" -ge 32 ] || { echo "EDUTREN_MODULE_DB_SECRET wajib diisi (minimal 32 karakter)" >&2; exit 2; }
command -v python3 >/dev/null || { echo "python3 diperlukan" >&2; exit 2; }

# Core tables that module roles must not be able to access.
DENY=(
    core_users core_refresh_tokens core_api_keys core_service_accounts core_user_mfa
    core_mfa_recovery_codes core_activation_tokens core_login_attempts core_push_tokens
    core_sso_clients core_sso_sessions core_sso_auth_codes core_sso_login_tickets
    core_sso_upstream_policies core_license_status core_security_settings
)
deny_list=""
for t in "${DENY[@]}"; do deny_list="${deny_list}'${t}',"; done
deny_list="${deny_list%,}"

psql_run() {
    if [ -n "$CONTAINER" ]; then
        podman exec -i "$CONTAINER" psql -X -q -v ON_ERROR_STOP=1 -U "${PGUSER:-edutren}" -d "$DB" "$@"
    else
        psql -X -q -v ON_ERROR_STOP=1 -d "$DB" "$@"
    fi
}

# Module schemas and their owners (the owner is used for default privileges).
schemas=$(psql_run -At -F '|' -c "SELECT n.nspname, pg_get_userbyid(n.nspowner)
    FROM pg_namespace n WHERE n.nspname ~ '^m_[a-z0-9_]+$' ORDER BY 1;")

if [ -z "$schemas" ]; then
    echo "tidak ada skema m_<modul> di $DB" >&2
    exit 1
fi

# Allowed core tables = all public tables except DENY and _sqlx_migrations.
core_tables=$(psql_run -At -c "SELECT tablename FROM pg_tables WHERE schemaname = 'public'
    AND tablename NOT IN ('_sqlx_migrations', ${deny_list}) ORDER BY 1;")

count=0
while IFS='|' read -r schema owner; do
    [ -n "$schema" ] || continue
    module="${schema#m_}"
    role="edutren_mod_${module}"
    password=$(EDUTREN_MODULE_DB_SECRET="$SECRET" python3 -c \
        'import hmac,hashlib,os,sys; print(hmac.new(os.environ["EDUTREN_MODULE_DB_SECRET"].encode(), sys.argv[1].encode(), hashlib.sha256).hexdigest())' \
        "$module")

    {
        echo "DO \$\$ BEGIN"
        echo "  IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = '${role}') THEN"
        echo "    CREATE ROLE ${role} LOGIN NOINHERIT NOBYPASSRLS NOSUPERUSER NOCREATEDB NOCREATEROLE PASSWORD '${password}';"
        echo "  ELSE"
        echo "    ALTER ROLE ${role} LOGIN NOINHERIT NOBYPASSRLS NOSUPERUSER NOCREATEDB NOCREATEROLE PASSWORD '${password}';"
        echo "  END IF;"
        echo "END \$\$;"
        echo "GRANT USAGE ON SCHEMA public, ${schema} TO ${role};"
        echo "GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA ${schema} TO ${role};"
        echo "GRANT USAGE, SELECT, UPDATE ON ALL SEQUENCES IN SCHEMA ${schema} TO ${role};"
        echo "ALTER DEFAULT PRIVILEGES FOR ROLE ${owner} IN SCHEMA ${schema} GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO ${role};"
        echo "ALTER DEFAULT PRIVILEGES FOR ROLE ${owner} IN SCHEMA ${schema} GRANT USAGE, SELECT, UPDATE ON SEQUENCES TO ${role};"
        while IFS= read -r t; do
            [ -n "$t" ] || continue
            echo "GRANT SELECT, INSERT, UPDATE, DELETE ON public.${t} TO ${role};"
        done <<< "$core_tables"
        echo "GRANT USAGE, SELECT, UPDATE ON ALL SEQUENCES IN SCHEMA public TO ${role};"
    } | psql_run
    count=$((count + 1))
    echo "peran ${role}: skema ${schema} diterapkan"
done <<< "$schemas"

echo "selesai: ${count} peran modul di ${DB} (daftar DENY: ${#DENY[@]} tabel)"
