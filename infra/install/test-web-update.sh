#!/usr/bin/env bash
# Checks the root side of an update started from the web (K-124) on a real systemd: the request
# the API leaves starts edutren-update.service, which runs update.sh and reports back. update.sh
# itself is a stand-in here. Changes the machine (units, /usr/local/bin), so only run it on a
# throwaway one, such as a CI runner.
#
#   sudo bash infra/install/test-web-update.sh backend/target/debug/edutren-server
set -euo pipefail

binary="$(realpath "${1:?usage: test-web-update.sh <edutren-server>}")"
request=/var/lib/edutren/update-request.json
state=/var/lib/edutren-update
[ ! -e /etc/edutren/edutren.env ] || { echo "Edutren terpasang di mesin ini; uji dibatalkan." >&2; exit 1; }

package="$(mktemp -d)"
trap 'rm -rf "$package"' EXIT
cp "$binary" "$package/edutren-server"
cat > "$package/update.sh" <<'SH'
#!/usr/bin/env bash
echo INSTALL > "$EDUTREN_STEP_FILE"
echo "uid $(id -u) $*"
[ "$2" != v99.0.1 ] || { echo "GAGAL: checksum tidak cocok"; exit 1; }
SH

id -u edutren >/dev/null 2>&1 || useradd --system --home /var/lib/edutren --shell /usr/sbin/nologin edutren
install -d -o edutren -g edutren /var/lib/edutren
install -m 0755 "$binary" /usr/local/bin/edutren-server
"$package/edutren-server" enable-web-update
systemctl is-active --quiet edutren-update.path

# Asks as the API user and prints the state once the run has ended.
ask() {
    local id="00000000-0000-7000-8000-00000000000$1"
    printf '{"id":"%s","version":"%s"}' "$id" "$2" > "$package/request"
    install -o edutren -g edutren -m 0600 "$package/request" /var/lib/edutren/draft
    runuser -u edutren -- mv /var/lib/edutren/draft "$request"
    for _ in $(seq 30); do
        if runuser -u edutren -- grep -qs "\"id\":\"$id\",\"state\":\"\(SUCCEEDED\|FAILED\)\"" "$state/status.json"; then
            runuser -u edutren -- cat "$state/status.json"
            return
        fi
        sleep 1
    done
    journalctl -u edutren-update.service --no-pager -n 30 >&2
    echo "tidak ada hasil untuk $2" >&2
    exit 1
}

expect() {
    case "$1" in *"$2"*) echo "ok: $3" ;; *) echo "GAGAL: $3: $1" >&2; exit 1 ;; esac
}

expect "$(ask 1 v99.0.0)" SUCCEEDED "versi baru dipasang"
expect "$(cat "$state/log.txt")" "uid 0 --version v99.0.0 --yes" "update.sh berjalan sebagai root"
expect "$(ask 2 v99.0.1)" "checksum tidak cocok" "sebab kegagalan dilaporkan"
# The path unit keeps working after a failed run, and never runs an older release.
expect "$(ask 3 v0.0.1)" "tidak lebih baru" "versi lama ditolak"
[ ! -e "$request" ] || { echo "permintaan tertinggal" >&2; exit 1; }
if runuser -u edutren -- touch "$state/status.json" 2>/dev/null; then
    echo "pengguna edutren dapat mengubah hasil" >&2
    exit 1
fi
echo "ok: hasil hanya ditulis root"
