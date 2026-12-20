#!/usr/bin/env bash
# Unit systemd lingkup pengguna untuk gateway Edutren di host dev (tanpa root).
#
#   infra/dev-gateway-unit.sh install   # tulis unit + enable + restart
#   infra/dev-gateway-unit.sh restart
#   infra/dev-gateway-unit.sh status
#
# Env dibaca dari ~/.config/edutren/base.env (ditulis/ diselaraskan oleh
# infra/dev-env-write.sh) supaya kredensial basis data tidak disalin ulang di
# sini. `Restart=always` penting: setelah reboot gateway bisa mendahului
# PostgreSQL dan mati dengan `pool timed out` - unit tanpa restart tetap mati
# sampai ada yang menyalakannya (insiden 2026-12-17).
set -euo pipefail

REPO=$(cd "$(dirname "$0")/.." && pwd)
BIN_DIR=${EDUTREN_BIN:-$HOME/.local/share/edutren/bin}
DATA_DIR=${EDUTREN_DATA:-$HOME/.local/share/edutren}
ENV_FILE=${EDUTREN_ENV_FILE:-$HOME/.config/edutren/base.env}
UNIT_DIR=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user

install_unit() {
    mkdir -p "$UNIT_DIR" "$DATA_DIR"
    # PostgreSQL di container mendengarkan port host 5434, tetapi `After=` hanya
    # mengurutkan start, bukan kesiapan. Tanpa penantian ini gateway keluar dengan
    # `pool timed out` dan baru hidup setelah beberapa kali restart (insiden reboot
    # 2026-12-17: 10 restart ± 50 detik). Skrip ini menunggu port terbuka; sisa
    # kegagalan tetap ditangani `Restart=always`.
    cat > "$DATA_DIR/wait-for-db.sh" <<'WAIT'
#!/bin/bash
# Tunggu PostgreSQL dev (port host 5434) menerima koneksi; batas 60 detik.
for _ in $(seq 1 60); do
    if (exec 3<>/dev/tcp/127.0.0.1/5434) 2>/dev/null; then
        exec 3>&- 2>/dev/null || true
        exit 0
    fi
    sleep 1
done
echo "PostgreSQL 127.0.0.1:5434 belum siap setelah 60 detik" >&2
exit 1
WAIT
    chmod +x "$DATA_DIR/wait-for-db.sh"
    cat > "$UNIT_DIR/edutren.service" <<UNIT
[Unit]
Description=Edutren gateway (embedded)
After=network.target edutren-db.service
Wants=edutren-db.service

[Service]
Type=simple
WorkingDirectory=$DATA_DIR
EnvironmentFile=$ENV_FILE
Environment=EDUTREN_MODULES=embedded
Environment=APP_HOST=127.0.0.1
Environment=APP_PORT=8080
Environment=EDUTREN_NO_DOTENV=1
# F1.06: berkas privat (KTP, KK, ijazah) di luar aset web, hanya milik pengguna ini.
Environment=EDUTREN_PRIVATE_STORAGE_DIR=$DATA_DIR/private
ExecStartPre=$DATA_DIR/wait-for-db.sh
ExecStart=$BIN_DIR/edutren-server
# Setelah reboot gateway bisa mendahului PostgreSQL; ulangi sampai pool hidup.
Restart=always
RestartSec=5
StartLimitIntervalSec=0
KillMode=control-group
TimeoutStopSec=20
NoNewPrivileges=yes
PrivateTmp=yes

[Install]
WantedBy=default.target
UNIT
    systemctl --user daemon-reload
    systemctl --user enable edutren.service >/dev/null
    printf 'unit: %s/edutren.service (enabled)\n' "$UNIT_DIR"
}

status() {
    systemctl --user is-active edutren.service || true
    curl -s -o /dev/null -w 'health/ready %{http_code}\n' --max-time 3 \
        http://127.0.0.1:8080/health/ready || true
}

case "${1:-install}" in
    install)
        install_unit
        systemctl --user restart edutren.service
        for _ in $(seq 1 45); do
            curl -fsS -o /dev/null --max-time 2 http://127.0.0.1:8080/health/ready && break
            sleep 1
        done
        status
        ;;
    restart)
        systemctl --user restart edutren.service
        for _ in $(seq 1 45); do
            curl -fsS -o /dev/null --max-time 2 http://127.0.0.1:8080/health/ready && break
            sleep 1
        done
        status
        ;;
    status)
        status
        ;;
    *)
        echo "pakai: $0 [install|restart|status]" >&2
        exit 1
        ;;
esac
