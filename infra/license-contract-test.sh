#!/usr/bin/env bash
# Uji kontrak API lisensi dari sisi platform terhadap spesifikasi console.
#
#   ./infra/license-contract-test.sh
#
# Repo console dicari di ../edutren-console (atau EDUTREN_CONSOLE_DOCS), lalu
# `backend/docs/openapi.yaml` dipasang ke kontainer Rust sebagai /console-docs.
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
console_docs="${EDUTREN_CONSOLE_DOCS:-$repo/../edutren-console/backend/docs}"

if [ ! -f "$console_docs/openapi.yaml" ]; then
    echo "GAGAL: spesifikasi console tidak ditemukan di $console_docs/openapi.yaml" >&2
    echo "Setel EDUTREN_CONSOLE_DOCS ke direktori backend/docs repo edutren-console." >&2
    exit 1
fi

echo "kontrak console: $console_docs/openapi.yaml"
EDUTREN_CONSOLE_DOCS="$console_docs" EDUTREN_CONSOLE_OPENAPI_REQUIRED=1 \
    "$repo/infra/dev-rust.sh" cargo test -p edutren-license-contract-tests -- --nocapture
