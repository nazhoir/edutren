#!/usr/bin/env bash
# Bootstrap a Linux host (Debian 13 / Ubuntu 24.04) for builds, DB tests, and
# Edutren runtime benchmarks. Idempotent; safe to run repeatedly.
#
#   sudo infra/dev/bootstrap-linux.sh [--skip-k6] [--force-distro]
#
# What it does:
#   1. build packages: gcc/make, pkg-config, curl, git, jq, python3, unzip
#   2. local PostgreSQL + the edutren_dev database + the edutren_app role (DML, subject
#      to RLS) and edutren_migrator (schema owner) + the pgcrypto/citext/
#      btree_gist extensions. Random passwords are written to backend/.env, not printed.
#   3. rustup + the stable toolchain (edition 2024 needs >= 1.85) + rustfmt/clippy
#   4. Bun
#   5. k6 (optional, used by infra/loadtest/bench-runtime.sh)
#
# Intentionally NOT done here: the `edutren` system user, /etc/edutren, and
# systemd units. That is the job of `sudo edutren-server install` from the release binary,
# because their content (EnvironmentFile, MODULES_DIR, sudoers restart) is decided by code.
#
# The old dev environment used Podman on port 5434; this host uses the system
# PostgreSQL on port 5432. The port can be overridden through DB_PORT.
#
# Test note: the `edutren-tenant-tests` suite needs a connecting role that may
# run migrations AND bypass RLS (parity with docker-compose.dev.yml), so the
# edutren_app DATABASE_URL below is only for the gateway. For tests use the
# dev infrastructure in infra/dev/db-podman.sh + infra/dev/env-write.sh.

set -euo pipefail

DB_NAME="${DB_NAME:-edutren_dev}"
DB_HOST="${DB_HOST:-127.0.0.1}"
DB_PORT="${DB_PORT:-5432}"
skip_k6=0
force_distro="${EDUTREN_BOOTSTRAP_FORCE:-0}"

log() { printf '\n== %s\n' "$*"; }
die() { printf 'GAGAL: %s\n' "$*" >&2; exit 1; }

for arg in "$@"; do
    case "$arg" in
        --skip-k6) skip_k6=1 ;;
        --force-distro) force_distro=1 ;;
        -h | --help) sed -n '2,24p' "$0"; exit 0 ;;
        *) die "argumen tidak dikenal: $arg" ;;
    esac
done

[ "$(id -u)" = 0 ] || die "jalankan sebagai root: sudo infra/dev/bootstrap-linux.sh"
user="${SUDO_USER:-}"
[ -n "$user" ] && [ "$user" != root ] || die "jalankan lewat sudo dari akun pengguna biasa, bukan root langsung"

repo="$(cd "$(dirname "$0")/../.." && pwd)"
[ -f "$repo/backend/Cargo.toml" ] || die "bukan akar repo Edutren: $repo"

# ---------------------------------------------------------------- distro gate
log "memeriksa distro"
. /etc/os-release
supported=0
case "${ID:-}" in
    debian) [ "${VERSION_ID:-}" = "13" ] && supported=1 ;;
    ubuntu) [ "${VERSION_ID:-}" = "24.04" ] && supported=1 ;;
esac
if [ "$supported" != 1 ]; then
    [ "$force_distro" = 1 ] && {
        printf 'PERINGATAN: %s %s di luar target (Debian 13 / Ubuntu 24.04); dilanjutkan karena --force-distro.\n' "${ID:-?}" "${VERSION_ID:-?}"
    } || die "target resmi Debian 13 / Ubuntu 24.04, ditemukan ${ID:-?} ${VERSION_ID:-?} (paksa dengan --force-distro)"
fi
printf '%s %s, %s\n' "${PRETTY_NAME:-?}" "$(uname -m)" "$(uname -r)"

# ---------------------------------------------------------------- paket sistem
log "memasang paket sistem"
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq --no-install-recommends \
    build-essential pkg-config ca-certificates openssl curl git jq python3 unzip \
    postgresql postgresql-contrib

psql_version="$(psql --version | awk '{print $3}')"
printf 'psql %s\n' "$psql_version"
case "$psql_version" in
    1[7-9].* | 2[0-9].*) ;;
    *) printf 'PERINGATAN: proyek menargetkan PostgreSQL 17, terpasang %s.\n' "$psql_version" ;;
esac

systemctl enable --now postgresql >/dev/null
systemctl is-active --quiet postgresql || die "postgresql tidak aktif"

# ------------------------------------------------------- DB roles + database
psql_super() { runuser -u postgres -- psql -v ON_ERROR_STOP=1 -tAq "$@"; }

rand_hex() { openssl rand -hex 24; }

log "menyiapkan database $DB_NAME"
role_exists() { [ "$(psql_super -c "SELECT 1 FROM pg_roles WHERE rolname='$1'")" = "1" ]; }

db_ready=1
if role_exists edutren_app && role_exists edutren_migrator; then
    printf 'role edutren_app/edutren_migrator sudah ada; kata sandi tidak diubah.\n'
else
    db_ready=0
    app_pw="$(rand_hex)"
    mig_pw="$(rand_hex)"
    psql_super -c "CREATE ROLE edutren_app WITH LOGIN NOINHERIT NOBYPASSRLS PASSWORD '$app_pw'" 2>/dev/null ||
        psql_super -c "ALTER ROLE edutren_app WITH LOGIN NOINHERIT NOBYPASSRLS PASSWORD '$app_pw'"
    psql_super -c "CREATE ROLE edutren_migrator WITH LOGIN NOINHERIT PASSWORD '$mig_pw'" 2>/dev/null ||
        psql_super -c "ALTER ROLE edutren_migrator WITH LOGIN NOINHERIT PASSWORD '$mig_pw'"
    printf 'role edutren_app dan edutren_migrator dibuat.\n'
fi

if [ "$(psql_super -c "SELECT 1 FROM pg_database WHERE datname='$DB_NAME'")" = "1" ]; then
    psql_super -c "ALTER DATABASE $DB_NAME OWNER TO edutren_migrator" >/dev/null
else
    psql_super -c "CREATE DATABASE $DB_NAME OWNER edutren_migrator" >/dev/null
fi

psql_super -d "$DB_NAME" <<'SQL' >/dev/null
CREATE EXTENSION IF NOT EXISTS pgcrypto;
CREATE EXTENSION IF NOT EXISTS citext;
CREATE EXTENSION IF NOT EXISTS btree_gist;
GRANT ALL ON SCHEMA public TO edutren_migrator;
SQL
printf 'ekstensi pgcrypto/citext/btree_gist siap.\n'

env_file="$repo/backend/.env"
if [ -f "$env_file" ]; then
    printf '%s sudah ada; tidak ditimpa.\n' "$env_file"
elif [ "$db_ready" = 1 ]; then
    printf 'PERINGATAN: %s belum ada dan kata sandi role tidak diketahui (role sudah ada sebelumnya).\n' "$env_file"
    printf '            Isi manual DATABASE_URL dan MIGRATION_DATABASE_URL, lalu jalankan ulang.\n'
else
    umask 077
    sed \
        -e "s|^DATABASE_URL=.*|DATABASE_URL=postgres://edutren_app:${app_pw}@${DB_HOST}:${DB_PORT}/${DB_NAME}|" \
        -e "s|^# MIGRATION_DATABASE_URL=.*|MIGRATION_DATABASE_URL=postgres://edutren_migrator:${mig_pw}@${DB_HOST}:${DB_PORT}/${DB_NAME}|" \
        "$repo/backend/.env.example" >"$env_file"
    chown "$user:$user" "$env_file"
    chmod 600 "$env_file"
    printf '%s ditulis (kata sandi acak, tidak dicetak).\n' "$env_file"
fi

# ----------------------------------------------------------------- toolchain
log "memasang Rust untuk pengguna $user"
home="$(getent passwd "$user" | cut -d: -f6)"
if [ -x "$home/.cargo/bin/rustc" ]; then
    printf 'rustup sudah ada: %s\n' "$(runuser -u "$user" -- "$home/.cargo/bin/rustc" --version)"
else
    runuser -u "$user" -- bash -c \
        'curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable'
fi
runuser -u "$user" -- "$home/.cargo/bin/rustup" component add rustfmt clippy >/dev/null
rustc_version="$(runuser -u "$user" -- "$home/.cargo/bin/rustc" --version)"
printf '%s\n' "$rustc_version"

log "memasang Bun untuk pengguna $user"
if [ -x "$home/.bun/bin/bun" ]; then
    printf 'bun sudah ada: %s\n' "$(runuser -u "$user" -- "$home/.bun/bin/bun" --version)"
else
    runuser -u "$user" -- bash -c 'curl -fsSL https://bun.sh/install | bash' >/dev/null
fi

if [ "$skip_k6" = 1 ]; then
    log "k6 dilewati (--skip-k6); p95 latensi tidak akan terukur"
elif command -v k6 >/dev/null 2>&1; then
    log "k6 sudah ada: $(k6 version)"
else
    log "memasang k6 (boleh gagal tanpa membatalkan bootstrap)"
    k6_tag="$(curl -fsSL https://api.github.com/repos/grafana/k6/releases/latest |
        sed -n 's/.*"tag_name": *"\(v[^"]*\)".*/\1/p' | head -1)"
    if [ -n "$k6_tag" ]; then
        tmp="$(mktemp -d)"
        if curl -fsSL "https://github.com/grafana/k6/releases/download/$k6_tag/k6-$k6_tag-linux-amd64.tar.gz" |
            tar -xz -C "$tmp" --strip-components=1 &&
            install -m 0755 "$tmp/k6" /usr/local/bin/k6; then
            printf 'k6 %s terpasang di /usr/local/bin/k6\n' "$(k6 version)"
        else
            printf 'PERINGATAN: unduhan k6 gagal; infra/loadtest/bench-runtime.sh tetap jalan tanpa p95.\n'
        fi
        rm -rf "$tmp"
    else
        printf 'PERINGATAN: rilis k6 tidak ditemukan; lewati.\n'
    fi
fi

# ------------------------------------------------------------------- ringkasan
log "selesai"
cat <<EOF
Host      : ${PRETTY_NAME:-?} $(uname -m), systemd $(systemctl --version | awk 'NR==1{print $2}'), $(nproc) core
Postgres  : $psql_version di ${DB_HOST}:${DB_PORT}, database ${DB_NAME}
Rust      : ${rustc_version}
Env       : $env_file

Langkah berikutnya (sebagai $user, dari $repo/backend):
  source \$HOME/.cargo/env
  cargo build --workspace            # slow the first time; use -j or per package if needed
  APP_MODE=migrate cargo run --quiet --bin edutren-server
  cargo test -p tenant --test cross_tenant -- --nocapture
EOF
