#!/usr/bin/env bash
# Menjalankan perkakas Rust proyek di container, tanpa memasang toolchain di host.
# Volume yang dipakai sama dengan build: `edutren_cargo` (registry) dan
# `edutren_target` (artefak), jadi build berikutnya tidak mengulang kompilasi.
#
#   infra/dev-rust.sh cargo build --workspace
#   infra/dev-rust.sh cargo test -p tenant --test cross_tenant -- --nocapture
#   infra/dev-rust.sh env APP_MODE=migrate cargo run --quiet --bin edutren-server
#
# --network=host diperlukan agar uji mencapai PostgreSQL di 127.0.0.1:5434
# (infra/dev-db-podman.sh). Perintah dijalankan sebagai root container yang
# dipetakan ke UID host lewat rootless Podman, jadi berkas hasil tetap milik Anda.
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
image="${EDUTREN_RUST_IMAGE:-localhost/edutren-rust:1.91}"
tty=()
[ -t 0 ] && tty=(-it)

# Kontrak lisensi console bersifat lintas repo: bila repo console tersedia
# sebagai direktori bersebelahan, dokumen OpenAPI-nya dipasang hanya-baca agar
# uji `tests/license-contract` bisa memeriksa spesifikasi yang sebenarnya.
console_docs="${EDUTREN_CONSOLE_DOCS:-$repo/../edutren-console/backend/docs}"
contract=()
if [ -d "$console_docs" ]; then
    contract=(
        -v "$console_docs:/console-docs:ro"
        -e EDUTREN_CONSOLE_OPENAPI=/console-docs/openapi.yaml
        -e EDUTREN_CONSOLE_OPENAPI_REQUIRED="${EDUTREN_CONSOLE_OPENAPI_REQUIRED:-0}"
    )
fi

exec podman run --rm "${tty[@]}" \
    --network=host \
    -v "$repo/backend:/src" \
    -v "$repo/docs:/docs:ro" \
    -v edutren_cargo:/usr/local/cargo \
    -v edutren_target:/src/target \
    -w /src \
    -e RUST_BACKTRACE="${RUST_BACKTRACE:-1}" \
    -e RUST_MIN_STACK="${RUST_MIN_STACK:-16777216}" \
    ${contract[@]+"${contract[@]}"} \
    "$image" "$@"
