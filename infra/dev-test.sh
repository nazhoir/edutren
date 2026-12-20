#!/usr/bin/env bash
# Menjalankan uji Rust terhadap basis data uji `edutren_test`, bukan `edutren_dev`.
#
#   infra/dev-test.sh cargo test --workspace
#   infra/dev-test.sh cargo test -p edutren-tenant-tests --test scheduler
#
# Cara kerja: DATABASE_URL di-set ke edutren_test di lingkungan perintah. Uji
# memuat backend/.env lewat dotenvy, dan dotenvy tidak menimpa variabel yang
# sudah ada, sehingga backend/.env tidak perlu diubah. Kata sandi dibaca dari
# berkas kredensial dan tidak pernah dicetak.
#
# Prasyarat: infra/dev-db-test.sh sudah dijalankan sekali.
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
envf="${EDUTREN_DB_ENV:-$HOME/.config/edutren/db.env}"
test_db="${EDUTREN_TEST_DB_NAME:-edutren_test}"

[ "$#" -gt 0 ] || { echo "pemakaian: infra/dev-test.sh <perintah>" >&2; exit 2; }
[ -f "$envf" ] || { echo "kredensial DB belum ada: $envf" >&2; exit 1; }

set -a
# shellcheck disable=SC1090
. "$envf"
set +a

test_url="postgres://${POSTGRES_USER}:${POSTGRES_PASSWORD}@127.0.0.1:5434/${test_db}"

exec "$repo/infra/dev-rust.sh" env "DATABASE_URL=$test_url" "$@"
