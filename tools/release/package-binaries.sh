#!/usr/bin/env bash
# Builds the release packages for the binary (systemd) install path on Linux.
#
# Usage: tools/release/package-binaries.sh <version>
# Output in dist/release/<version>/:
#   edutren-<version>-<arch>-linux.tar.gz   core (sidecar mode), agent, license tool
#   edutren-web-<version>.tar.gz            SvelteKit web (adapter-node), contents of
#                                           /opt/edutren/web
#   modules/edutren-mod-*-<arch>-linux      module binaries + .sha256 (see
#                                           infra/scripts/build-module-artifacts.sh)
#   SHA256SUMS                              checksums of every file above
#
# The module index.json is not signed here: the publisher key stays offline
# (tools/release/sign_release.sh, docs/07-deployment/kunci-penandatanganan-offline.md).
set -euo pipefail

version="${1:?usage: package-binaries.sh <version>}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
out="$root/dist/release/$version"
mkdir -p "$out"

arch="$(uname -m)"
case "$arch" in
    x86_64 | amd64) arch="x86_64" ;;
    aarch64 | arm64) arch="aarch64" ;;
    *)
        echo "Unsupported architecture: $arch" >&2
        exit 1
        ;;
esac

# Core without module code (sidecar mode), the root agent, and the license tool.
cd "$root/backend"
cargo build --release -p edutren-server --no-default-features
cargo build --release -p edutren-agent -p edutren-license

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
core="$stage/edutren-$version"
mkdir -p "$core/systemd"
cp target/release/edutren-server target/release/edutren-agent target/release/edutren-license "$core/"
cp "$root"/infra/systemd/*.service "$root"/infra/systemd/install-systemd.sh "$core/systemd/"
cat > "$core/README.txt" <<TXT
Edutren $version ($arch, Linux)

Pasang di server (root):
  sudo ./edutren-server install
  sudo ./edutren-server install --domain https://erp.contoh.id

Panduan lengkap: docs/07-deployment/deployment-guide.md, bagian 1.2.
TXT
tar -C "$stage" -czf "$out/edutren-$version-$arch-linux.tar.gz" "edutren-$version"

# Sidecar module binaries.
"$root/infra/scripts/build-module-artifacts.sh" "$version"
rm -rf "$out/modules"
cp -r "$root/dist/modules/$version" "$out/modules"

# Web: production build plus runtime dependencies, as in infra/Dockerfile.web.
web_stage="$stage/web-src"
mkdir -p "$web_stage"
cp -r "$root/frontend/." "$web_stage/"
rm -rf "$web_stage/node_modules" "$web_stage"/apps/*/node_modules "$web_stage"/packages/*/node_modules
(
    cd "$web_stage"
    bun install --frozen-lockfile
    (cd apps/web && bun run build)
    rm -rf node_modules apps/*/node_modules packages/*/node_modules
    bun install --production --frozen-lockfile --ignore-scripts
)
# One folder to copy to /opt/edutren/web: the `edutren-web.service` unit written by
# `edutren-server install` runs `node build` there. Bun's node_modules layout
# (relative symlinks into node_modules/.bun) is kept as in infra/Dockerfile.web;
# `build` is a symlink to apps/web/build, and Node resolves dependencies from the
# file's real location.
web="$stage/edutren-web-$version"
mkdir -p "$web/apps/web"
cp -r "$web_stage/node_modules" "$web/node_modules"
cp "$web_stage/package.json" "$web/package.json"
if [ -d "$web_stage/apps/web/node_modules" ]; then
    cp -r "$web_stage/apps/web/node_modules" "$web/apps/web/node_modules"
fi
cp "$web_stage/apps/web/package.json" "$web/apps/web/package.json"
cp -r "$web_stage/apps/web/build" "$web/apps/web/build"
cp "$web_stage/apps/web/.env.schema" "$web/.env.schema"
ln -s apps/web/build "$web/build"
tar -C "$stage" -czf "$out/edutren-web-$version.tar.gz" "edutren-web-$version"

cd "$out"
find . -type f ! -name SHA256SUMS ! -name '*.sha256' -printf '%P\n' | sort | xargs sha256sum > SHA256SUMS
echo "release packages: $out"
