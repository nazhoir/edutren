#!/usr/bin/env bash
# Builds the release packages for the binary (systemd) install path on Linux.
#
# Usage: tools/release/package-binaries.sh <version>
# Output in dist/release/<version>/:
#   edutren-<version>-<arch>-linux.tar.gz   core with every module built in (default),
#                                           core for sidecar mode (sidecar/), agent,
#                                           license tool, install.sh and update.sh
#   edutren-web-<version>.tar.gz            SvelteKit web (adapter-node), contents of
#                                           /opt/edutren/web
#   modules/edutren-mod-*-<arch>-linux      module binaries + .sha256 (see
#                                           infra/scripts/build-module-artifacts.sh)
#   install.sh, update.sh                   the server scripts, also as separate files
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

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
core="$stage/edutren-$version"
mkdir -p "$core/systemd" "$core/sidecar"

# The default core runs every module in its own process (embedded), like the API image,
# so install.sh gives a working server without separate module binaries. The sidecar
# build (no module code) stays available for running modules as separate processes.
cd "$root/backend"
cargo build --locked --release -p edutren-server
cp target/release/edutren-server "$core/edutren-server"
cargo build --locked --release -p edutren-server --no-default-features
cp target/release/edutren-server "$core/sidecar/edutren-server"
cargo build --locked --release -p edutren-agent -p edutren-license
cp target/release/edutren-agent target/release/edutren-license "$core/"
cp "$root"/infra/systemd/*.service "$root"/infra/systemd/install-systemd.sh "$core/systemd/"
cp "$root/infra/install/install.sh" "$root/infra/install/update.sh" "$core/"
chmod +x "$core/install.sh" "$core/update.sh"
echo "$version" > "$core/VERSION"
cat > "$core/README.txt" <<TXT
Edutren $version ($arch, Linux)

Pasang di server baru (root), dari folder ini atau dengan mengunduh install.sh dari rilis:
  sudo bash install.sh
  sudo bash install.sh --domain https://erp.contoh.id

Perbarui server yang sudah terpasang:
  sudo bash update.sh

Periksa kesiapan server saja:
  sudo bash install.sh --check-only

Panduan lengkap: docs/07-deployment/deployment-guide.md, bagian 1.2.
TXT
tar --owner=0 --group=0 --numeric-owner -C "$stage" -czf "$out/edutren-$version-$arch-linux.tar.gz" "edutren-$version"

# Sidecar module binaries.
bash "$root/infra/scripts/build-module-artifacts.sh" "$version"
rm -rf "$out/modules"
cp -r "$root/dist/modules/$version" "$out/modules"

# Web: production build plus runtime dependencies, as in infra/docker/Dockerfile.web.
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
# (relative symlinks into node_modules/.bun) is kept as in infra/docker/Dockerfile.web;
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
tar --owner=0 --group=0 --numeric-owner -C "$stage" -czf "$out/edutren-web-$version.tar.gz" "edutren-web-$version"

cp "$root/infra/install/install.sh" "$root/infra/install/update.sh" "$out/"

cd "$out"
find . -type f ! -name SHA256SUMS ! -name '*.sha256' -printf '%P\n' | sort | xargs sha256sum > SHA256SUMS
echo "release packages: $out"
