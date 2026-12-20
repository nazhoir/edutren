#!/usr/bin/env bash
# Kosongkan basis data dev lalu jalankan ulang seluruh migrasi.
#
#   infra/dev-db-reset.sh          # tanya konfirmasi
#   infra/dev-db-reset.sh --ya     # tanpa konfirmasi
#
# Kenapa perlu: `cargo test --workspace` menulis fixture tenant (pengguna
# `uji-…@example.test`, yayasan "Yayasan Berbagi") ke basis data dev lewat
# `DATABASE_URL`. Fixture itu punya keanggotaan `INSTITUTION_ADMIN`, sehingga
# `GET /api/v1/setup` membalas `needs_setup: false` dan wizard setup terkunci
# walau tidak ada satu pun akun yang sandinya diketahui.
#
# Skema yang dihapus: `public` + seluruh `m_<modul>`. Basis data tidak di-drop
# supaya `ALTER DEFAULT PRIVILEGES` dari `infra/postgres/init-rls-roles.sh`
# (per-basis-data) tetap berlaku.
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
container="${EDUTREN_DB_CONTAINER:-edutren-db}"
db="${EDUTREN_DB_NAME:-edutren_dev}"
user="${EDUTREN_DB_OWNER:-edutren}"

if [ "${1:-}" != "--ya" ]; then
    printf 'Hapus SELURUH data di %s/%s lalu migrasi ulang? [y/N] ' "$container" "$db"
    read -r jawab
    case "$jawab" in
        y|Y|ya|YA) ;;
        *) echo "dibatalkan"; exit 1 ;;
    esac
fi

psql_db() { podman exec "$container" psql -U "$user" -d "$db" -v ON_ERROR_STOP=1 -q "$@"; }

# Container kini diawasi unit systemd (`--supervise`): hidupkan lewat unit agar
# tidak bentrok dengan `Restart=always` milik unit itu.
if systemctl --user cat edutren-db.service >/dev/null 2>&1; then
    systemctl --user start edutren-db.service
else
    podman start "$container" >/dev/null
fi

for _ in $(seq 1 60); do
    podman container exists "$container" \
        && podman exec "$container" pg_isready -U "$user" -d "$db" >/dev/null 2>&1 && break
    sleep 1
done
if ! podman container exists "$container"; then
    echo "container $container tidak ada; jalankan infra/dev-db-podman.sh" >&2
    exit 1
fi

# Gateway memegang koneksi; hentikan dulu agar DROP SCHEMA tidak menunggu lock.
if command -v systemctl >/dev/null && systemctl --user is-active edutren.service >/dev/null 2>&1; then
    systemctl --user stop edutren.service
    echo "gateway dihentikan sementara"
fi

schemas=$(podman exec "$container" psql -U "$user" -d "$db" -tAc \
    "SELECT nspname FROM pg_namespace
      WHERE nspname NOT LIKE 'pg\\_%' AND nspname <> 'information_schema'")
for s in $schemas; do
    podman exec "$container" psql -U "$user" -d "$db" -q \
        -c "DROP SCHEMA IF EXISTS \"$s\" CASCADE" 2>/dev/null
done
psql_db -c "CREATE SCHEMA public AUTHORIZATION $user; GRANT ALL ON SCHEMA public TO PUBLIC;"
echo "skema dikosongkan"

"$repo/infra/dev-rust.sh" env APP_MODE=migrate cargo run --quiet --bin edutren-server

if command -v systemctl >/dev/null && systemctl --user is-enabled edutren.service >/dev/null 2>&1; then
    systemctl --user start edutren.service
    for _ in $(seq 1 60); do
        if curl -fsS -o /dev/null --max-time 2 http://127.0.0.1:8080/health/ready; then
            break
        fi
        sleep 1
    done
    printf 'status setup: '
    curl -s http://127.0.0.1:8080/api/v1/setup | head -c 120
    echo
fi

echo "selesai: buka /setup untuk membuat admin pertama"
