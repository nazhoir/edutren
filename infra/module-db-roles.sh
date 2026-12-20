#!/usr/bin/env bash
# Membuat/memperbarui peran database per modul (F3.05): `edutren_mod_<modul>` untuk setiap skema `m_<modul>`.
#
# Hak per peran:
#   - skema `m_<modul>`: DML pada semua tabel dan sekuens (default privileges untuk pemilik skema)
#   - skema `public`: DML pada tabel inti, KECUALI tabel kredensial/sesi (daftar DENY di bawah)
#   - tidak ada USAGE pada skema modul lain, sehingga proses modul tidak bisa membaca skema lain
#
# Password diturunkan dari EDUTREN_MODULE_DB_SECRET (sama dengan backend/crates/edutren-core/src/module_db.rs):
#   password = HMAC-SHA256(EDUTREN_MODULE_DB_SECRET, <modul>) dalam hex.
# Rahasia dan password tidak pernah dicetak dan tidak masuk argumen proses (dibaca dari env / stdin).
#
# Pemakaian (dari akar repo):
#   EDUTREN_MODULE_DB_SECRET=...  infra/module-db-roles.sh [--container NAMA] [--db NAMA]
#
#   --container NAMA  jalankan psql di dalam container podman (mode dev), mis. edutren-db
#   --db NAMA         basis data target (wajib, mis. edutren_dev atau basis data produksi)
#   tanpa --container, psql lokal dipakai dengan variabel PG* (PGHOST, PGPORT, PGUSER, PGPASSWORD).
#
# Idempoten: dapat dijalankan ulang setelah migrasi baru. Tabel inti baru yang belum ada di DENY otomatis
# mendapat hak DML; tambahkan ke DENY bila berisi kredensial.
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

# Tabel inti yang tidak boleh dapat diakses peran modul.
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

# Skema modul dan pemilik masing-masing (pemilik dipakai untuk default privileges).
schemas=$(psql_run -At -F '|' -c "SELECT n.nspname, pg_get_userbyid(n.nspowner)
    FROM pg_namespace n WHERE n.nspname ~ '^m_[a-z0-9_]+$' ORDER BY 1;")

if [ -z "$schemas" ]; then
    echo "tidak ada skema m_<modul> di $DB" >&2
    exit 1
fi

# Tabel inti yang diizinkan = semua tabel public kecuali DENY dan _sqlx_migrations.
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
