#!/usr/bin/env bash
# Install the module unit template and the agent daemon.
# Usage: infra/systemd/install-systemd.sh [/usr/lib/edutren/edutren-agent]
# Prerequisite: the `edutren` system user already exists (created by `edutren-server install`).
set -euo pipefail

bin="${1:-/usr/lib/edutren/edutren-agent}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"

if [ ! -x "$bin" ]; then
    echo "Biner agen tidak ada: $bin" >&2
    echo "Salin hasil 'cargo build --release -p edutren-agent' lebih dulu." >&2
    exit 1
fi
if ! id -u edutren >/dev/null 2>&1; then
    echo "Pengguna sistem 'edutren' belum ada; jalankan 'edutren-server install'." >&2
    exit 1
fi
if [ ! -f /etc/edutren/agent.env ]; then
    echo "/etc/edutren/agent.env belum ada (isi EDUTREN_PUBLISHER_KEY dan EDUTREN_GATEWAY_UID)." >&2
    exit 1
fi

install -d -m 0755 /usr/lib/edutren/modules
install -d -m 0750 -o edutren -g edutren /etc/edutren/credentials
install -d -m 0750 -o edutren -g edutren /var/lib/edutren/packages
install -m 0644 "$here/edutren-module@.service" /etc/systemd/system/edutren-module@.service
install -m 0644 "$here/edutren-agent.service" /etc/systemd/system/edutren-agent.service

systemctl daemon-reload
systemctl enable --now edutren-agent.service
systemctl restart edutren.service

echo "Template edutren-module@ dan agen terpasang."
echo "Paket modul diletakkan di /var/lib/edutren/packages/<versi>/index.json (+ .sig) dan artefaknya."
echo "Repositori sumber: $root/dist/modules"
