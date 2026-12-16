#!/usr/bin/env bash
# Hasilkan artefak binary modul untuk server Linux.
# Pakai: infra/scripts/build-module-artifacts.sh [versi]
# Hasil: dist/modules/postren-mod-<layanan>-<arsitektur>-linux + .sha256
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

cargo build --release -p postren-module-host --bins

for bin in target/release/postren-mod-*; do
    name="$(basename "$bin")"
    artifact="$out/${name}-${arch}-linux"
    cp "$bin" "$artifact"
    chmod 755 "$artifact"
    (cd "$out" && sha256sum "$(basename "$artifact")" > "$(basename "$artifact").sha256")
done

# T-293: satu biner untuk unit runtime gabungan (beberapa layanan per proses).
if [ -x target/release/postren-module-unit ]; then
    artifact="$out/postren-module-unit-${arch}-linux"
    cp target/release/postren-module-unit "$artifact"
    chmod 755 "$artifact"
    (cd "$out" && sha256sum "$(basename "$artifact")" > "$(basename "$artifact").sha256")
fi

echo "Artefak modul siap di $out"
echo "Set POSTREN_MODULE_ARTIFACT_BASE=https://<host>/postren/$version lalu restart postren."
