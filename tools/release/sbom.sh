#!/usr/bin/env bash
# SBOM CycloneDX (JSON, spesifikasi 1.5) untuk artefak rilis (F1.09).
#
#   tools/release/sbom.sh                 # biner Rust + frontend -> dist/sbom/
#   tools/release/sbom.sh IMAGE [IMAGE…]  # tambah SBOM image Docker
#
# Biner: cargo-cyclonedx (`--describe binaries`, semua biner workspace, target Linux produksi D-11, tanpa
# dependensi build). Frontend dan image: syft. Di host tanpa toolchain Rust,
# cargo dijalankan lewat infra/dev-rust.sh; tanpa syft di host, image
# docker.io/anchore/syft dipakai lewat podman/docker.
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

# cargo-cyclonedx menulis satu `<bin>_bin.cdx.json` per biner workspace (gateway,
# agen, lisensi, dan node modul module-host) di samping Cargo.toml-nya; semuanya
# artefak rilis, jadi dikumpulkan ke $out.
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
