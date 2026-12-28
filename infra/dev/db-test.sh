#!/usr/bin/env bash
# Prepare the `edutren_test` test database in the dev PostgreSQL container.
#
#   infra/dev/db-test.sh            # create it when missing
#   infra/dev/db-test.sh --reset    # drop and recreate (ONLY edutren_test)
#   infra/dev/db-test.sh --reset --prod-roles
#                                   # like production (bootstrap-linux.sh): owner
#                                   # edutren_migrator, so tests can use
#                                   # EDUTREN_TEST_MIGRATE_URL=edutren_migrator and
#                                   # DATABASE_URL=edutren_app (F1.04)
#
# The owner's dev database (`edutren_dev`) is never touched here. Tests
# use `edutren_test` through infra/dev/test.sh, so tenant fixtures no longer
# pollute the dev data (F0.11). Migrations are run by the tests themselves
# (`sqlx::migrate!`), so this script only prepares an empty database and
# its extensions.
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
container="${EDUTREN_DB_CONTAINER:-edutren-db}"
envf="${EDUTREN_DB_ENV:-$HOME/.config/edutren/db.env}"
test_db="${EDUTREN_TEST_DB_NAME:-edutren_test}"

[ -f "$envf" ] || { echo "kredensial DB belum ada: $envf" >&2; exit 1; }
# Only the test database name may be DROPped; reject other names.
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
    echo "container $container tidak ada; jalankan infra/dev/db-podman.sh" >&2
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
    echo "role edutren_migrator belum ada; jalankan infra/dev/bootstrap-linux.sh" >&2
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
