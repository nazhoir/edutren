#!/usr/bin/env bash
# Runs the project's Rust tools in a container, without installing a toolchain on the host.
# The volumes are the same as the build: `edutren_cargo` (registry) and
# `edutren_target` (artifacts), so the next build does not recompile everything.
#
#   infra/dev-rust.sh cargo build --workspace
#   infra/dev-rust.sh cargo test -p tenant --test cross_tenant -- --nocapture
#   infra/dev-rust.sh env APP_MODE=migrate cargo run --quiet --bin edutren-server
#
# --network=host is needed so tests reach PostgreSQL at 127.0.0.1:5434
# (infra/dev-db-podman.sh). Commands run as the container root, which is
# mapped to the host UID through rootless Podman, so the resulting files stay yours.
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
image="${EDUTREN_RUST_IMAGE:-localhost/edutren-rust:1.91}"
tty=()
[ -t 0 ] && tty=(-it)

# The console license contract spans repos: when the console repo is available
# as a sibling directory, its OpenAPI document is mounted read-only so the
# `tests/license-contract` test can check the real specification.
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
