#!/usr/bin/env bash
# User-scoped systemd units for measuring without root.
#
#   infra/loadtest/user-units.sh install          # write the units + port drop-ins
#   infra/loadtest/user-units.sh up embedded      # one unit holding all modules
#   infra/loadtest/user-units.sh up units         # gateway + 35 units per module
#   infra/loadtest/user-units.sh up group         # gateway + 2 combined units
#   infra/loadtest/user-units.sh down             # stop all edutren units
#   infra/loadtest/user-units.sh status
#
# Then measure with user-scoped systemd:
#   SYSTEMCTL="systemctl --user" PSQL="podman exec -i edutren-db psql -U edutren" \
#     infra/loadtest/bench-runtime.sh embedded
#
# Report honesty note: the cgroups live under `user@<uid>.service`, not
# `system.slice`. RSS/startup figures can differ slightly from system units, and
# the units die when the login session ends (without `enable-linger`, which needs root).
set -euo pipefail

REPO=$(cd "$(dirname "$0")/../.." && pwd)
BIN_DIR=${EDUTREN_BENCH_BIN:-$HOME/.local/share/edutren/bin}
DATA_DIR=${EDUTREN_BENCH_DATA:-$HOME/.local/share/edutren}
ENV_FILE=${EDUTREN_BENCH_ENV:-$HOME/.config/edutren/base.env}
# The module env file = base.env without APP_PORT/APP_HOST/EDUTREN_MODULES.
# systemd: values from EnvironmentFile OVERRIDE Environment=, so a per-unit APP_PORT
# only applies when the key is not in the env file.
MODULE_ENV=${EDUTREN_BENCH_MODULE_ENV:-$HOME/.config/edutren/module.env}
UNIT_DIR=$HOME/.config/systemd/user
PORT_BASE=${EDUTREN_MODULE_PORT_BASE:-8100}

# Two groups: finance (9 modules) and the rest. The split follows the domain,
# not the trust tier — `trust_tier` validation for combining does not exist yet
# (see docs/system-analysis/11-module-runtime-analysis.md).
GROUP_FINANCE="mod-accounting,mod-invoicing,mod-journal,mod-wallet,mod-pos,mod-inventory,mod-expenses,mod-payroll,mod-assets"
GROUP_REST="mod-academic,mod-appraisals,mod-approvals,mod-attendance,mod-boarding,mod-courses,mod-cbt,mod-counseling,mod-elearning,mod-employees,mod-higher-ed,mod-id-cards,mod-industry,mod-letters,mod-library,mod-pddikti,mod-qa,mod-recruitment,mod-repository,mod-sign,mod-student-affairs,mod-students,mod-teaching-modules,mod-time-off,mod-website,mod-federation"
FINANCE_PORT=${FINANCE_PORT:-8140}
REST_PORT=${REST_PORT:-8141}

systemctl --user show-environment >/dev/null 2>&1 || {
  echo "systemd --user tidak tersedia pada sesi ini" >&2
  exit 1
}

gateway_env() {
  # $1 = EDUTREN_MODULES, $2 = nodes (optional), $3 = unit name
  local modules=$1 nodes=$2 name=$3
  cat > "$UNIT_DIR/$name.service" <<EOF
[Unit]
Description=Edutren gateway ($modules)
After=network.target

[Service]
Type=simple
WorkingDirectory=$DATA_DIR
EnvironmentFile=$ENV_FILE
Environment=EDUTREN_MODULES=$modules
Environment=APP_HOST=127.0.0.1
Environment=APP_PORT=8080
Environment=EDUTREN_NO_DOTENV=1
$( [[ -n $nodes ]] && echo "Environment=EDUTREN_MODULE_NODES=$nodes" )
ExecStart=$BIN_DIR/edutren-server
# After a reboot the gateway can start before PostgreSQL; retry until the pool is up.
Restart=always
RestartSec=5
StartLimitIntervalSec=0
KillMode=control-group
TimeoutStopSec=20
NoNewPrivileges=yes
PrivateTmp=yes

[Install]
WantedBy=default.target
EOF
}

module_unit() {
  # $1 = instance name, $2 = service list, $3 = port
  mkdir -p "$UNIT_DIR/edutren-module@$1.service.d"
  cat > "$UNIT_DIR/edutren-module@$1.service.d/bench.conf" <<EOF
[Service]
Environment=EDUTREN_MODULE_SERVICES=$2
Environment=APP_PORT=$3
Environment=APP_HOST=127.0.0.1
Environment=EDUTREN_NO_DOTENV=1
Environment=DATABASE_MAX_CONNECTIONS=4
EOF
}

install_units() {
  mkdir -p "$UNIT_DIR"
  gateway_env embedded "" edutren
  gateway_env sidecar "$(nodes_for units)" edutren-gw-units
  gateway_env sidecar "$(nodes_for group)" edutren-gw-group

  grep -vE "^(APP_PORT|APP_HOST|EDUTREN_MODULES)=" "$ENV_FILE" > "$MODULE_ENV"
  chmod 600 "$MODULE_ENV"

  cat > "$UNIT_DIR/edutren-module@.service" <<EOF
[Unit]
Description=Edutren modul %i
After=network.target

[Service]
Type=simple
WorkingDirectory=$DATA_DIR
EnvironmentFile=$MODULE_ENV
ExecStart=$BIN_DIR/edutren-module-unit
Restart=no
KillMode=control-group
TimeoutStopSec=15
NoNewPrivileges=yes
PrivateTmp=yes

[Install]
WantedBy=default.target
EOF

  # One unit per service, port from `core_module_ports` (fallback base offset).
  while read -r service port; do
    [[ -z $service ]] && continue
    module_unit "${service#mod-}" "$service" "${port:-$PORT_BASE}"
  done < <(service_ports)

  module_unit keuangan "$GROUP_FINANCE" "$FINANCE_PORT"
  module_unit akademik "$GROUP_REST" "$REST_PORT"
  systemctl --user daemon-reload
  echo "unit terpasang di $UNIT_DIR (port: $PORT_BASE+ ; grup $FINANCE_PORT/$REST_PORT)"
}

service_ports() {
  if command -v psql >/dev/null 2>&1 && [[ -n ${DATABASE_URL:-} ]]; then
    psql "$DATABASE_URL" -tA -F ' ' -c "SELECT service, port FROM core_module_ports ORDER BY port"
    return
  fi
  # No psql on the host: read through the dev container.
  podman exec -i edutren-db psql -U edutren -d edutren_dev -tA -F ' ' \
    -c "SELECT service, port FROM core_module_ports ORDER BY port" 2>/dev/null || true
}

nodes_for() {
  # Service -> base URL map. `units`: one port per service; `group`: one
  # port for all group members (combined unit port mapping does not exist
  # in the gateway yet, so it is done by hand here).
  local mode=$1 service port out=""
  if [[ $mode == units ]]; then
    while read -r service port; do
      [[ -z $service ]] && continue
      out+="${out:+,}$service=http://127.0.0.1:${port:-$PORT_BASE}"
    done < <(service_ports)
  else
    local member
    for member in ${GROUP_FINANCE//,/ }; do
      out+="${out:+,}$member=http://127.0.0.1:$FINANCE_PORT"
    done
    for member in ${GROUP_REST//,/ }; do
      out+="${out:+,}$member=http://127.0.0.1:$REST_PORT"
    done
  fi
  printf '%s' "$out"
}

module_instances() {
  local mode=$1 service
  if [[ $mode == units ]]; then
    while read -r service _; do
      [[ -z $service ]] && continue
      printf 'edutren-module@%s.service\n' "${service#mod-}"
    done < <(service_ports)
  else
    printf 'edutren-module@keuangan.service\nedutren-module@akademik.service\n'
  fi
}

# Only benchmark units are stopped. The glob `edutren*` once also killed
# the demo's `edutren-web.service` and `edutren-tunnel.service`.
stop_all() {
  mapfile -t units < <(systemctl --user list-units --all --no-legend \
    'edutren.service' 'edutren-gw-*.service' 'edutren-module@*.service' | awk '{print $1}')
  [[ ${#units[@]} -eq 0 ]] || systemctl --user stop "${units[@]}" 2>/dev/null || true
  echo "unit benchmark dihentikan"
}

case "${1:-}" in
  install) install_units ;;
  up)
    mode=${2:-embedded}
    stop_all >/dev/null
    case "$mode" in
      embedded) systemctl --user start edutren.service ;;
      units) systemctl --user start edutren-gw-units.service; mapfile -t m < <(module_instances units); systemctl --user start "${m[@]}" ;;
      group) systemctl --user start edutren-gw-group.service edutren-module@keuangan.service edutren-module@akademik.service ;;
      *) echo "mode tidak dikenal: $mode (embedded|units|group)" >&2; exit 2 ;;
    esac
    echo "mode $mode dinyalakan"
    ;;
  down) stop_all ;;
  status)
    systemctl --user list-units --all --no-legend 'edutren*' | awk '{print $1, $3, $4}' | sort
    ;;
  *) sed -n '2,18p' "$0"; exit 2 ;;
esac
