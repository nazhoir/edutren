#!/usr/bin/env bash
# Backup terjadwal, checksum SHA-256, uji restore otomatis ke DB sementara, dan retensi (F6.04).
# Pemakaian:
#   DATABASE_URL=postgres://... ./infra/scripts/backup-restore.sh backup [DIR]
#   DATABASE_URL=postgres://... ./infra/scripts/backup-restore.sh verify <FILE.dump> [TMP_DB_NAME]
#   ./infra/scripts/backup-restore.sh prune [DIR] [DAYS]
set -euo pipefail

cmd="${1:-}"
BACKUP_DIR="${2:-${EDUTREN_BACKUP_DIR:-/var/backups/edutren}}"
RETENTION_DAYS="${3:-${EDUTREN_BACKUP_RETENTION_DAYS:-14}}"

require_cmd() {
    command -v "$1" >/dev/null 2>&1 || {
        echo "galat: perintah '$1' tidak ditemukan" >&2
        exit 1
    }
}

sha256_file() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{print $1}'
    else
        shasum -a 256 "$1" | awk '{print $1}'
    fi
}

case "$cmd" in
    backup)
        : "${DATABASE_URL:?DATABASE_URL wajib diisi}"
        require_cmd pg_dump
        mkdir -p "$BACKUP_DIR"
        umask 077
        stamp="$(date -u +%Y%m%dT%H%M%SZ)"
        dump="${BACKUP_DIR}/edutren-${stamp}.dump"
        pg_dump --format=custom --no-owner --no-acl --dbname="$DATABASE_URL" --file="$dump"
        checksum="$(sha256_file "$dump")"
        printf '%s  %s\n' "$checksum" "$(basename "$dump")" > "${dump}.sha256"
        echo "Backup selesai: $dump"
        echo "Checksum SHA-256: $checksum"
        ;;
    verify)
        dump="${2:-}"
        [ -n "$dump" ] && [ -f "$dump" ] || {
            echo "galat: berkas backup tidak ditemukan: $dump" >&2
            exit 1
        }
        : "${DATABASE_URL:?DATABASE_URL (admin/koneksi pembuatan DB uji) wajib diisi}"
        require_cmd pg_restore
        require_cmd psql
        if [ -f "${dump}.sha256" ]; then
            expected="$(awk '{print $1}' "${dump}.sha256")"
            actual="$(sha256_file "$dump")"
            [ "$expected" = "$actual" ] || {
                echo "galat: checksum SHA-256 tidak cocok ($actual != $expected)" >&2
                exit 1
            }
            echo "Checksum SHA-256 cocok."
        fi
        tmp_db="${3:-edutren_restore_check_$$}"
        case "$tmp_db" in
            *[!a-zA-Z0-9_]*)
                echo "galat: nama DB sementara tidak valid: $tmp_db" >&2
                exit 1
                ;;
        esac
        base_url="${DATABASE_URL%/*}"
        trap 'psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -c "DROP DATABASE IF EXISTS \"$tmp_db\" WITH (FORCE);" >/dev/null 2>&1 || true' EXIT
        psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -c "CREATE DATABASE \"$tmp_db\";" >/dev/null
        pg_restore --no-owner --no-acl --exit-on-error --dbname="${base_url}/${tmp_db}" "$dump"
        tables="$(psql "${base_url}/${tmp_db}" -tAc "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = 'public' OR table_schema LIKE 'm_%';")"
        migrations="$(psql "${base_url}/${tmp_db}" -tAc "SELECT COUNT(*) FROM _sqlx_migrations WHERE success = TRUE;" 2>/dev/null || echo 0)"
        echo "Uji restore berhasil: ${tables} tabel, ${migrations} migrasi sukses (DB sementara '$tmp_db' dihapus otomatis)."
        ;;
    prune)
        [ -d "$BACKUP_DIR" ] || exit 0
        find "$BACKUP_DIR" -maxdepth 1 -type f \( -name 'edutren-*.dump' -o -name 'edutren-*.dump.sha256' \) -mtime "+${RETENTION_DAYS}" -print -delete
        ;;
    *)
        echo "Pemakaian: $0 {backup [DIR]|verify <FILE.dump> [TMP_DB]|prune [DIR] [DAYS]}" >&2
        exit 2
        ;;
esac
