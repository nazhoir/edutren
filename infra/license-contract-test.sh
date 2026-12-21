#!/usr/bin/env bash
# License API contract test from the platform side against the console specification.
#
#   ./infra/license-contract-test.sh
#
# The console repo is looked up at ../edutren-console (or EDUTREN_CONSOLE_DOCS), then
# `backend/docs/openapi.yaml` is mounted into the Rust container as /console-docs.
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
