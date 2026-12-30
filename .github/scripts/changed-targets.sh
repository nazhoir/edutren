#!/usr/bin/env bash
# Decides which parts of the Edutren monorepo must be checked/built for a change.
# Reads changed file paths on stdin (one per line), or the single word ALL (used on
# release tags `v*`, manual runs, or when no diff base is available).
# Writes key=value lines suitable for $GITHUB_OUTPUT.
set -euo pipefail

full=false
backend_full=false
migrations_changed=false
frontend=false
analysis=false
supply_chain=false
declare -A pkg_set=()

select_all() {
  full=true
  backend_full=true
  migrations_changed=true
  frontend=true
  analysis=true
  supply_chain=true
}

crate_name_for() {
  local dir="$1"
  local manifest="$dir/Cargo.toml"
  [ -f "$manifest" ] || return 0
  sed -n 's/^name *= *"\([^"]*\)".*/\1/p' "$manifest" | head -n1
}

while IFS= read -r file; do
  [ -z "$file" ] && continue
  case "$file" in
    ALL | .github/workflows/ci.yml | .github/scripts/changed-targets.sh)
      select_all ;;
    backend/Cargo.toml | backend/Cargo.lock | backend/deny.toml)
      backend_full=true
      supply_chain=true ;;
    backend/migrations/*)
      backend_full=true
      migrations_changed=true ;;
    infra/postgres/*)
      backend_full=true ;;
    backend/crates/edutren-core/* | backend/crates/edutren-shared/* | backend/crates/edutren-auth/* \
    | backend/crates/edutren-licensing/* | backend/crates/edutren-modhost/* \
    | backend/crates/edutren-identity/* | backend/crates/edutren-module-gateway/* | backend/crates/edutren-api/* | backend/crates/module-host/* | backend/bins/* | backend/tests/*)
      backend_full=true
      analysis=true ;;
    backend/crates/modules/*/* | backend/services/*/*)
      # Resolve the enclosing crate so only changed module(s) get compiled/tested.
      dir=$(echo "$file" | awk -F/ '{print $1"/"$2"/"$3"/"$4}')
      if [[ "$file" == backend/services/* ]]; then
        dir=$(echo "$file" | awk -F/ '{print $1"/"$2"/"$3}')
      fi
      cname=$(crate_name_for "$dir")
      if [ -n "$cname" ]; then
        pkg_set["$cname"]=1
      else
        backend_full=true
      fi
      analysis=true ;;
    backend/*)
      backend_full=true ;;
    frontend/package.json | frontend/bun.lock | frontend/apps/*/package.json)
      frontend=true
      supply_chain=true ;;
    frontend/apps/web/src/lib/app/capabilities.ts)
      frontend=true
      analysis=true ;;
    frontend/*)
      frontend=true ;;
    tools/analysis/* | tools/gen/* | tools/check/* | tools/modules/* | docs/system-analysis/* | docs/modules/*)
      analysis=true ;;
    Makefile | infra/install/* | infra/scripts/* | infra/dev/* | tools/release/*)
      analysis=true ;;
  esac
done

backend_packages=""
fmt_packages=""
if [ "$backend_full" = false ] && [ ${#pkg_set[@]} -gt 0 ]; then
  # Sorted list for deterministic logs.
  mapfile -t sorted_pkgs < <(printf '%s\n' "${!pkg_set[@]}" | sort)
  for pkg in "${sorted_pkgs[@]}"; do
    backend_packages="${backend_packages:+$backend_packages }-p $pkg"
    fmt_packages="${fmt_packages:+$fmt_packages }-p $pkg"
  done
fi

backend_any=false
if [ "$backend_full" = true ] || [ -n "$backend_packages" ]; then
  backend_any=true
fi

echo "full=$full"
echo "backend_full=$backend_full"
echo "backend_any=$backend_any"
echo "backend_packages=$backend_packages"
echo "fmt_packages=$fmt_packages"
echo "migrations_changed=$migrations_changed"
echo "frontend=$frontend"
echo "analysis=$analysis"
echo "supply_chain=$supply_chain"
