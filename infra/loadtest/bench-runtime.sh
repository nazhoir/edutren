#!/usr/bin/env bash
# T-294 (WP-4.1): benchmark runtime Edutren.
# Mengukur RSS, koneksi DB, waktu mulai, dan latensi untuk satu varian runtime.
# Jalankan di host Linux target (Ubuntu 24.04 / Debian 13) sebagai root:
#   infra/loadtest/bench-runtime.sh embedded
#   infra/loadtest/bench-runtime.sh units
#   infra/loadtest/bench-runtime.sh unit-group UNIT=edutren-module@keuangan.service
#   infra/loadtest/bench-runtime.sh container CONTAINER=edutren
# Hasil: infra/loadtest/bench-<varian>.json (+ .k6.json bila k6 terpasang).
set -euo pipefail

VARIANT=${1:-embedded}
shift || true
BASE_URL=${BASE_URL:-http://127.0.0.1:8080}
UNIT=${UNIT:-edutren-module@keuangan.service}
CONTAINER=${CONTAINER:-edutren}
READY_TIMEOUT_S=${READY_TIMEOUT_S:-120}
OUT=${OUT:-infra/loadtest/bench-${VARIANT}.json}
GATEWAY_UNIT=${GATEWAY_UNIT:-edutren.service}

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

unit_cgroup() { systemctl show -p ControlGroup --value "$1"; }

# RSS seluruh proses dalam cgroup unit (cgroup v2).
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
    mapfile -t module_units < <(systemctl list-units --type=service --state=running 'edutren-module@*.service' --no-legend | awk '{print $1}')
    TARGETS=("unit:$GATEWAY_UNIT" "${module_units[@]/#/unit:}")
    ;;
  unit-group)
    TARGETS=("unit:$GATEWAY_UNIT" "unit:$UNIT")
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
      unit:*) systemctl restart "${t#unit:}" ;;
      container:*) podman restart "${t#container:}" >/dev/null ;;
    esac
  done
}

# Waktu mulai: dari perintah restart sampai /health/ready menjawab 200.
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

sleep 10  # biarkan pool DB dan job scheduler tenang sebelum diukur

rss=0
for t in "${TARGETS[@]}"; do
  case "$t" in
    unit:*) rss=$(( rss + $(unit_rss_mib "${t#unit:}") )) ;;
    container:*) rss=$(( rss + $(ps -o rss= -p "$(container_pid)" | awk '{print int($1/1024)}') )) ;;
  esac
done

db_conns=$(psql "$DATABASE_URL" -tAc \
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
  "targets": $(printf '%s\n' "${TARGETS[@]}" | sed 's/.*/"&"/' | paste -sd, -),
  "startup_ms": $start_ms,
  "rss_mib": $rss,
  "db_connections": $db_conns,
  "http_p95_ms": $p95,
  "kernel": "$(uname -r)",
  "distro": "$(source /etc/os-release && echo "$PRETTY_NAME")",
  "systemd": "$(systemctl --version | head -1)",
  "podman": "$(podman --version 2>/dev/null || echo 'tidak ada')",
  "k6_summary": "${k6_out:-tidak ada}"
}
JSON
cat "$OUT"
