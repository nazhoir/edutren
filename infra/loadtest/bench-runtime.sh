#!/usr/bin/env bash
#: Edutren runtime benchmark.
# Measures RSS, DB connections, start time, and latency for one runtime variant.
# Run on the target Linux host (Ubuntu 24.04 / Debian 13) as root:
#   infra/loadtest/bench-runtime.sh embedded
#   infra/loadtest/bench-runtime.sh units
#   infra/loadtest/bench-runtime.sh unit-group UNIT=edutren-module@keuangan.service,edutren-module@akademik.service
#   infra/loadtest/bench-runtime.sh container CONTAINER=edutren
# Output: infra/loadtest/bench-<variant>.json (+ .k6.json when k6 is installed).
set -euo pipefail

VARIANT=${1:-embedded}
shift || true
BASE_URL=${BASE_URL:-http://127.0.0.1:8080}
UNIT=${UNIT:-edutren-module@keuangan.service}
CONTAINER=${CONTAINER:-edutren}
READY_TIMEOUT_S=${READY_TIMEOUT_S:-120}
OUT=${OUT:-infra/loadtest/bench-${VARIANT}.json}
GATEWAY_UNIT=${GATEWAY_UNIT:-edutren.service}
# The systemd and psql commands can be swapped: rootless measurement uses
# `SYSTEMCTL="systemctl --user"` and `PSQL="podman exec -i edutren-db psql -U edutren"`
# (a host without the postgresql-client package). Default: system units/psql.
SC=(${SYSTEMCTL:-systemctl})
PSQL_ARGS=(${PSQL:-psql})

for kv in "$@"; do
  case "$kv" in
    UNIT=*) UNIT=${kv#UNIT=} ;;
    CONTAINER=*) CONTAINER=${kv#CONTAINER=} ;;
    *) echo "argumen tidak dikenal: $kv" >&2; exit 2 ;;
  esac
done

if [[ -z ${DATABASE_URL:-} ]]; then
  echo "DATABASE_URL wajib diisi (dipakai hanya untuk menghitung koneksi)." >&2
  exit 2
fi

unit_cgroup() { "${SC[@]}" show -p ControlGroup --value "$1"; }

# RSS of all processes in the unit's cgroup (cgroup v2).
unit_rss_mib() {
  local cg pids
  cg=$(unit_cgroup "$1")
  pids=$(cat "/sys/fs/cgroup${cg}/cgroup.procs" 2>/dev/null || true)
  [[ -z $pids ]] && { echo 0; return; }
  # shellcheck disable=SC2086
  ps -o rss= -p $(echo "$pids" | tr '\n' ' ') | awk '{s+=$1} END {print int(s/1024)}'
}

container_pid() { podman inspect --format '{{.State.Pid}}' "$CONTAINER"; }

case "$VARIANT" in
  embedded)
    TARGETS=("unit:$GATEWAY_UNIT")
    ;;
  units)
    mapfile -t module_units < <("${SC[@]}" list-units --type=service --state=running 'edutren-module@*.service' --no-legend | awk '{print $1}')
    TARGETS=("unit:$GATEWAY_UNIT" "${module_units[@]/#/unit:}")
    ;;
  unit-group)
    # UNIT may hold several combined units separated by commas; all of them must
    # be summed so RSS is not undercounted.
    IFS=',' read -r -a GROUP_UNITS <<< "$UNIT"
    TARGETS=("unit:$GATEWAY_UNIT")
    for group_unit in "${GROUP_UNITS[@]}"; do
      TARGETS+=("unit:$group_unit")
    done
    ;;
  container)
    TARGETS=("container:$CONTAINER")
    ;;
  *)
    echo "varian tidak dikenal: $VARIANT (embedded|units|unit-group|container)" >&2
    exit 2
    ;;
esac

restart_all() {
  for t in "${TARGETS[@]}"; do
    case "$t" in
      unit:*) "${SC[@]}" restart "${t#unit:}" ;;
      container:*) podman restart "${t#container:}" >/dev/null ;;
    esac
  done
}

# Startup time: from the restart command until /health/ready answers 200.
start_ms=0
start_s=$(date +%s%3N)
restart_all
for _ in $(seq 1 $((READY_TIMEOUT_S * 10))); do
  if curl -fsS -o /dev/null --max-time 2 "$BASE_URL/health/ready"; then
    start_ms=$(( $(date +%s%3N) - start_s ))
    break
  fi
  sleep 0.1
done
if [[ $start_ms -eq 0 ]]; then
  echo "gateway tidak siap dalam ${READY_TIMEOUT_S}s" >&2
  exit 1
fi

sleep 10  # let the DB pool and the job scheduler settle before measuring

rss=0
for t in "${TARGETS[@]}"; do
  case "$t" in
    unit:*) rss=$(( rss + $(unit_rss_mib "${t#unit:}") )) ;;
    container:*) rss=$(( rss + $(ps -o rss= -p "$(container_pid)" | awk '{print int($1/1024)}') )) ;;
  esac
done

db_conns=$("${PSQL_ARGS[@]}" "$DATABASE_URL" -tAc \
  "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND usename LIKE 'edutren%'")

k6_out=""
p95="null"
if command -v k6 >/dev/null 2>&1; then
  k6_out="${OUT%.json}.k6.json"
  BASE_URL="$BASE_URL" k6 run --summary-export "$k6_out" infra/loadtest/k6-smoke.js >/dev/null
  p95=$(python3 -c "import json,sys;d=json.load(open(sys.argv[1]))['metrics']['http_req_duration']['p(95)'];print(round(d,1))" "$k6_out")
fi

cat > "$OUT" <<JSON
{
  "variant": "$VARIANT",
  "measured_at": "$(date -Is)",
  "targets": [$(printf '%s\n' "${TARGETS[@]}" | sed 's/.*/"&"/' | paste -sd, -)],
  "startup_ms": $start_ms,
  "rss_mib": $rss,
  "db_connections": $db_conns,
  "http_p95_ms": $p95,
  "kernel": "$(uname -r)",
  "distro": "$(source /etc/os-release && echo "$PRETTY_NAME")",
  "systemd": "$("${SC[@]}" --version | head -1)",
  "podman": "$(podman --version 2>/dev/null || echo 'tidak ada')",
  "k6_summary": "${k6_out:-tidak ada}"
}
JSON
cat "$OUT"
