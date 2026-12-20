#!/usr/bin/env bash
# Menulis backend/.env untuk PostgreSQL Podman (infra/dev-db-podman.sh).
# Kata sandi dibaca dari berkas kredensial, tidak pernah dicetak.
#
# Mode pengembangan memakai satu role (`.env.example` mengizinkan): uji DB
# menjalankan migrasi lewat DATABASE_URL, sedangkan role `edutren_app` tidak
# berhak membuat objek. `edutren_migrator` dipilih karena pemilik skema namun
# tetap tunduk FORCE RLS (bukan BYPASSRLS), jadi penegakan isolasi tenant tetap
# diuji seperti di produksi.
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
envf="${EDUTREN_DB_ENV:-$HOME/.config/edutren/db.env}"
[ -f "$envf" ] || { echo "kredensial DB belum ada: $envf" >&2; exit 1; }

set -a
# shellcheck disable=SC1090
. "$envf"
set +a

db_url() {
    printf 'postgres://%s:%s@127.0.0.1:5434/edutren_dev' "$1" "$2"
}
# Paritas dengan infra/docker-compose.dev.yml: DATABASE_URL memakai POSTGRES_USER
# (superuser) dan satu role untuk migrasi. Uji DB memang menuntut itu - mis.
# archive_workspace memanggil archive::export di luar konteks tenant. Konsekuensi
# yang dicatat sebagai celah: uji itu tidak menguji RLS. Penegakan RLS dibuktikan
# terpisah oleh cross_tenant (SET ROLE edutren_app).
migration_url="$(db_url "$POSTGRES_USER" "$POSTGRES_PASSWORD")"
app_url="$(db_url "$POSTGRES_USER" "$POSTGRES_PASSWORD")"

sed \
    -e "s|^DATABASE_URL=.*|DATABASE_URL=${app_url}|" \
    -e "s|^# MIGRATION_DATABASE_URL=.*|MIGRATION_DATABASE_URL=${migration_url}|" \
    "$repo/backend/.env.example" >"$repo/backend/.env"
chmod 600 "$repo/backend/.env"

# Berkas env systemd (`base.env`/`module.env`) menduplikasi URL basis data.
# Tanpa penyelarasan, kredensial lama tertinggal di sana dan gateway gagal
# dengan "password authentication failed" walau backend/.env sudah benar.
sync_urls() {
    [ -f "$1" ] || return 0
    sed -i \
        -e "s|^DATABASE_URL=.*|DATABASE_URL=${app_url}|" \
        -e "s|^MIGRATION_DATABASE_URL=.*|MIGRATION_DATABASE_URL=${migration_url}|" \
        "$1"
    printf 'URL basis data diselaraskan: %s\n' "$1"
}
for f in "${XDG_CONFIG_HOME:-$HOME/.config}/edutren/base.env" \
    "${XDG_CONFIG_HOME:-$HOME/.config}/edutren/module.env"; do
    sync_urls "$f"
done

printf 'backend/.env ditulis (mode 600)\n'
if grep -q 'REDACTED' "$repo/backend/.env"; then
    echo "PERINGATAN: masih ada placeholder REDACTED" >&2
    exit 1
fi
printf 'URL: %s\n' "$(grep -E '^(DATABASE_URL|MIGRATION_DATABASE_URL)=' "$repo/backend/.env" | sed -E 's|//[^@]*@|//***@|')"
