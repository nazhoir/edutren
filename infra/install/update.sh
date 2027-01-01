#!/usr/bin/env bash
# Updates an Edutren server that was installed with install.sh (systemd path).
#
#   sudo bash /opt/edutren/releases/<version>/update.sh [options]
#
# The button in Server > Versi & pembaruan runs this same script.
#
# Steps: check that the server is ready, back up the database and the web app, download
# the new release and verify its checksums, replace the web app, then run
# `edutren-server upgrade`, which swaps the binary, restarts the services, waits for the
# health check, and puts the previous binary back when the new one is not healthy. The
# previous web app is restored too in that case. Database migrations run when the new
# binary starts and are not reversed, which is why the backup is taken first.
#
# Options:
#   --version vX.Y.Z    release to update to (default: the latest release)
#   --package-dir DIR   use release files already in DIR instead of downloading them
#   --skip-backup       do not back up the database first (not recommended)
#   --check-only        only run the readiness checks and show the versions
#   --force             update even when the target version is already installed
#   -y, --yes           do not ask for confirmation
#
# Environment: EDUTREN_REPO (default nazhoir/edutren), EDUTREN_BACKUP_DIR
# (default /var/backups/edutren).
set -euo pipefail

REPO="${EDUTREN_REPO:-nazhoir/edutren}"
BACKUP_DIR="${EDUTREN_BACKUP_DIR:-/var/backups/edutren}"
ENV_FILE=/etc/edutren/edutren.env
BIN_PATH=/usr/local/bin/edutren-server
WEB_DIR=/opt/edutren/web
VERSION_FILE=/opt/edutren/VERSION
RELEASES_DIR=/opt/edutren/releases

version=""
package_dir=""
skip_backup=0
check_only=0
force=0
assume_yes=0

usage() {
    sed -n '2,24p' "$0" | sed 's/^# \{0,1\}//'
}

# Progress for the web page that started this update (edutren-server apply-update).
step() {
    [ -z "${EDUTREN_STEP_FILE:-}" ] || echo "$1" > "$EDUTREN_STEP_FILE"
}

die() {
    echo "GAGAL: $*" >&2
    exit 1
}

while [ $# -gt 0 ]; do
    case "$1" in
        --version) version="${2:?--version butuh nilai}"; shift 2 ;;
        --package-dir) package_dir="${2:?--package-dir butuh nilai}"; shift 2 ;;
        --skip-backup) skip_backup=1; shift ;;
        --check-only) check_only=1; shift ;;
        --force) force=1; shift ;;
        -y | --yes) assume_yes=1; shift ;;
        -h | --help) usage; exit 0 ;;
        *) die "opsi tidak dikenal: $1 (lihat --help)" ;;
    esac
done

failures=0
warnings=0
ok() { printf '  [ OK ]  %s\n' "$*"; }
warn() { printf '  [WARN]  %s\n' "$*"; warnings=$((warnings + 1)); }
fail() { printf '  [GAGAL] %s\n' "$*"; failures=$((failures + 1)); }
have() { command -v "$1" >/dev/null 2>&1; }

detect_arch() {
    case "$(uname -m)" in
        x86_64 | amd64) echo x86_64 ;;
        aarch64 | arm64) echo aarch64 ;;
        *) echo "" ;;
    esac
}

# Database name from DATABASE_URL in the env file (`.../<name>` without query).
database_name() {
    sed -n 's/^DATABASE_URL=.*\/\([^/?]*\).*$/\1/p' "$ENV_FILE" | head -n1
}

preflight() {
    echo "Memeriksa kesiapan server:"
    if [ "$(id -u)" -eq 0 ]; then ok "dijalankan sebagai root"; else fail "jalankan sebagai root (sudo bash update.sh)"; fi
    if [ -d /run/systemd/system ] && have systemctl; then ok "systemd aktif"; else fail "systemd tidak aktif"; fi

    if [ -f "$ENV_FILE" ] && [ -x "$BIN_PATH" ]; then ok "Edutren terpasang ($BIN_PATH)"
    else fail "Edutren belum terpasang dengan install.sh ($ENV_FILE atau $BIN_PATH tidak ada)"; fi

    arch="$(detect_arch)"
    if [ -n "$arch" ]; then ok "arsitektur $arch"; else fail "arsitektur $(uname -m) tidak didukung"; fi

    local missing=()
    for cmd in curl tar gzip sha256sum awk; do have "$cmd" || missing+=("$cmd"); done
    if [ ${#missing[@]} -eq 0 ]; then ok "perintah yang dibutuhkan tersedia"
    else fail "perintah belum ada: ${missing[*]}"; fi

    local free_kb
    free_kb="$(df -Pk / | awk 'NR==2 {print $4}')"
    if [ "${free_kb:-0}" -ge 3145728 ]; then ok "ruang disk kosong $((free_kb / 1048576)) GB"
    elif [ "${free_kb:-0}" -ge 1048576 ]; then warn "ruang disk kosong $((free_kb / 1048576)) GB; cadangan database butuh ruang"
    else fail "ruang disk kosong kurang dari 1 GB"; fi

    if have systemctl; then
        if systemctl is-active --quiet edutren; then ok "layanan edutren berjalan"
        else warn "layanan edutren tidak berjalan saat ini"; fi
    fi

    if [ "$skip_backup" -eq 0 ]; then
        if have pg_dump && have runuser; then ok "pg_dump tersedia untuk cadangan"
        else fail "pg_dump tidak ditemukan; pasang postgresql-client atau pakai --skip-backup"; fi
    else
        warn "cadangan database dilewati (--skip-backup)"
    fi

    if [ -z "$package_dir" ]; then
        if curl --proto '=https' --tlsv1.2 -fsS --max-time 10 -o /dev/null "https://api.github.com/repos/$REPO" 2>/dev/null; then ok "GitHub terjangkau"
        else fail "GitHub (api.github.com) tidak terjangkau; periksa koneksi atau pakai --package-dir"; fi
    fi

    echo
    if [ "$failures" -gt 0 ]; then
        echo "Server belum siap diperbarui: $failures pemeriksaan gagal, $warnings peringatan."
        return 1
    fi
    echo "Server siap diperbarui ($warnings peringatan)."
}

latest_version() {
    curl --proto '=https' --tlsv1.2 -fsS --max-time 20 "https://api.github.com/repos/$REPO/releases/latest" \
        | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -n1
}

fetch() {
    local name="$1"
    if [ -n "$package_dir" ]; then
        [ -f "$package_dir/$name" ] || die "$name tidak ada di $package_dir"
        cp "$package_dir/$name" "$work/$name"
    else
        curl --proto '=https' --tlsv1.2 -fSL --retry 3 --max-time 600 -o "$work/$name" \
            "https://github.com/$REPO/releases/download/$version/$name" \
            || die "gagal mengunduh $name dari rilis $version"
    fi
}

# Checksum lists. A GitHub release has one per architecture (`SHA256SUMS-<arch>`); the web
# package is the same for every architecture and is listed in the x86_64 one. A local
# package folder (tools/release/package-binaries.sh) has a single `SHA256SUMS`.
fetch_sums() {
    if [ -n "$package_dir" ]; then
        local found=0 sums
        for sums in "$package_dir"/SHA256SUMS*; do
            [ -f "$sums" ] || continue
            cp "$sums" "$work/"
            found=1
        done
        [ "$found" -eq 1 ] || die "SHA256SUMS tidak ada di $package_dir"
    else
        fetch "SHA256SUMS-$arch"
        [ "$arch" = x86_64 ] || fetch "SHA256SUMS-x86_64"
    fi
}

verify() {
    local name="$1" sums line
    for sums in "$work"/SHA256SUMS*; do
        [ -f "$sums" ] || continue
        line="$(awk -v f="$name" '{p=$2; sub(/^\*?\.?\/?/, "", p)} p == f {print $1; exit}' "$sums")"
        if [ -n "$line" ]; then
            echo "$line  $work/$name" | sha256sum -c --quiet - || die "checksum $name tidak cocok"
            return 0
        fi
    done
    die "checksum $name tidak ditemukan di SHA256SUMS"
}

step CHECK
arch="$(detect_arch)"
preflight || exit 1

current="$(cat "$VERSION_FILE" 2>/dev/null || echo "tidak diketahui")"
if [ -z "$version" ]; then
    if [ -n "$package_dir" ]; then
        version="$(find "$package_dir" -maxdepth 1 -name "edutren-web-*.tar.gz" -printf '%f\n' \
            | sed -E 's/^edutren-web-(.*)\.tar\.gz$/\1/' | head -n1)"
        [ -n "$version" ] || die "paket web tidak ditemukan di $package_dir"
    else
        version="$(latest_version)"
        [ -n "$version" ] || die "belum ada rilis Edutren di github.com/$REPO; sebut --version atau --package-dir"
    fi
fi
echo "Versi terpasang: $current"
# The version names a folder under the releases directory that is deleted and
# recreated, so it may not hold a path separator or start with a dot.
[[ "$version" =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ ]] || die "versi tidak sah: $version"
echo "Versi tujuan   : $version"
[ "$check_only" -eq 1 ] && exit 0

if [ "$current" = "$version" ] && [ "$force" -eq 0 ]; then
    echo "Edutren sudah versi $version; tidak ada yang diperbarui (pakai --force untuk memasang ulang versi ini)."
    exit 0
fi

if [ "$assume_yes" -eq 0 ] && [ -t 0 ]; then
    read -r -p "Perbarui Edutren dari $current ke $version? [y/N] " answer
    case "$answer" in y | Y | ya | Ya) ;; *) echo "Dibatalkan."; exit 1 ;; esac
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
core_pkg="edutren-$version-$arch-linux.tar.gz"
web_pkg="edutren-web-$version.tar.gz"
verify_sums_sig() {
    local sums="$1"
    [ -n "${EDUTREN_RELEASE_PUBKEY:-}" ] || return 0
    [ -f "$EDUTREN_RELEASE_PUBKEY" ] || die "EDUTREN_RELEASE_PUBKEY tidak ditemukan: $EDUTREN_RELEASE_PUBKEY"
    local sig="$sums.sig"
    if [ ! -f "$sig" ]; then
        local base
        base="$(basename "$sums")"
        if [ -n "$package_dir" ]; then
            [ -f "$package_dir/$base.sig" ] || die "tanda tangan $base.sig tidak ditemukan di $package_dir"
            cp "$package_dir/$base.sig" "$sig"
        else
            fetch "$base.sig"
        fi
    fi
    openssl pkeyutl -verify -pubin -inkey "$EDUTREN_RELEASE_PUBKEY" -rawin -in "$sums" -sigfile "$sig" >/dev/null 2>&1 \
        || die "tanda tangan Ed25519 untuk $(basename "$sums") tidak valid"
}

step DOWNLOAD
fetch_sums
for sums in "$work"/SHA256SUMS*; do
    [ -f "$sums" ] || continue
    verify_sums_sig "$sums"
done
fetch "$core_pkg"
fetch "$web_pkg"
verify "$core_pkg"
verify "$web_pkg"
echo "Paket $version terunduh dan checksum cocok."

step BACKUP
stamp="$(date +%Y%m%d-%H%M%S)"
install -d -m 700 "$BACKUP_DIR"
if [ "$skip_backup" -eq 0 ]; then
    db="$(database_name)"
    [ -n "$db" ] || die "nama database tidak terbaca dari DATABASE_URL di $ENV_FILE"
    [[ "$db" =~ ^[A-Za-z0-9_.-]+$ ]] || die "nama database tidak sah: $db"
    dump="$BACKUP_DIR/$db-$stamp-sebelum-$version.dump"
    echo "Mencadangkan database $db ke $dump ..."
    (umask 077 && runuser -u postgres -- pg_dump -Fc -d "$db" > "$dump.partial") || die "cadangan database gagal; pembaruan dibatalkan"
    mv "$dump.partial" "$dump"
    chmod 600 "$dump"
fi
if [ -d "$WEB_DIR" ]; then
    (umask 077 && tar -C "$(dirname "$WEB_DIR")" -czf "$BACKUP_DIR/web-$stamp.tar.gz" "$(basename "$WEB_DIR")")
    chmod 600 "$BACKUP_DIR/web-$stamp.tar.gz"
fi

step INSTALL
release_dir="$RELEASES_DIR/$version"
rm -rf "$release_dir"
mkdir -p "$release_dir"
tar --no-same-owner -xzf "$work/$core_pkg" -C "$release_dir" --strip-components=1
[ -x "$release_dir/edutren-server" ] || die "paket inti tidak memuat edutren-server"

rm -rf "$WEB_DIR.new"
mkdir -p "$WEB_DIR.new"
tar --no-same-owner -xzf "$work/$web_pkg" -C "$WEB_DIR.new" --strip-components=1
[ -e "$WEB_DIR.new/build/index.js" ] || die "paket web tidak memuat build/index.js"
rm -rf "$WEB_DIR.prev"
[ -d "$WEB_DIR" ] && mv "$WEB_DIR" "$WEB_DIR.prev"
mv "$WEB_DIR.new" "$WEB_DIR"

restore_web() {
    if [ -d "$WEB_DIR.prev" ]; then
        rm -rf "$WEB_DIR"
        mv "$WEB_DIR.prev" "$WEB_DIR"
        systemctl restart edutren-web 2>/dev/null || true
    fi
}

# `upgrade` replaces the binary, runs APP_MODE=migrate to sync core and module schemas
# before restarting, restarts the API and web service, and rolls back automatically on failure.
echo "Memasang biner baru dan menyinkronkan skema basis data..."
if ! "$release_dir/edutren-server" upgrade; then
    restore_web
    echo
    echo "Pembaruan ke $version gagal; versi $current dipulihkan."
    [ "$skip_backup" -eq 0 ] && echo "Cadangan database: $dump (pulihkan bila migrasi baru sudah berjalan)."
    exit 1
fi

echo "$version" > "$VERSION_FILE"
echo
echo "Edutren diperbarui dari $current ke $version."
[ "$skip_backup" -eq 0 ] && echo "- Cadangan database: $dump"
echo "- Cadangan web     : $BACKUP_DIR/web-$stamp.tar.gz"
echo "- Paket            : $release_dir"
