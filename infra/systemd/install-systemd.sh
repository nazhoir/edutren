#!/usr/bin/env bash
# Pasang template unit modul dan daemon agen (T-291/T-304).
# Pakai: infra/systemd/install-systemd.sh [/usr/lib/postren/postren-agent]
# Prasyarat: pengguna sistem `postren` sudah ada (dibuat `postren-server install`).
set -euo pipefail

bin="${1:-/usr/lib/postren/postren-agent}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"

if [ ! -x "$bin" ]; then
    echo "Biner agen tidak ada: $bin" >&2
    echo "Salin hasil 'cargo build --release -p postren-agent' lebih dulu." >&2
    exit 1
fi
if ! id -u postren >/dev/null 2>&1; then
    echo "Pengguna sistem 'postren' belum ada; jalankan 'postren-server install'." >&2
    exit 1
fi
if [ ! -f /etc/postren/agent.env ]; then
    echo "/etc/postren/agent.env belum ada (isi POSTREN_PUBLISHER_KEY dan POSTREN_GATEWAY_UID)." >&2
    exit 1
fi

install -d -m 0755 /usr/lib/postren/modules
install -d -m 0750 -o postren -g postren /etc/postren/credentials
install -d -m 0750 -o postren -g postren /var/lib/postren/packages
install -m 0644 "$here/postren-module@.service" /etc/systemd/system/postren-module@.service
install -m 0644 "$here/postren-agent.service" /etc/systemd/system/postren-agent.service

systemctl daemon-reload
systemctl enable --now postren-agent.service
systemctl restart postren.service

echo "Template postren-module@ dan agen terpasang."
echo "Paket modul diletakkan di /var/lib/postren/packages/<versi>/index.json (+ .sig) dan artefaknya."
echo "Repositori sumber: $root/dist/modules"
