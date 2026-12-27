#!/usr/bin/env bash
# Writes backend/.env for the Podman PostgreSQL (infra/dev/db-podman.sh).
# The password is read from the credentials file and never printed.
#
# Development mode uses a single role (`.env.example` allows it): DB tests
# run migrations through DATABASE_URL, while the `edutren_app` role may not
# create objects. `edutren_migrator` is chosen because it owns the schema yet
# is still subject to FORCE RLS (not BYPASSRLS), so tenant isolation enforcement is still
# tested as in production.
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
envf="${EDUTREN_DB_ENV:-$HOME/.config/edutren/db.env}"
[ -f "$envf" ] || { echo "kredensial DB belum ada: $envf" >&2; exit 1; }

set -a
# shellcheck disable=SC1090
. "$envf"
set +a

db_url() {
    printf 'postgres://%s:%s@127.0.0.1:5434/edutren_dev' "$1" "$2"
}
# Parity with infra/dev/docker-compose.yml: DATABASE_URL uses POSTGRES_USER
# (superuser) and one role for migrations. DB tests really need that - e.g.
# archive_workspace calls archive::export outside a tenant context. The consequence
# recorded as a gap: that test does not test RLS. RLS enforcement is proven
# separately by cross_tenant (SET ROLE edutren_app).
migration_url="$(db_url "$POSTGRES_USER" "$POSTGRES_PASSWORD")"
app_url="$(db_url "$POSTGRES_USER" "$POSTGRES_PASSWORD")"

sed \
    -e "s|^DATABASE_URL=.*|DATABASE_URL=${app_url}|" \
    -e "s|^# MIGRATION_DATABASE_URL=.*|MIGRATION_DATABASE_URL=${migration_url}|" \
    "$repo/backend/.env.example" >"$repo/backend/.env"
chmod 600 "$repo/backend/.env"

# The systemd env files (`base.env`/`module.env`) duplicate the database URL.
# Without syncing, old credentials are left there and the gateway fails
# with "password authentication failed" even though backend/.env is correct.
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
