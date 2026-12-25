#!/usr/bin/env bash
# Installs Edutren on an Ubuntu/Debian server from the release packages (systemd path).
#
#   curl -fsSL https://github.com/nazhoir/edutren/releases/latest/download/install.sh -o install.sh
#   sudo bash install.sh [options]
#
# When run interactively, asks for the installation mode (fresh / safe reinstall /
# full repair), Node.js setup, and public domain or IP automatically. Database
# credentials, secrets, and the Edutren license service URL are configured
# automatically — users only need to paste their license token at /setup.
#
# Options:
#   --version vX.Y.Z      release to install (default: the latest release)
#   --package-dir DIR     use release files already in DIR instead of downloading them
#                         (for example the artifacts of a CI run)
#   --domain URL          public address, e.g. https://erp.example.sch.id (default: public IP)
#   --license-public-key K  license public key (default: fetched automatically from Edutren)
#   --module-public-key K   module package publisher key (default: a new key pair is created)
#   --install-node        install Node.js when it is missing or too old: from the
#                         distribution when its version is new enough, otherwise from
#                         the NodeSource apt repository (Node.js 22)
#   --reinstall           safe reinstall on an existing server (keep credentials & DB,
#                         fill any missing env keys)
#   --repair, --fresh     repair/reinstall from scratch (overwrite env, config, keys,
#                         binaries, web app, and systemd units)
#   --reset-db            also drop and recreate PostgreSQL database 'edutren'
#                         (must be combined with --repair / --fresh)
#   --check-only          only run the readiness checks
#   --force               continue on an unsupported OS version
#   -y, --yes             do not ask interactive questions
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
MODULE_KEY_PEM=/etc/edutren/module-publisher.pem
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
repair=0
reset_db=0
assume_yes=0

usage() {
    sed -n '2,33p' "$0" | sed 's/^# \{0,1\}//'
}

die() {
    echo "GAGAL: $*" >&2
    exit 1
}

is_interactive() {
    [ "$assume_yes" -eq 0 ] && [ -t 0 ]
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
        --repair | --fresh) repair=1; shift ;;
        --reset-db) reset_db=1; shift ;;
        -y | --yes) assume_yes=1; shift ;;
        -h | --help) usage; exit 0 ;;
        *) die "opsi tidak dikenal: $1 (lihat --help)" ;;
    esac
done

if [ "$reset_db" -eq 1 ] && [ "$repair" -eq 0 ]; then
    die "--reset-db hanya boleh dipakai bersama --repair atau --fresh"
fi

# --------------------------------------------------------------------------- helpers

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

# True when $1 is a globally routable public IPv4 address.
is_public_ipv4() {
    local ip="$1" o1 o2 o3 o4
    [[ "$ip" =~ ^([0-9]{1,3})\.([0-9]{1,3})\.([0-9]{1,3})\.([0-9]{1,3})$ ]] || return 1
    o1="${BASH_REMATCH[1]}" o2="${BASH_REMATCH[2]}" o3="${BASH_REMATCH[3]}" o4="${BASH_REMATCH[4]}"
    [ "$o1" -le 255 ] && [ "$o2" -le 255 ] && [ "$o3" -le 255 ] && [ "$o4" -le 255 ] || return 1
    [ "$o1" -eq 0 ] || [ "$o1" -eq 10 ] || [ "$o1" -eq 127 ] && return 1
    [ "$o1" -eq 100 ] && [ "$o2" -ge 64 ] && [ "$o2" -le 127 ] && return 1
    [ "$o1" -eq 169 ] && [ "$o2" -eq 254 ] && return 1
    [ "$o1" -eq 172 ] && [ "$o2" -ge 16 ] && [ "$o2" -le 31 ] && return 1
    [ "$o1" -eq 192 ] && [ "$o2" -eq 168 ] && return 1
    [ "$o1" -eq 192 ] && [ "$o2" -eq 0 ] && [ "$o3" -eq 2 ] && return 1
    [ "$o1" -eq 198 ] && [ "$o2" -eq 51 ] && [ "$o3" -eq 100 ] && return 1
    [ "$o1" -eq 203 ] && [ "$o2" -eq 0 ] && [ "$o3" -eq 113 ] && return 1
    [ "$o1" -ge 224 ] && return 1
    return 0
}

# Detects the server's public IPv4 address (prefers public interface IP, then IP echo
# services for cloud VMs behind NAT such as AWS EC2, then local non-loopback IPv4).
detect_public_ip() {
    local ip url
    if have hostname; then
        for ip in $(hostname -I 2>/dev/null || true); do
            if is_public_ipv4 "$ip"; then
                echo "$ip"
                return 0
            fi
        done
    fi
    if have curl; then
        for url in https://api.ipify.org https://checkip.amazonaws.com https://ifconfig.me/ip; do
            ip="$(curl --proto '=https' --tlsv1.2 -4 -fsS --max-time 4 "$url" 2>/dev/null | tr -d '[:space:]' || true)"
            if is_public_ipv4 "$ip"; then
                echo "$ip"
                return 0
            fi
        done
    fi
    if have hostname; then
        for ip in $(hostname -I 2>/dev/null || true); do
            if [[ "$ip" =~ ^[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+$ ]] && [[ "$ip" != 127.* ]] && [[ "$ip" != 169.254.* ]]; then
                echo "$ip"
                return 0
            fi
        done
    fi
    echo "127.0.0.1"
}

existing_origin() {
    [ -f "$ENV_FILE" ] || return 0
    sed -n 's/^CORS_ALLOWED_ORIGINS=\([^,]*\).*$/\1/p' "$ENV_FILE" | head -n1 | tr -d '[:space:]'
}

normalize_domain_input() {
    local raw="${1// /}"
    raw="${raw%/}"
    [ -n "$raw" ] || return 1
    if [[ "$raw" == http://* || "$raw" == https://* ]]; then
        echo "$raw"
    elif [[ "$raw" =~ ^[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
        echo "http://$raw:3000"
    elif [[ "$raw" =~ ^[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+:[0-9]+$ ]]; then
        echo "http://$raw"
    else
        echo "https://$raw"
    fi
}

# --------------------------------------------------------------------------- checks

choose_existing_install_mode() {
    echo
    echo "Edutren sudah terpasang di server ini ($ENV_FILE)."
    echo "Pilih tindakan:"
    echo "  1) Repair / reinstall penuh (timpa env, konfigurasi, kunci, aplikasi, & reset database)"
    echo "  2) Repair konfigurasi & aplikasi (timpa env, konfigurasi, kunci, aplikasi; pertahankan database)"
    echo "  3) Pasang ulang aman (pertahankan kredensial & database, lengkapi env yang hilang)"
    echo "  4) Batal"
    local choice confirm
    while true; do
        read -r -p "Pilihan [1-4]: " choice
        case "$choice" in
            1)
                echo
                echo "PERINGATAN: Pilihan ini akan menghapus seluruh data di database PostgreSQL 'edutren'"
                echo "dan menimpa semua konfigurasi, kredensial, serta kunci yang ada."
                read -r -p "Ketik YA untuk melanjutkan reset penuh: " confirm
                if [ "$confirm" = "YA" ]; then
                    repair=1
                    reset_db=1
                    return 0
                fi
                echo "Reset penuh dibatalkan."
                return 1
                ;;
            2)
                repair=1
                return 0
                ;;
            3)
                reinstall=1
                return 0
                ;;
            4)
                echo "Dibatalkan."
                exit 0
                ;;
            *)
                echo "Masukkan angka 1, 2, 3, atau 4."
                ;;
        esac
    done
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
    if [ "$existing" -eq 1 ] && [ "$reinstall" -eq 0 ] && [ "$repair" -eq 0 ]; then
        if [ "$check_only" -eq 0 ] && is_interactive; then
            if ! choose_existing_install_mode; then
                exit 1
            fi
        else
            fail "Edutren sudah terpasang ($ENV_FILE); pakai update.sh untuk memperbarui, --reinstall (aman), atau --repair --reset-db (timpa semua)"
        fi
    fi

    if [ "$existing" -eq 1 ] && [ "$repair" -eq 1 ]; then
        if [ "$reset_db" -eq 1 ]; then
            warn "mode repair / reinstall penuh: semua konfigurasi, env, kunci, dan database akan ditimpa dari awal"
        else
            warn "mode repair: semua konfigurasi, env, kunci, dan aplikasi akan ditimpa dari awal (database dipertahankan)"
        fi
    elif [ "$existing" -eq 1 ] && [ "$reinstall" -eq 1 ]; then
        ok "pemasangan ulang aman di atas instalasi yang ada (kredensial dipertahankan, env hilang dilengkapi)"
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
    elif [ "$check_only" -eq 0 ] && is_interactive; then
        local answer
        read -r -p "  Node.js ${NODE_MIN}+ belum ada. Pasang Node.js 22 otomatis sekarang? [Y/n] " answer
        case "$answer" in
            n | N | t | T | tidak | Tidak)
                fail "butuh Node.js ${NODE_MIN}+ untuk aplikasi web (terpasang: $( [ "$major" -gt 0 ] && node -v || echo tidak ada ))" ;;
            *)
                install_node=1
                warn "Node.js ${NODE_MIN}+ akan dipasang otomatis" ;;
        esac
    else
        fail "butuh Node.js ${NODE_MIN}+ untuk aplikasi web (terpasang: $( [ "$major" -gt 0 ] && node -v || echo tidak ada )); tambahkan --install-node atau pasang Node.js ${NODE_MIN}+ dulu"
    fi

    if have psql; then ok "PostgreSQL sudah ada ($(psql --version | awk '{print $3}'))"
    else ok "PostgreSQL akan dipasang dari repositori distribusi"; fi

    if [ -z "$package_dir" ]; then
        if curl --proto '=https' --tlsv1.2 -fsS --max-time 10 -o /dev/null "https://api.github.com/repos/$REPO" 2>/dev/null; then ok "GitHub terjangkau"
        else fail "GitHub (api.github.com) tidak terjangkau; periksa koneksi atau pakai --package-dir"; fi
    fi
    if curl --proto '=https' --tlsv1.2 -fsS --max-time 10 -o /dev/null "$LICENSE_SERVICE/v1/licenses/public-key" 2>/dev/null; then
        ok "layanan lisensi Edutren terjangkau (otomatis, tanpa perlu isi URL)"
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
    curl --proto '=https' --tlsv1.2 -fsS --max-time 20 "https://api.github.com/repos/$REPO/releases/latest" \
        | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -n1
}

# Downloads (or copies from --package-dir) one release file into $work.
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

# Optionally verifies Ed25519 signature (<sums>.sig) when EDUTREN_RELEASE_PUBKEY is set
# (path to a PEM public key file). Fails closed if the env var is set and verification fails.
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

fetch_packages() {
    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    core_pkg="edutren-$version-$arch-linux.tar.gz"
    web_pkg="edutren-web-$version.tar.gz"
    fetch_sums
    local sums
    for sums in "$work"/SHA256SUMS*; do
        [ -f "$sums" ] || continue
        verify_sums_sig "$sums"
    done
    fetch "$core_pkg"
    fetch "$web_pkg"
    verify "$core_pkg"
    verify "$web_pkg"
    echo "Paket $version terunduh dan checksum cocok."
}

# ---------------------------------------------------------------------------- keys

# Parses GET /v1/licenses/public-key JSON, preferring the key with status "active".
fetch_license_key() {
    local body
    body="$(curl --proto '=https' --tlsv1.2 -fsS --max-time 20 "$LICENSE_SERVICE/v1/licenses/public-key" 2>/dev/null)" || return 1
    if have python3; then
        printf '%s' "$body" | python3 -c '
import json, sys
data = json.load(sys.stdin)
keys = data.get("keys") or []
active = next((k for k in keys if k.get("status") == "active"), keys[0] if keys else None)
if isinstance(active, dict):
    for f in ("paserk", "public_key", "key"):
        val = (active.get(f) or "").strip()
        if val:
            print(val)
            raise SystemExit(0)
for f in ("paserk", "public_key", "key"):
    val = (data.get(f) or "").strip()
    if val:
        print(val)
        raise SystemExit(0)
raise SystemExit(1)
' 2>/dev/null && return 0
    fi
    # Fallback without python3: prefer active entry, then first PASERK / public_key field.
    printf '%s' "$body" | grep -oE 'k4\.public\.[A-Za-z0-9_-]+' | head -n1 && return 0
    printf '%s' "$body" | sed -n 's/.*"\(public_key\|key\)" *: *"\([A-Za-z0-9_-]\{32,128\}\)".*/\2/p' | head -n1 | grep . && return 0
    return 1
}

create_module_key() {
    mkdir -p /etc/edutren
    if [ "$repair" -eq 1 ]; then
        rm -f "$MODULE_KEY_PEM"
    fi
    if [ ! -f "$MODULE_KEY_PEM" ]; then
        (umask 077 && openssl genpkey -algorithm ed25519 -out "$MODULE_KEY_PEM" 2>/dev/null) || return 1
    fi
    openssl pkey -in "$MODULE_KEY_PEM" -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n'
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
    curl --proto '=https' --tlsv1.2 -fsSL https://deb.nodesource.com/gpgkey/nodesource-repo.gpg.key \
        | gpg --dearmor --yes -o /etc/apt/keyrings/nodesource.gpg \
        || die "gagal mengunduh kunci repositori NodeSource"
    echo "deb [signed-by=/etc/apt/keyrings/nodesource.gpg] https://deb.nodesource.com/node_22.x nodistro main" \
        > /etc/apt/sources.list.d/nodesource.list
    apt-get update -qq
    apt-get install -y -qq nodejs >/dev/null
}

# -------------------------------------------------------------------- interactive

gather_configuration() {
    echo
    echo "Konfigurasi Edutren:"

    # Ask about database reset when --repair was passed interactively without --reset-db.
    if [ "$repair" -eq 1 ] && [ "$reset_db" -eq 0 ] && [ -f "$ENV_FILE" ] && is_interactive; then
        local db_ans
        read -r -p "Reset juga database PostgreSQL 'edutren' dari awal? (data lama akan hilang) [y/N] " db_ans
        case "$db_ans" in
            y | Y | ya | Ya) reset_db=1 ;;
            *) reset_db=0 ;;
        esac
    fi

    # Detect public IP once for default domain prompt.
    local detected_ip default_domain input_domain
    detected_ip="$(detect_public_ip)"
    if [ "$repair" -eq 0 ] && [ -f "$ENV_FILE" ]; then
        default_domain="$(existing_origin)"
    else
        default_domain=""
    fi
    [ -n "$default_domain" ] || default_domain="http://${detected_ip}:3000"

    if [ -z "$domain" ]; then
        if is_interactive; then
            echo "IP publik terdeteksi: $detected_ip"
            read -r -p "Alamat publik / domain Edutren [$default_domain]: " input_domain
            if [ -z "${input_domain// /}" ]; then
                domain="$default_domain"
            else
                domain="$(normalize_domain_input "$input_domain")" || die "alamat tidak valid: $input_domain"
            fi
        else
            domain="$default_domain"
        fi
    fi

    # License service URL is automatic (no user input needed). Fetch public key automatically
    # on fresh install, repair, or safe reinstall when the existing env file lacks it.
    local need_license_key=0
    if [ ! -f "$ENV_FILE" ] || [ "$repair" -eq 1 ]; then
        need_license_key=1
    elif ! grep -qE '^EDUTREN_LICENSE_PUBLIC_KEY=.+$' "$ENV_FILE" 2>/dev/null; then
        need_license_key=1
    fi
    if [ -z "$license_key" ] && [ "$need_license_key" -eq 1 ]; then
        if license_key="$(fetch_license_key)"; then
            echo "Kunci publik lisensi diambil otomatis dari layanan Edutren."
        elif is_interactive; then
            # APP_ENV=production refuses to start without this key, so it is required.
            echo "PERINGATAN: Kunci publik lisensi gagal diambil otomatis dari $LICENSE_SERVICE."
            echo "API Edutren tidak bisa berjalan tanpa kunci ini. Salin kunci publik (k4.public....)"
            echo "dari dashboard Edutren atau dari $LICENSE_SERVICE/v1/licenses/public-key."
            while :; do
                read -r -p "Kunci publik lisensi: " license_key \
                    || die "kunci publik lisensi belum diisi; pakai --license-public-key"
                license_key="${license_key// /}"
                if [[ "$license_key" =~ ^(k4\.public\.)?[A-Za-z0-9_-]{43}$ ]] || [[ "$license_key" =~ ^[0-9a-fA-F]{64}$ ]]; then
                    break
                fi
                echo "  Kunci harus berbentuk k4.public.… (atau base64url/hex 32 byte), tanpa spasi."
            done
        else
            die "kunci publik lisensi tidak bisa diambil dari $LICENSE_SERVICE; isi --license-public-key"
        fi
    fi

    local mode_label="Pemasangan baru"
    if [ "$repair" -eq 1 ] && [ "$reset_db" -eq 1 ]; then
        mode_label="Repair / reinstall penuh (timpa semua & reset database)"
    elif [ "$repair" -eq 1 ]; then
        mode_label="Repair (timpa env, konfigurasi, kunci, aplikasi; pertahankan database)"
    elif [ "$reinstall" -eq 1 ]; then
        mode_label="Pasang ulang aman (pertahankan kredensial & database)"
    fi

    echo
    echo "Ringkasan pemasangan:"
    echo "- Versi        : $version"
    echo "- Mode         : $mode_label"
    echo "- Alamat / URL : $domain"
    echo "- Database     : PostgreSQL lokal (env DATABASE_URL & kredensial diatur otomatis)"
    echo "- Lisensi      : Otomatis (URL layanan diset otomatis; cukup tempel token di /setup)"
    if [ -n "$license_key" ]; then
        echo "- Kunci lisensi: terisi"
    fi
    if [ "$install_node" -eq 1 ]; then
        echo "- Node.js      : akan dipasang otomatis"
    fi
    echo

    if is_interactive; then
        local answer
        read -r -p "Lanjutkan pemasangan Edutren $version? [Y/n] " answer
        case "$answer" in
            n | N | t | T | tidak | Tidak) echo "Dibatalkan."; exit 1 ;;
            *) ;;
        esac
    fi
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

gather_configuration

if [ "$(node_major)" -lt "$NODE_MIN" ] && [ "$install_node" -eq 1 ]; then
    install_nodejs
    [ "$(node_major)" -ge "$NODE_MIN" ] \
        || die "Node.js masih di bawah versi $NODE_MIN ($(node -v 2>/dev/null || echo tidak ada)); pasang Node.js ${NODE_MIN}+ secara manual lalu ulangi"
fi

if [ "$repair" -eq 1 ] && have systemctl; then
    systemctl stop edutren-web edutren 2>/dev/null || true
fi

fetch_packages

mkdir -p "$RELEASES_DIR"
release_dir="$RELEASES_DIR/$version"
rm -rf "$release_dir"
mkdir -p "$release_dir"
tar --no-same-owner -xzf "$work/$core_pkg" -C "$release_dir" --strip-components=1
[ -x "$release_dir/edutren-server" ] || die "paket inti tidak memuat edutren-server"

# The web app must be in place before `edutren-server install` so it creates the web unit.
mkdir -p "$(dirname "$WEB_DIR")"
rm -rf "$WEB_DIR.new"
mkdir -p "$WEB_DIR.new"
tar --no-same-owner -xzf "$work/$web_pkg" -C "$WEB_DIR.new" --strip-components=1
[ -e "$WEB_DIR.new/build/index.js" ] || die "paket web tidak memuat build/index.js"
if [ -d "$WEB_DIR" ]; then
    rm -rf "$WEB_DIR.prev"
    mv "$WEB_DIR" "$WEB_DIR.prev"
fi
mv "$WEB_DIR.new" "$WEB_DIR"
[ "$repair" -eq 1 ] && rm -rf "$WEB_DIR.prev"

install_args=(install)
[ "$repair" -eq 1 ] && install_args+=(--repair)
[ "$reset_db" -eq 1 ] && install_args+=(--reset-db)
[ -n "$domain" ] && install_args+=(--domain "$domain")
need_module_key=0
if [ ! -f "$ENV_FILE" ] || [ "$repair" -eq 1 ]; then
    need_module_key=1
elif ! grep -qE '^EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY=.+$' "$ENV_FILE" 2>/dev/null; then
    need_module_key=1
fi
if [ "$need_module_key" -eq 1 ] && [ -z "$module_key" ]; then
    module_key="$(create_module_key)" || die "gagal membuat kunci publisher modul"
    echo "Kunci publisher modul dibuat: $MODULE_KEY_PEM"
fi
[ -n "$license_key" ] && install_args+=(--license-public-key "$license_key")
[ -n "$module_key" ] && install_args+=(--module-public-key "$module_key")

"$release_dir/edutren-server" "${install_args[@]}"
echo "$version" > "$VERSION_FILE"

echo
echo "Edutren $version terpasang."
echo "- Versi    : $VERSION_FILE"
echo "- Config   : /etc/edutren/edutren.toml"
echo "- Env      : $ENV_FILE"
echo "- Paket    : $release_dir"
echo "- Setup    : ${domain}/setup (cukup tempel token lisensi, URL layanan sudah otomatis)"
echo "- Update   : sudo bash $release_dir/update.sh"
echo "- Repair   : sudo bash $release_dir/install.sh --repair --reset-db"
