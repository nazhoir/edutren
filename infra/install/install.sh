#!/usr/bin/env bash
# Installs Edutren on an Ubuntu/Debian server from the release packages (systemd path).
#
#   curl -fsSL https://github.com/nazhoir/edutren/releases/latest/download/install.sh -o install.sh
#   sudo bash install.sh [options]
#
# Steps: check that the server is ready, download the release packages and verify their
# checksums, unpack the web app to /opt/edutren/web, then run `edutren-server install`
# (PostgreSQL, system user, env file, /etc/edutren/edutren.toml, systemd units).
#
# Options:
#   --version vX.Y.Z      release to install (default: the latest release)
#   --package-dir DIR     use release files already in DIR instead of downloading them
#                         (for example the artifacts of a CI run)
#   --domain URL          public address, e.g. https://erp.example.sch.id (default: server IP)
#   --license-public-key K  license public key (default: read from the Edutren license service)
#   --module-public-key K   module package publisher key (default: a new key pair is created)
#   --install-node        install Node.js when it is missing or too old: from the
#                         distribution when its version is new enough, otherwise from
#                         the NodeSource apt repository (Node.js 22)
#   --check-only          only run the readiness checks
#   --force               continue on an unsupported OS version
#   --reinstall           run again on a server where Edutren is already installed
#   -y, --yes             do not ask for confirmation
#
# Environment: EDUTREN_REPO (default nazhoir/edutren), EDUTREN_LICENSE_SERVICE
# (default https://api.edutren.com).
set -euo pipefail

REPO="${EDUTREN_REPO:-nazhoir/edutren}"
LICENSE_SERVICE="${EDUTREN_LICENSE_SERVICE:-https://api.edutren.com}"
ENV_FILE=/etc/edutren/edutren.env
WEB_DIR=/opt/edutren/web
VERSION_FILE=/opt/edutren/VERSION
RELEASES_DIR=/opt/edutren/releases
NODE_MIN=20

version=""
package_dir=""
domain=""
license_key=""
module_key=""
install_node=0
check_only=0
force=0
reinstall=0
assume_yes=0

usage() {
    sed -n '2,27p' "$0" | sed 's/^# \{0,1\}//'
}

die() {
    echo "GAGAL: $*" >&2
    exit 1
}

while [ $# -gt 0 ]; do
    case "$1" in
        --version) version="${2:?--version butuh nilai}"; shift 2 ;;
        --package-dir) package_dir="${2:?--package-dir butuh nilai}"; shift 2 ;;
        --domain) domain="${2:?--domain butuh nilai}"; shift 2 ;;
        --license-public-key) license_key="${2:?--license-public-key butuh nilai}"; shift 2 ;;
        --module-public-key) module_key="${2:?--module-public-key butuh nilai}"; shift 2 ;;
        --install-node) install_node=1; shift ;;
        --check-only) check_only=1; shift ;;
        --force) force=1; shift ;;
        --reinstall) reinstall=1; shift ;;
        -y | --yes) assume_yes=1; shift ;;
        -h | --help) usage; exit 0 ;;
        *) die "opsi tidak dikenal: $1 (lihat --help)" ;;
    esac
done

# --------------------------------------------------------------------------- checks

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

node_major() {
    have node || { echo 0; return; }
    node -v 2>/dev/null | sed -E 's/^v([0-9]+).*/\1/' | grep -E '^[0-9]+$' || echo 0
}

port_busy() {
    ss -ltnH "sport = :$1" 2>/dev/null | grep -q .
}

preflight() {
    echo "Memeriksa kesiapan server:"

    if [ "$(id -u)" -eq 0 ]; then ok "dijalankan sebagai root"; else fail "jalankan sebagai root (sudo bash install.sh)"; fi

    if [ "$(uname -s)" = Linux ]; then ok "sistem operasi Linux"; else fail "hanya Linux yang didukung"; fi

    if [ -d /run/systemd/system ] && have systemctl; then
        ok "systemd aktif"
    else
        fail "systemd tidak aktif; pemasangan biner butuh systemd (pakai Docker Compose bila tidak ada)"
    fi

    local os_id="" os_ver="" os_name=""
    if [ -r /etc/os-release ]; then
        # shellcheck disable=SC1091
        os_id="$(. /etc/os-release && echo "${ID:-}")"
        os_ver="$(. /etc/os-release && echo "${VERSION_ID:-}")"
        os_name="$(. /etc/os-release && echo "${PRETTY_NAME:-$ID}")"
    fi
    case "$os_id:$os_ver" in
        ubuntu:24.04 | ubuntu:26.04 | debian:13) ok "$os_name didukung" ;;
        ubuntu:* | debian:*)
            if [ "$force" -eq 1 ]; then warn "$os_name belum diuji (dilanjutkan karena --force)"
            else fail "$os_name belum didukung; yang didukung: Ubuntu 24.04/26.04, Debian 13 (lewati dengan --force)"; fi ;;
        *) fail "distribusi ${os_name:-tidak dikenal} tidak didukung; butuh Ubuntu atau Debian (apt)" ;;
    esac

    arch="$(detect_arch)"
    if [ -n "$arch" ]; then ok "arsitektur $arch"; else fail "arsitektur $(uname -m) tidak didukung (butuh x86_64 atau aarch64)"; fi

    local mem_kb
    mem_kb="$(awk '/^MemTotal:/ {print $2}' /proc/meminfo 2>/dev/null || echo 0)"
    if [ "${mem_kb:-0}" -ge 1900000 ]; then ok "memori $((mem_kb / 1024)) MB"
    elif [ "${mem_kb:-0}" -ge 900000 ]; then warn "memori $((mem_kb / 1024)) MB; disarankan minimal 2 GB"
    else fail "memori $((mem_kb / 1024)) MB; butuh minimal 1 GB (disarankan 2 GB)"; fi

    local free_kb
    free_kb="$(df -Pk / | awk 'NR==2 {print $4}')"
    if [ "${free_kb:-0}" -ge 5242880 ]; then ok "ruang disk kosong $((free_kb / 1048576)) GB"
    elif [ "${free_kb:-0}" -ge 2097152 ]; then warn "ruang disk kosong $((free_kb / 1048576)) GB; disarankan minimal 5 GB"
    else fail "ruang disk kosong kurang dari 2 GB"; fi

    local missing=()
    for cmd in curl tar gzip sha256sum awk ss apt-get openssl; do
        have "$cmd" || missing+=("$cmd")
    done
    if [ ${#missing[@]} -eq 0 ]; then ok "perintah yang dibutuhkan tersedia"
    else fail "perintah belum ada: ${missing[*]} (pasang dulu, mis. apt-get install curl tar iproute2 openssl)"; fi

    local existing=0
    [ -f "$ENV_FILE" ] && existing=1
    if [ "$existing" -eq 1 ] && [ "$reinstall" -eq 0 ]; then
        fail "Edutren sudah terpasang ($ENV_FILE); pakai update.sh untuk memperbarui, atau --reinstall"
    elif [ "$existing" -eq 1 ]; then
        ok "pemasangan ulang di atas instalasi yang ada (kredensial dipertahankan)"
    fi

    if have ss; then
        for port in 8080 3000; do
            if port_busy "$port"; then
                if [ "$existing" -eq 1 ]; then ok "port $port dipakai layanan Edutren yang ada"
                else fail "port $port sudah dipakai program lain (Edutren memakai 8080 untuk API dan 3000 untuk web)"; fi
            else
                ok "port $port bebas"
            fi
        done
    fi

    local major
    major="$(node_major)"
    if [ "$major" -ge "$NODE_MIN" ]; then
        ok "Node.js $(node -v)"
    elif [ "$install_node" -eq 1 ]; then
        warn "Node.js ${NODE_MIN}+ belum ada; akan dipasang (--install-node)"
    else
        fail "butuh Node.js ${NODE_MIN}+ untuk aplikasi web (terpasang: $( [ "$major" -gt 0 ] && node -v || echo tidak ada )); tambahkan --install-node atau pasang Node.js ${NODE_MIN}+ dulu"
    fi

    if have psql; then ok "PostgreSQL sudah ada ($(psql --version | awk '{print $3}'))"
    else ok "PostgreSQL akan dipasang dari repositori distribusi"; fi

    if [ -z "$package_dir" ]; then
        if curl -fsS --max-time 10 -o /dev/null "https://api.github.com/repos/$REPO" 2>/dev/null; then ok "GitHub terjangkau"
        else fail "GitHub (api.github.com) tidak terjangkau; periksa koneksi atau pakai --package-dir"; fi
    fi
    if curl -fsS --max-time 10 -o /dev/null "$LICENSE_SERVICE/v1/licenses/public-key" 2>/dev/null; then
        ok "layanan lisensi Edutren terjangkau"
    else
        warn "layanan lisensi ($LICENSE_SERVICE) tidak terjangkau; aktivasi token butuh koneksi ke sana"
    fi

    echo
    if [ "$failures" -gt 0 ]; then
        echo "Server belum siap: $failures pemeriksaan gagal, $warnings peringatan."
        return 1
    fi
    echo "Server siap ($warnings peringatan)."
}

# ------------------------------------------------------------------------- packages

latest_version() {
    curl -fsS --max-time 20 "https://api.github.com/repos/$REPO/releases/latest" \
        | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -n1
}

# Downloads (or copies from --package-dir) one release file into $work.
fetch() {
    local name="$1"
    if [ -n "$package_dir" ]; then
        [ -f "$package_dir/$name" ] || die "$name tidak ada di $package_dir"
        cp "$package_dir/$name" "$work/$name"
    else
        curl -fSL --retry 3 --max-time 600 -o "$work/$name" \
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

# Verifies $work/$name against any SHA256SUMS* file in $work that lists it.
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

fetch_packages() {
    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    core_pkg="edutren-$version-$arch-linux.tar.gz"
    web_pkg="edutren-web-$version.tar.gz"
    fetch_sums
    fetch "$core_pkg"
    fetch "$web_pkg"
    verify "$core_pkg"
    verify "$web_pkg"
    echo "Paket $version terunduh dan checksum cocok."
}

# ---------------------------------------------------------------------------- keys

fetch_license_key() {
    local body
    body="$(curl -fsS --max-time 20 "$LICENSE_SERVICE/v1/licenses/public-key" 2>/dev/null)" || return 1
    # PASERK form first, then a "public_key"/"key" JSON field (base64url or hex).
    printf '%s' "$body" | grep -oE 'k4\.public\.[A-Za-z0-9_-]+' | head -n1 && return 0
    printf '%s' "$body" | sed -n 's/.*"\(public_key\|key\)" *: *"\([A-Za-z0-9_-]\{32,128\}\)".*/\2/p' | head -n1 | grep . && return 0
    return 1
}

create_module_key() {
    local pem=/etc/edutren/module-publisher.pem
    mkdir -p /etc/edutren
    if [ ! -f "$pem" ]; then
        (umask 077 && openssl genpkey -algorithm ed25519 -out "$pem" 2>/dev/null) || return 1
    fi
    openssl pkey -in "$pem" -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n'
}

# ---------------------------------------------------------------------------- node

# Major version apt would install for `nodejs`, 0 when the package is unknown.
distro_node_major() {
    apt-cache policy nodejs 2>/dev/null \
        | sed -n 's/^ *Candidate: *\([0-9]*:\)\{0,1\}\([0-9][0-9]*\)\..*/\2/p' | head -n1 | grep . || echo 0
}

# Ubuntu 24.04 ships Node.js 18, too old for the web app, so fall back to the NodeSource
# apt repository (signed; the key goes to its own keyring, not the global trust store).
install_nodejs() {
    apt-get update -qq
    if [ "$(distro_node_major)" -ge "$NODE_MIN" ]; then
        echo "Memasang Node.js dari repositori distribusi..."
        apt-get install -y -qq nodejs >/dev/null
        return
    fi
    echo "Node.js di repositori distribusi terlalu lama; memasang Node.js 22 dari repositori NodeSource..."
    apt-get install -y -qq ca-certificates curl gnupg >/dev/null
    mkdir -p /etc/apt/keyrings
    curl -fsSL https://deb.nodesource.com/gpgkey/nodesource-repo.gpg.key \
        | gpg --dearmor --yes -o /etc/apt/keyrings/nodesource.gpg \
        || die "gagal mengunduh kunci repositori NodeSource"
    echo "deb [signed-by=/etc/apt/keyrings/nodesource.gpg] https://deb.nodesource.com/node_22.x nodistro main" \
        > /etc/apt/sources.list.d/nodesource.list
    apt-get update -qq
    apt-get install -y -qq nodejs >/dev/null
}

# --------------------------------------------------------------------------- main

arch="$(detect_arch)"
preflight || exit 1
[ "$check_only" -eq 1 ] && exit 0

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

# The version names a folder under the releases directory that is deleted and
# recreated, so it may not hold a path separator or start with a dot.
[[ "$version" =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ ]] || die "versi tidak sah: $version"

if [ "$assume_yes" -eq 0 ] && [ -t 0 ]; then
    read -r -p "Pasang Edutren $version di server ini? [y/N] " answer
    case "$answer" in y | Y | ya | Ya) ;; *) echo "Dibatalkan."; exit 1 ;; esac
fi

if [ "$(node_major)" -lt "$NODE_MIN" ] && [ "$install_node" -eq 1 ]; then
    install_nodejs
    [ "$(node_major)" -ge "$NODE_MIN" ] \
        || die "Node.js masih di bawah versi $NODE_MIN ($(node -v 2>/dev/null || echo tidak ada)); pasang Node.js ${NODE_MIN}+ secara manual lalu ulangi"
fi

fetch_packages

mkdir -p "$RELEASES_DIR"
release_dir="$RELEASES_DIR/$version"
rm -rf "$release_dir"
mkdir -p "$release_dir"
tar -xzf "$work/$core_pkg" -C "$release_dir" --strip-components=1
[ -x "$release_dir/edutren-server" ] || die "paket inti tidak memuat edutren-server"

# The web app must be in place before `edutren-server install` so it creates the web unit.
mkdir -p "$(dirname "$WEB_DIR")"
rm -rf "$WEB_DIR.new"
mkdir -p "$WEB_DIR.new"
tar -xzf "$work/$web_pkg" -C "$WEB_DIR.new" --strip-components=1
[ -e "$WEB_DIR.new/build/index.js" ] || die "paket web tidak memuat build/index.js"
if [ -d "$WEB_DIR" ]; then
    rm -rf "$WEB_DIR.prev"
    mv "$WEB_DIR" "$WEB_DIR.prev"
fi
mv "$WEB_DIR.new" "$WEB_DIR"

install_args=(install)
[ -n "$domain" ] && install_args+=(--domain "$domain")
if [ ! -f "$ENV_FILE" ]; then
    if [ -z "$license_key" ]; then
        license_key="$(fetch_license_key)" \
            || die "kunci publik lisensi tidak bisa diambil dari $LICENSE_SERVICE; isi --license-public-key"
    fi
    if [ -z "$module_key" ]; then
        module_key="$(create_module_key)" || die "gagal membuat kunci publisher modul"
        echo "Kunci publisher modul dibuat: /etc/edutren/module-publisher.pem"
    fi
fi
[ -n "$license_key" ] && install_args+=(--license-public-key "$license_key")
[ -n "$module_key" ] && install_args+=(--module-public-key "$module_key")

"$release_dir/edutren-server" "${install_args[@]}"
echo "$version" > "$VERSION_FILE"

echo
echo "Edutren $version terpasang."
echo "- Versi    : $VERSION_FILE"
echo "- Config   : /etc/edutren/edutren.toml"
echo "- Paket    : $release_dir"
echo "- Update   : sudo bash $release_dir/update.sh"
