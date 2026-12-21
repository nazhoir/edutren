#!/usr/bin/env bash
# Installs Edutren on an Ubuntu/Debian server from the release packages (systemd path).
#
#   curl -fsSL https://github.com/nazhoir/edutren/releases/latest/download/install.sh -o install.sh
#   sudo bash install.sh [options]
#
# Steps: check that the server is ready, download the release packages and verify their
# checksums, unpack the web app to /opt/edutren/web, then run `edutren-server install`
# (PostgreSQL, system user, env file, /etc/edutren/edutren.toml, systemd units), and
# create the first admin account.
#
# Run from a terminal, the script asks for what it needs: whether to install Node.js, the
# public address, the license public key when it cannot be fetched, and the first admin
# account (the password is read without echo). The license token from the Edutren
# dashboard is entered in the web setup wizard after the first login. Without a terminal,
# or with -y / --non-interactive, nothing is asked and the options below are used.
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
#   --admin-name NAME     first admin's full name
#   --admin-email EMAIL   first admin's email (login)
#   --admin-nik NIK       first admin's 16-digit NIK
#                         The password is only read from EDUTREN_ADMIN_PASSWORD or the
#                         terminal, never from an option, so it stays out of the process
#                         list and shell history. Without all four the admin is created
#                         later at <domain>/setup in the browser.
#   --no-admin            do not create the first admin here (use <domain>/setup)
#   --check-only          only run the readiness checks
#   --force               continue on an unsupported OS version
#   --reinstall           run again on a server where Edutren is already installed
#   --non-interactive     ask nothing; use options and environment only
#   -y, --yes             same as --non-interactive (no confirmation either)
#
# Environment: EDUTREN_REPO (default nazhoir/edutren), EDUTREN_LICENSE_SERVICE
# (default https://api.edutren.com), EDUTREN_ADMIN_NAME, EDUTREN_ADMIN_EMAIL,
# EDUTREN_ADMIN_NIK, EDUTREN_ADMIN_PASSWORD (same as the --admin-* options).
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
non_interactive=0
no_admin=0
admin_name="${EDUTREN_ADMIN_NAME:-}"
admin_email="${EDUTREN_ADMIN_EMAIL:-}"
admin_nik="${EDUTREN_ADMIN_NIK:-}"
admin_password="${EDUTREN_ADMIN_PASSWORD:-}"
unset EDUTREN_ADMIN_PASSWORD

usage() {
    sed -n '2,/^set -euo pipefail$/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//'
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
        --admin-name) admin_name="${2:?--admin-name butuh nilai}"; shift 2 ;;
        --admin-email) admin_email="${2:?--admin-email butuh nilai}"; shift 2 ;;
        --admin-nik) admin_nik="${2:?--admin-nik butuh nilai}"; shift 2 ;;
        --no-admin) no_admin=1; shift ;;
        --reinstall) reinstall=1; shift ;;
        --non-interactive) non_interactive=1; shift ;;
        -y | --yes) assume_yes=1; non_interactive=1; shift ;;
        -h | --help) usage; exit 0 ;;
        *) die "opsi tidak dikenal: $1 (lihat --help)" ;;
    esac
done

# ---------------------------------------------------------------------- questions

# Questions are read from the terminal (/dev/tty), so they also work when the script
# itself comes from a pipe.
interactive=0
if [ "$non_interactive" -eq 0 ] && { : </dev/tty; } 2>/dev/null; then
    interactive=1
fi

# ask VAR "question" [default]: one line, the default when the answer is empty.
ask() {
    local __var="$1" __question="$2" __default="${3:-}" __answer=""
    if [ -n "$__default" ]; then
        read -r -p "$__question [$__default]: " __answer </dev/tty || true
    else
        read -r -p "$__question: " __answer </dev/tty || true
    fi
    __answer="${__answer#"${__answer%%[![:space:]]*}"}"
    __answer="${__answer%"${__answer##*[![:space:]]}"}"
    printf -v "$__var" '%s' "${__answer:-$__default}"
}

# ask_yes "question" Y|N: true for yes; the default decides on an empty answer.
ask_yes() {
    local answer="" hint="[y/N]"
    [ "${2:-N}" = Y ] && hint="[Y/n]"
    read -r -p "$1 $hint " answer </dev/tty || true
    case "${answer:-${2:-N}}" in y | Y | ya | Ya | YA | yes) return 0 ;; *) return 1 ;; esac
}

# ask_secret VAR "question": read without echo.
ask_secret() {
    local __var="$1" __answer=""
    read -r -s -p "$2: " __answer </dev/tty || true
    echo >/dev/tty
    printf -v "$__var" '%s' "$__answer"
}

valid_license_key() {
    [[ "$1" =~ ^(k4\.public\.)?[A-Za-z0-9_-]{43}$ ]] || [[ "$1" =~ ^[0-9a-fA-F]{64}$ ]]
}

valid_domain() {
    [[ "$1" =~ ^https?://[A-Za-z0-9.-]+(:[0-9]{1,5})?$ ]]
}

admin_name_problem() {
    [ "${#1}" -ge 2 ] || { echo "nama lengkap minimal 2 karakter"; return; }
    [[ "$1" != *[[:cntrl:]]* ]] || echo "nama memuat karakter yang tidak sah"
}

admin_email_problem() {
    [[ "$1" =~ ^[^[:space:][:cntrl:]@\"\\]+@[^[:space:][:cntrl:]@\"\\]+\.[^[:space:][:cntrl:]@\"\\]+$ ]] || echo "email tidak sah"
}

admin_nik_problem() {
    [[ "$1" =~ ^[0-9]{16}$ ]] || echo "NIK harus 16 digit angka"
}

admin_password_problem() {
    local lowered
    [ "${#1}" -ge 8 ] || { echo "kata sandi minimal 8 karakter"; return; }
    [ "${#1}" -le 128 ] || { echo "kata sandi maksimal 128 karakter"; return; }
    [[ "$1" != *[[:cntrl:]]* ]] || { echo "kata sandi memuat karakter yang tidak sah"; return; }
    lowered="${1,,}"
    if [ "$lowered" = "${admin_email,,}" ] || [ "$lowered" = "$admin_nik" ]; then
        echo "kata sandi tidak boleh sama dengan email atau NIK"
    fi
}

ask_admin_password() {
    local first second problem
    while :; do
        ask_secret first "  Kata sandi (tidak tampil di layar)"
        problem="$(admin_password_problem "$first")"
        if [ -n "$problem" ]; then echo "  ${problem^}."; continue; fi
        ask_secret second "  Ulangi kata sandi"
        if [ "$first" != "$second" ]; then echo "  Kata sandi tidak sama."; continue; fi
        admin_password="$first"
        return
    done
}

ask_admin() {
    local problem
    echo
    echo "Akun admin pertama (untuk masuk ke Edutren setelah terpasang):"
    while :; do
        ask admin_name "  Nama lengkap" "$admin_name"
        problem="$(admin_name_problem "$admin_name")"
        [ -z "$problem" ] && break
        echo "  ${problem^}."; admin_name=""
    done
    while :; do
        ask admin_email "  Email" "$admin_email"
        problem="$(admin_email_problem "$admin_email")"
        [ -z "$problem" ] && break
        echo "  ${problem^}."; admin_email=""
    done
    while :; do
        ask admin_nik "  NIK (16 digit)" "$admin_nik"
        problem="$(admin_nik_problem "$admin_nik")"
        [ -z "$problem" ] && break
        echo "  ${problem^}."; admin_nik=""
    done
    ask_admin_password
}

# ----------------------------------------------------------------------- address

# Private, shared (CGNAT), link-local, and documentation/benchmark ranges: none of them
# is reachable from the internet.
private_ipv4() {
    [[ "$1" =~ ^(10\.|127\.|169\.254\.|192\.168\.|172\.(1[6-9]|2[0-9]|3[01])\.|100\.(6[4-9]|[7-9][0-9]|1[01][0-9]|12[0-7])\.|192\.0\.2\.|198\.51\.100\.|203\.0\.113\.|198\.1[89]\.) ]]
}

valid_ipv4() {
    [[ "$1" =~ ^([0-9]{1,3}\.){3}[0-9]{1,3}$ ]] || return 1
    local part
    IFS=. read -r -a parts <<<"$1"
    for part in "${parts[@]}"; do [ "$part" -le 255 ] || return 1; done
}

# Public IPv4 address of this server, empty when unknown. Cloud servers (AWS, Google
# Cloud, Azure, DigitalOcean, Alibaba) only see their private address on the network
# card, so ask the provider's metadata service first, then a plain "what is my IP"
# service. Only the address is read; nothing about the server is sent.
public_ipv4() {
    local ip="" token
    for candidate in $(hostname -I 2>/dev/null); do
        if valid_ipv4 "$candidate" && ! private_ipv4 "$candidate"; then echo "$candidate"; return; fi
    done
    token="$(curl -fsS --max-time 2 -X PUT -H 'X-aws-ec2-metadata-token-ttl-seconds: 60' \
        http://169.254.169.254/latest/api/token 2>/dev/null || true)"
    if [ -n "$token" ]; then
        ip="$(curl -fsS --max-time 2 -H "X-aws-ec2-metadata-token: $token" \
            http://169.254.169.254/latest/meta-data/public-ipv4 2>/dev/null || true)"
    fi
    [ -n "$ip" ] || ip="$(curl -fsS --max-time 2 -H 'Metadata-Flavor: Google' \
        http://169.254.169.254/computeMetadata/v1/instance/network-interfaces/0/access-configs/0/external-ip 2>/dev/null || true)"
    [ -n "$ip" ] || ip="$(curl -fsS --max-time 2 -H 'Metadata: true' \
        'http://169.254.169.254/metadata/instance/network/interface/0/ipv4/ipAddress/0/publicIpAddress?api-version=2021-02-01&format=text' 2>/dev/null || true)"
    [ -n "$ip" ] || ip="$(curl -fsS --max-time 2 http://169.254.169.254/metadata/v1/interfaces/public/0/ipv4/address 2>/dev/null || true)"
    [ -n "$ip" ] || ip="$(curl -fsS --max-time 2 http://100.100.100.200/latest/meta-data/eipv4 2>/dev/null || true)"
    for service in https://checkip.amazonaws.com https://api.ipify.org; do
        { [ -n "$ip" ] && valid_ipv4 "$ip"; } && break
        ip="$(curl -fsS --max-time 5 "$service" 2>/dev/null | tr -d '[:space:]' || true)"
    done
    if valid_ipv4 "$ip" && ! private_ipv4 "$ip"; then echo "$ip"; fi
}

existing_origin() {
    [ -f "$ENV_FILE" ] || return 0
    sed -n 's/^CORS_ALLOWED_ORIGINS=\([^,]*\).*/\1/p' "$ENV_FILE" | head -n1
}

# ------------------------------------------------------------------- first admin

API_URL=http://127.0.0.1:8080

json_string() {
    local s="$1"
    s="${s//\\/\\\\}"
    s="${s//\"/\\\"}"
    printf '"%s"' "$s"
}

# True while the installation has no admin yet; waits up to 2 minutes for the API.
needs_setup() {
    local body="" i
    for i in $(seq 1 60); do
        body="$(curl -fsS --max-time 5 "$API_URL/api/v1/setup" 2>/dev/null)" && break
        body=""
        sleep 2
    done
    [ -n "$body" ] || return 2
    [[ "$body" == *'"needs_setup":true'* ]]
}

# Creates the first admin through the API. Prints the API's message on failure; the
# answer (which holds login tokens) never reaches the screen or a file outside $work.
# Returns 0 on success, 3 when the password was rejected, 1 otherwise.
create_admin() {
    local resp code status payload
    resp="$(mktemp)"
    chmod 600 "$resp"
    payload="{\"full_name\":$(json_string "$admin_name"),\"nik\":$(json_string "$admin_nik"),\"email\":$(json_string "$admin_email"),\"password\":$(json_string "$admin_password")}"
    status="$(curl -sS --max-time 30 -o "$resp" -w '%{http_code}' -H 'Content-Type: application/json' \
        --data-binary @- "$API_URL/api/v1/setup" <<<"$payload" 2>/dev/null || echo 000)"
    payload=""
    if [ "$status" = 201 ] || [ "$status" = 200 ]; then rm -f "$resp"; return 0; fi
    code="$(sed -n 's/.*"code" *: *"\([A-Z_]*\)".*/\1/p' "$resp" | head -n1)"
    echo "  Akun admin belum dibuat: $(sed -n 's/.*"message" *: *"\([^"]*\)".*/\1/p' "$resp" | head -n1)"
    rm -f "$resp"
    case "$code" in PASSWORD_*) return 3 ;; *) return 1 ;; esac
}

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

if [ "$interactive" -eq 1 ] && [ "$check_only" -eq 0 ]; then
    echo "Pemasang Edutren. Tekan Enter untuk memakai nilai di dalam [kurung]."
    echo
    if [ -f "$ENV_FILE" ] && [ "$reinstall" -eq 0 ]; then
        if ask_yes "Edutren sudah terpasang di server ini. Pasang ulang? Kredensial dan data dipertahankan." N; then
            reinstall=1
        else
            echo "Dibatalkan. Untuk memperbarui versi, jalankan update.sh."; exit 1
        fi
    fi
    if [ "$(node_major)" -lt "$NODE_MIN" ] && [ "$install_node" -eq 0 ]; then
        if ask_yes "Node.js ${NODE_MIN}+ untuk aplikasi web belum ada. Pasang otomatis?" Y; then install_node=1; fi
    fi
    echo
fi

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

fresh=1
[ -f "$ENV_FILE" ] && fresh=0

# Public address. A reinstall keeps the address in the env file unless another one is
# given; a fresh install suggests the public IP (cloud servers only see a private one).
if [ -n "$domain" ]; then
    valid_domain "${domain%/}" || die "--domain harus berbentuk http(s)://nama-atau-ip[:port], diterima: $domain"
else
    suggested="$(existing_origin)"
    if [ -z "$suggested" ]; then
        public_ip="$(public_ipv4)"
        [ -n "$public_ip" ] && suggested="http://$public_ip:3000"
    fi
    if [ "$interactive" -eq 1 ]; then
        echo "Alamat publik untuk membuka Edutren dari peramban, mis. https://erp.sekolah.sch.id"
        echo "atau http://IP-PUBLIK:3000. Domain bisa diganti nanti dengan menjalankan ulang pemasang."
        while :; do
            ask domain "Alamat publik" "$suggested"
            domain="${domain%/}"
            valid_domain "$domain" && break
            echo "  Alamat harus diawali http:// atau https://, tanpa garis miring atau path di belakang."
            domain=""
        done
    elif [ "$fresh" -eq 1 ] && [ -n "$suggested" ]; then
        domain="$suggested"
        echo "Alamat publik terdeteksi: $domain (ganti dengan --domain)."
    fi
fi

# License public key: fetched from the license service on a fresh install.
if [ -n "$license_key" ] && ! valid_license_key "$license_key"; then
    die "--license-public-key harus berbentuk k4.public.… (atau base64url/hex 32 byte)"
fi
if [ "$fresh" -eq 1 ] && [ -z "$license_key" ]; then
    if license_key="$(fetch_license_key)"; then
        :
    elif [ "$interactive" -eq 1 ]; then
        echo
        echo "Kunci publik lisensi tidak bisa diambil dari $LICENSE_SERVICE."
        echo "Edutren tidak berjalan tanpa kunci ini. Salin kunci publik (k4.public....) dari"
        echo "dashboard Edutren, atau dari $LICENSE_SERVICE/v1/licenses/public-key di peramban."
        while :; do
            ask license_key "Kunci publik lisensi"
            valid_license_key "$license_key" && break
            echo "  Kunci harus berbentuk k4.public.… (atau base64url/hex 32 byte), tanpa spasi."
        done
    else
        die "kunci publik lisensi tidak bisa diambil dari $LICENSE_SERVICE; isi --license-public-key"
    fi
fi

# First admin: all of name, email, NIK, and password, from the options/environment or
# asked here. A fresh install has no admin yet; on a reinstall it is checked after start.
admin_given=0
if [ "$no_admin" -eq 0 ]; then
    if [ -n "$admin_name$admin_email$admin_nik$admin_password" ]; then
        for field in name email nik password; do
            value_var="admin_$field"
            problem="$("admin_${field}_problem" "${!value_var}")"
            if [ -n "$problem" ]; then
                if [ "$interactive" -eq 1 ]; then admin_given=0; break; fi
                die "admin pertama: $problem"
            fi
            admin_given=1
        done
    fi
    if [ "$admin_given" -eq 0 ] && [ "$interactive" -eq 1 ] && [ "$fresh" -eq 1 ]; then
        ask_admin
        admin_given=1
    fi
fi

if [ "$interactive" -eq 1 ]; then
    echo
    echo "Ringkasan:"
    echo "- Versi        : $version"
    echo "- Alamat       : ${domain:-(dari pemasangan sebelumnya)}"
    [ "$admin_given" -eq 1 ] && echo "- Admin        : $admin_email"
    [ "$install_node" -eq 1 ] && [ "$(node_major)" -lt "$NODE_MIN" ] && echo "- Node.js      : dipasang otomatis"
    ask_yes "Pasang sekarang?" Y || { echo "Dibatalkan."; exit 1; }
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
if [ "$fresh" -eq 1 ] && [ -z "$module_key" ]; then
    module_key="$(create_module_key)" || die "gagal membuat kunci publisher modul"
    echo "Kunci publisher modul dibuat: /etc/edutren/module-publisher.pem"
fi
[ -n "$license_key" ] && install_args+=(--license-public-key "$license_key")
[ -n "$module_key" ] && install_args+=(--module-public-key "$module_key")

"$release_dir/edutren-server" "${install_args[@]}"
echo "$version" > "$VERSION_FILE"

# ------------------------------------------------------------------ first admin

admin_done=0
# 0 = no admin yet, 1 = admin exists, 2 = API did not answer, 3 = not checked
setup_state=3
if [ "$no_admin" -eq 0 ]; then
    echo
    echo "Menunggu API Edutren siap..."
    needs_setup && setup_state=0 || setup_state=$?
    if [ "$setup_state" -eq 0 ]; then
        if [ "$admin_given" -eq 0 ] && [ "$interactive" -eq 1 ]; then
            ask_admin
            admin_given=1
        fi
        attempts=0
        while [ "$admin_given" -eq 1 ] && [ "$attempts" -lt 3 ]; do
            attempts=$((attempts + 1))
            if create_admin; then
                admin_done=1
                echo "Akun admin $admin_email dibuat."
                break
            elif [ "$?" -eq 3 ] && [ "$interactive" -eq 1 ]; then
                ask_admin_password
            else
                break
            fi
        done
        admin_password=""
    elif [ "$setup_state" -eq 2 ]; then
        echo "API belum menjawab; buat akun admin lewat /setup setelah layanan berjalan."
    fi
fi

origin="${domain:-$(existing_origin)}"
echo
echo "Edutren $version terpasang."
echo "- Alamat   : ${origin:-lihat CORS_ALLOWED_ORIGINS di $ENV_FILE}"
if [ "$admin_done" -eq 1 ]; then
    echo "- Masuk    : ${origin}/login dengan $admin_email, lalu isi token lisensi dari"
    echo "             dashboard Edutren di langkah Ruang kerja."
elif [ "$setup_state" -ne 1 ]; then
    echo "- Setup    : ${origin}/setup untuk membuat akun admin pertama, lalu isi token lisensi."
else
    echo "- Masuk    : ${origin}/login (akun admin sudah ada)."
fi
echo "- Port     : buka port 3000 (atau port reverse proxy Anda) di firewall/security group."
echo "- Versi    : $VERSION_FILE"
echo "- Config   : /etc/edutren/edutren.toml"
echo "- Paket    : $release_dir"
echo "- Update   : sudo bash $release_dir/update.sh"
