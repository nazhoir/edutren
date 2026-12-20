#!/usr/bin/env bash
# Siapkan basis data uji `edutren_test` di container PostgreSQL dev.
#
#   infra/dev-db-test.sh            # buat bila belum ada
#   infra/dev-db-test.sh --reset    # hapus lalu buat ulang (HANYA edutren_test)
#   infra/dev-db-test.sh --reset --prod-roles
#                                   # seperti produksi (bootstrap-linux.sh): pemilik
#                                   # edutren_migrator, sehingga uji dapat memakai
#                                   # EDUTREN_TEST_MIGRATE_URL=edutren_migrator dan
#                                   # DATABASE_URL=edutren_app (F1.04)
#
# Basis data dev pemilik (`edutren_dev`) tidak pernah disentuh di sini. Uji
# memakai `edutren_test` lewat infra/dev-test.sh, sehingga fixture tenant tidak
# lagi mengotori data dev (F0.11). Migrasi dijalankan oleh uji itu sendiri
# (`sqlx::migrate!`), jadi skrip ini hanya menyiapkan database kosong dan
# ekstensinya.
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
container="${EDUTREN_DB_CONTAINER:-edutren-db}"
envf="${EDUTREN_DB_ENV:-$HOME/.config/edutren/db.env}"
test_db="${EDUTREN_TEST_DB_NAME:-edutren_test}"

[ -f "$envf" ] || { echo "kredensial DB belum ada: $envf" >&2; exit 1; }
# Hanya nama basis data uji yang boleh di-DROP; tolak nama lain.
case "$test_db" in
    *test*) ;;
    *) echo "EDUTREN_TEST_DB_NAME harus mengandung 'test': $test_db" >&2; exit 1 ;;
esac
if [ "$test_db" = "edutren_dev" ]; then
    echo "menolak: $test_db adalah basis data dev pemilik" >&2
    exit 1
fi

set -a
# shellcheck disable=SC1090
. "$envf"
set +a

if ! podman container exists "$container"; then
    echo "container $container tidak ada; jalankan infra/dev-db-podman.sh" >&2
    exit 1
fi
if ! podman exec "$container" pg_isready -U "$POSTGRES_USER" -d "$POSTGRES_DB" >/dev/null 2>&1; then
    echo "PostgreSQL di $container belum siap; hidupkan dulu" >&2
    exit 1
fi

psql_admin() {
    podman exec -i "$container" psql -U "$POSTGRES_USER" -d "$POSTGRES_DB" \
        -v ON_ERROR_STOP=1 -q "$@"
}

reset=0
owner="$POSTGRES_USER"
for arg in "$@"; do
    case "$arg" in
        --reset) reset=1 ;;
        --prod-roles) owner="edutren_migrator" ;;
        *) echo "argumen tidak dikenal: $arg" >&2; exit 1 ;;
    esac
done
if [ "$owner" = "edutren_migrator" ] &&
    [ "$(psql_admin -tAc "SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator'")" != "1" ]; then
    echo "role edutren_migrator belum ada; jalankan infra/bootstrap-linux.sh" >&2
    exit 1
fi

if [ "$reset" = "1" ]; then
    psql_admin -c "DROP DATABASE IF EXISTS \"$test_db\" WITH (FORCE);"
    echo "basis data uji $test_db dihapus"
fi

exists=$(psql_admin -tAc "SELECT 1 FROM pg_database WHERE datname = '$test_db'")
if [ "$exists" != "1" ]; then
    psql_admin -c "CREATE DATABASE \"$test_db\" OWNER \"$owner\";"
    echo "basis data uji $test_db dibuat"
fi

podman exec -i "$container" psql -U "$POSTGRES_USER" -d "$test_db" \
    -v ON_ERROR_STOP=1 -q <<'EOSQL'
CREATE EXTENSION IF NOT EXISTS pgcrypto;
CREATE EXTENSION IF NOT EXISTS citext;
CREATE EXTENSION IF NOT EXISTS btree_gist;
EOSQL
echo "ekstensi uji siap di $test_db"
if [ "$owner" = "edutren_migrator" ]; then
    podman exec -i "$container" psql -U "$POSTGRES_USER" -d "$test_db" \
        -v ON_ERROR_STOP=1 -q -c "GRANT ALL ON SCHEMA public TO edutren_migrator;"
    echo "pemilik $test_db: edutren_migrator (mode --prod-roles)"
fi
