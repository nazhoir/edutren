#!/usr/bin/env bash
# Runs Rust tests against the `edutren_test` test database, not `edutren_dev`.
#
#   infra/dev/test.sh cargo test --workspace
#   infra/dev/test.sh cargo test -p edutren-tenant-tests --test scheduler
#
# How it works: DATABASE_URL is set to edutren_test in the command environment. Tests
# load backend/.env through dotenvy, and dotenvy does not overwrite variables that
# already exist, so backend/.env does not need to change. The password is read from the
# credentials file and never printed.
#
# Prerequisite: infra/dev/db-test.sh has been run once.
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
envf="${EDUTREN_DB_ENV:-$HOME/.config/edutren/db.env}"
test_db="${EDUTREN_TEST_DB_NAME:-edutren_test}"

[ "$#" -gt 0 ] || { echo "pemakaian: infra/dev/test.sh <perintah>" >&2; exit 2; }
[ -f "$envf" ] || { echo "kredensial DB belum ada: $envf" >&2; exit 1; }

set -a
# shellcheck disable=SC1090
. "$envf"
set +a

test_url="postgres://${POSTGRES_USER}:${POSTGRES_PASSWORD}@127.0.0.1:5434/${test_db}"

exec "$repo/infra/dev/rust.sh" env "DATABASE_URL=$test_url" "$@"
