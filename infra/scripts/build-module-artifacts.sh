#!/usr/bin/env bash
# Hasilkan artefak binary modul untuk server Linux.
# Pakai: infra/scripts/build-module-artifacts.sh [versi]
# Hasil: dist/modules/edutren-mod-<layanan>-<arsitektur>-linux + .sha256
set -euo pipefail

version="${1:-dev}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root/backend"

arch="$(uname -m)"
case "$arch" in
    x86_64 | amd64) arch="x86_64" ;;
    aarch64 | arm64) arch="aarch64" ;;
    *)
        echo "Arsitektur $arch belum didukung" >&2
        exit 1
        ;;
esac

out="$root/dist/modules/$version"
mkdir -p "$out"

cargo build --release -p edutren-module-host --bins

for bin in target/release/edutren-mod-*; do
    name="$(basename "$bin")"
    artifact="$out/${name}-${arch}-linux"
    cp "$bin" "$artifact"
    chmod 755 "$artifact"
    (cd "$out" && sha256sum "$(basename "$artifact")" > "$(basename "$artifact").sha256")
done

# T-293: satu biner untuk unit runtime gabungan (beberapa layanan per proses).
if [ -x target/release/edutren-module-unit ]; then
    artifact="$out/edutren-module-unit-${arch}-linux"
    cp target/release/edutren-module-unit "$artifact"
    chmod 755 "$artifact"
    (cd "$out" && sha256sum "$(basename "$artifact")" > "$(basename "$artifact").sha256")
fi

echo "Artefak modul siap di $out"
echo "Set EDUTREN_MODULE_ARTIFACT_BASE=https://<host>/edutren/$version lalu restart edutren."
