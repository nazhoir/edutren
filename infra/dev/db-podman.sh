#!/usr/bin/env bash
# Rootless PostgreSQL 17 for tests on a Debian 13 host without system packages.
# Mimics infra/compose/docker-compose.selfhosted.yml: the edutren_app/edutren_migrator roles
# from infra/postgres/init-rls-roles.sh, host port 5434 (dev habit), data in
# the podman volume `edutren_pgdata`.
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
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

# `--supervise` runs the container in the foreground (without `-d`) so systemd
# supervises it. An unsupervised detached container once stopped on its own
# (`Exited (0)`) and made the API return 500 with nothing to restart it.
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

# Development/test only: `cross_tenant.rs` connects as the schema owner
# and then runs `SET ROLE edutren_app` to prove tenant isolation. Production does not
# need this (the gateway uses edutren_app directly), so the grant is not put in
# infra/postgres/init-rls-roles.sh.
podman exec edutren-db psql -U edutren -d edutren_dev -v ON_ERROR_STOP=1 -q \
    -c "GRANT edutren_app TO edutren_migrator"
printf 'grant uji: edutren_migrator boleh SET ROLE edutren_app\n'

# User systemd unit so PostgreSQL comes back after a reboot (without root).
# The container is recreated on every boot by this script itself.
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
ExecStart=/usr/bin/bash "$repo/infra/dev/db-podman.sh" --supervise
TimeoutStartSec=180

[Install]
WantedBy=default.target
UNIT
    systemctl --user daemon-reload
    systemctl --user enable edutren-db.service
    printf 'unit: %s/edutren-db.service (enabled)\n' "$unit_dir"
fi
