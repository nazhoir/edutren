#!/usr/bin/env bash
# PostgreSQL 17 rootless untuk uji di host Debian 13 tanpa paket sistem.
# Meniru infra/docker-compose.selfhosted.yml: role edutren_app/edutren_migrator
# dari infra/postgres/init-rls-roles.sh, port host 5434 (kebiasaan dev), data di
# volume podman `edutren_pgdata`.
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
envf="${EDUTREN_DB_ENV:-$HOME/.config/edutren/db.env}"
mkdir -p "$(dirname "$envf")"

if [ ! -f "$envf" ]; then
    umask 077
    {
        echo "POSTGRES_USER=edutren"
        echo "POSTGRES_PASSWORD=$(openssl rand -hex 20)"
        echo "POSTGRES_DB=edutren_dev"
        echo "EDUTREN_APP_PASSWORD=$(openssl rand -hex 20)"
        echo "EDUTREN_MIGRATOR_PASSWORD=$(openssl rand -hex 20)"
    } >"$envf"
    printf 'kredensial DB ditulis ke %s (tidak dicetak)\n' "$envf"
fi

# `--supervise` menjalankan container di depan (tanpa `-d`) supaya systemd yang
# mengawasi. Container detached yang tidak diawasi pernah berhenti sendiri
# (`Exited (0)`) dan membuat API 500 tanpa ada yang menghidupkannya kembali.
run_args=(
    run --rm --name edutren-db
    --env-file "$envf"
    -v "$repo/infra/postgres/init-rls-roles.sh:/docker-entrypoint-initdb.d/10-rls-roles.sh:ro"
    -v edutren_pgdata:/var/lib/postgresql/data
    -p 5434:5432
    docker.io/library/postgres:17-alpine
)

if [ "${1:-}" = "--supervise" ]; then
    podman rm -f edutren-db >/dev/null 2>&1 || true
    exec podman "${run_args[@]}"
fi

podman rm -f edutren-db >/dev/null 2>&1 || true
detached=("${run_args[0]}" -d "${run_args[@]:1}")
podman "${detached[@]}" >/dev/null

for _ in $(seq 1 90); do
    if podman exec edutren-db pg_isready -U edutren -d edutren_dev >/dev/null 2>&1; then
        break
    fi
    sleep 1
done
podman exec edutren-db pg_isready -U edutren -d edutren_dev >/dev/null || {
    echo "postgres tidak siap; log:" >&2
    podman logs --tail 30 edutren-db >&2
    exit 1
}

printf 'siap: '
podman exec edutren-db psql -U edutren -d edutren_dev -tAq \
    -c "select version()" | cut -d, -f1
printf 'role: '
podman exec edutren-db psql -U edutren -d edutren_dev -tAq \
    -c "select string_agg(rolname || '=' || rolbypassrls, ', ' order by rolname) from pg_roles where rolname like 'edutren%'"
printf 'ekstensi: '
podman exec edutren-db psql -U edutren -d edutren_dev -tAq \
    -c "select string_agg(extname, ', ' order by extname) from pg_extension"

# Khusus pengembangan/uji: `cross_tenant.rs` menghubung sebagai pemilik skema
# lalu `SET ROLE edutren_app` untuk membuktikan isolasi tenant. Produksi tidak
# butuh ini (gateway langsung memakai edutren_app), jadi grant tidak ditaruh di
# infra/postgres/init-rls-roles.sh.
podman exec edutren-db psql -U edutren -d edutren_dev -v ON_ERROR_STOP=1 -q \
    -c "GRANT edutren_app TO edutren_migrator"
printf 'grant uji: edutren_migrator boleh SET ROLE edutren_app\n'

# Unit systemd pengguna supaya PostgreSQL ikut hidup setelah reboot (tanpa root).
# Container dibuat ulang setiap boot oleh skrip ini sendiri.
if [ "${1:-}" = "--install-unit" ]; then
    unit_dir="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
    mkdir -p "$unit_dir"
    cat > "$unit_dir/edutren-db.service" <<UNIT
[Unit]
Description=PostgreSQL 17 dev (Edutren, rootless)
After=network-online.target

[Service]
Type=simple
Restart=always
RestartSec=5
StartLimitIntervalSec=0
ExecStart=/usr/bin/bash "$repo/infra/dev-db-podman.sh" --supervise
TimeoutStartSec=180

[Install]
WantedBy=default.target
UNIT
    systemctl --user daemon-reload
    systemctl --user enable edutren-db.service
    printf 'unit: %s/edutren-db.service (enabled)\n' "$unit_dir"
fi
