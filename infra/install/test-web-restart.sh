#!/usr/bin/env bash
# Checks "Mulai ulang layanan" (K-125) on a real systemd: with the very unit the installer writes,
# hardening included, POST /system/restart ends the API and systemd starts it again. Changes the
# machine, so only run it on a throwaway one, such as a CI runner. Needs psql, python3, and a
# migrated database.
#
#   sudo --preserve-env=DATABASE_URL,JWT_ACCESS_SECRET,JWT_REFRESH_SECRET \
#       bash infra/install/test-web-restart.sh backend/target/debug/edutren-server
set -euo pipefail

binary="$(realpath "${1:?usage: test-web-restart.sh <edutren-server>}")"
installer="$(cd "$(dirname "$0")/../.." && pwd)/backend/bins/edutren-server/src/installer.rs"
api=http://127.0.0.1:8080
[ ! -e /etc/edutren/edutren.env ] || { echo "Edutren terpasang di mesin ini; uji dibatalkan." >&2; exit 1; }

fail() {
    echo "GAGAL: $1" >&2
    journalctl -u edutren.service --no-pager -n 40 >&2
    exit 1
}

id -u edutren >/dev/null 2>&1 || useradd --system --home /var/lib/edutren --shell /usr/sbin/nologin edutren
install -d -o edutren -g edutren /var/lib/edutren
install -d -m 0750 -g edutren /etc/edutren
install -m 0755 "$binary" /usr/local/bin/edutren-server
(
    umask 027
    printf '%s\n' "DATABASE_URL=$DATABASE_URL" "JWT_ACCESS_SECRET=$JWT_ACCESS_SECRET" \
        "JWT_REFRESH_SECRET=$JWT_REFRESH_SECRET" APP_HOST=127.0.0.1 APP_PORT=8080 \
        > /etc/edutren/edutren.env
)
python3 - "$installer" > /etc/systemd/system/edutren.service <<'PY'
import re, sys
source = open(sys.argv[1]).read()
body = source[source.index("fn write_api_unit"):]
unit = re.search(r'format!\(\s*"(.*?)"\s*\)', body, re.S).group(1)
print(unit.format(ENV_FILE="/etc/edutren/edutren.env", BIN_PATH="/usr/local/bin/edutren-server"))
PY
systemctl daemon-reload
systemctl start edutren.service

healthy() {
    for _ in $(seq 60); do
        curl -fsS -o /dev/null --max-time 2 "$api/health/live" 2>/dev/null && return
        sleep 0.5
    done
    fail "API tidak sehat ($1)"
}
healthy "saat dinyalakan"

user="$(python3 -c 'import uuid; print(uuid.uuid4())')"
psql "$DATABASE_URL" -qv ON_ERROR_STOP=1 -c "INSERT INTO core_users (id, email, full_name, password_hash, is_active, is_superadmin) VALUES ('$user', '$user@uji.test', 'Uji Restart', 'x', TRUE, TRUE)"
token="$(python3 - "$user" <<'PY'
import base64, hashlib, hmac, json, os, sys
part = lambda raw: base64.urlsafe_b64encode(raw).rstrip(b"=")
claims = {"sub": sys.argv[1], "is_superadmin": True, "token_version": 0, "exp": 4000000000, "iat": 0}
head = part(b'{"alg":"HS256","typ":"JWT"}') + b"." + part(json.dumps(claims).encode())
print((head + b"." + part(hmac.new(os.environ["JWT_ACCESS_SECRET"].encode(), head, hashlib.sha256).digest())).decode())
PY
)"

pid() { systemctl show -p MainPID --value edutren.service; }
before="$(pid)"
answer="$(curl -sS -X POST -H "Authorization: Bearer $token" "$api/api/v1/system/restart")"
case "$answer" in *'"restarting":true'*) echo "ok: permintaan diterima" ;; *) fail "jawaban: $answer" ;; esac
for _ in $(seq 40); do
    now="$(pid)"
    [ "$now" = "$before" ] || [ "$now" = 0 ] || break
    sleep 0.5
done
[ "$now" != "$before" ] && [ "$now" != 0 ] || fail "layanan tidak dinyalakan lagi"
healthy "setelah dimulai ulang"
echo "ok: systemd menyalakan layanan lagi"
[ "$(psql "$DATABASE_URL" -qAtc "SELECT count(*) FROM core_audit_logs WHERE action = 'SYSTEM_RESTARTED' AND actor_user_id = '$user'")" = 1 ] \
    || fail "tidak tercatat di log audit"
echo "ok: tercatat di log audit"
if journalctl -u edutren.service --no-pager | grep -q "Failed with result"; then
    fail "mulai ulang dicatat sebagai kegagalan"
fi
echo "ok: tidak dicatat sebagai kegagalan"
systemctl stop edutren.service
