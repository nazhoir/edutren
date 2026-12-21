#!/usr/bin/env bash
# CycloneDX SBOM (JSON, specification 1.5) for release artifacts (F1.09).
#
#   tools/release/sbom.sh                 # Rust binaries + frontend -> dist/sbom/
#   tools/release/sbom.sh IMAGE [IMAGE…]  # add Docker image SBOMs
#
# Binaries: cargo-cyclonedx (`--describe binaries`, all workspace binaries, Linux production target D-11, without
# build dependencies). Frontend and images: syft. On a host without a Rust toolchain,
# cargo is run through infra/dev-rust.sh; without syft on the host, the
# docker.io/anchore/syft image is used through podman/docker.
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
out="${EDUTREN_SBOM_DIR:-$repo/dist/sbom}"
target="${EDUTREN_SBOM_TARGET:-x86_64-unknown-linux-gnu}"
bins=(edutren-server edutren-agent)
mkdir -p "$out"

run_cargo() {
    if command -v cargo >/dev/null && cargo cyclonedx --version >/dev/null 2>&1; then
        (cd "$repo/backend" && cargo "$@")
    else
        "$repo/infra/dev-rust.sh" cargo "$@"
    fi
}

run_syft() {
    if command -v syft >/dev/null; then
        syft "$@"
        return
    fi
    local engine
    engine="$(command -v podman || command -v docker)" || {
        echo "syft, podman, atau docker diperlukan" >&2
        exit 1
    }
    "$engine" run --rm -v "$repo:$repo:ro" -v "$out:$out" \
        -e SYFT_CHECK_FOR_APP_UPDATE=false \
        "${SYFT_IMAGE:-docker.io/anchore/syft:v1.58.0}" "$@"
}

# cargo-cyclonedx writes one `<bin>_bin.cdx.json` per workspace binary (gateway,
# agent, license, and the module-host module node) next to its Cargo.toml; all of them are
# release artifacts, so they are collected into $out.
run_cargo cyclonedx --manifest-path Cargo.toml \
    --format json --spec-version 1.5 --describe binaries \
    --target "$target" --no-build-deps
while IFS= read -r -d '' file; do
    base="$(basename "$file" _bin.cdx.json)"
    mv "$file" "$out/$base.cdx.json"
done < <(find "$repo/backend" -path "$repo/backend/target" -prune -o -name '*_bin.cdx.json' -print0)
for bin in "${bins[@]}"; do
    [ -s "$out/$bin.cdx.json" ] || { echo "SBOM $bin tidak terbentuk" >&2; exit 1; }
done

run_syft "dir:$repo/frontend" --source-name edutren-web --exclude './**/node_modules/**' \
    -o "cyclonedx-json@1.5=$out/frontend.cdx.json"

for image in "$@"; do
    name="$(printf '%s' "$image" | tr '/:@' '___')"
    run_syft "$image" -o "cyclonedx-json@1.5=$out/image-$name.cdx.json"
done

for file in "$out"/*.cdx.json; do
    python3 - "$file" <<'PY'
import json, sys
path = sys.argv[1]
doc = json.load(open(path))
assert doc.get("bomFormat") == "CycloneDX", path
print(f"{path}: {len(doc.get('components', []))} komponen")
PY
done
