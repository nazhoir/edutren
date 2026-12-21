#!/usr/bin/env bash
# Build the `container` variant benchmark image from an existing release binary.
#
#   infra/loadtest/build-bench-image.sh [image-name]
#
# The build context only holds one binary (~105 MB) so it is fast; debug binaries are not
# sent.
set -euo pipefail

REPO=$(cd "$(dirname "$0")/../.." && pwd)
IMAGE=${1:-localhost/edutren-bench:latest}
BIN=${EDUTREN_BENCH_BIN:-$HOME/.local/share/edutren/bin}
CTX=$(mktemp -d)
trap 'rm -rf "$CTX"' EXIT

if [[ ! -x $BIN/edutren-server ]]; then
  echo "biner tidak ada: $BIN/edutren-server (jalankan cargo build --release dulu)" >&2
  exit 2
fi

cp "$BIN/edutren-server" "$CTX/edutren-server"
chmod 755 "$CTX/edutren-server"
podman build -t "$IMAGE" -f "$REPO/infra/loadtest/Containerfile.bench" "$CTX"
echo "image siap: $IMAGE"
