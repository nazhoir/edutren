#!/usr/bin/env bash
# Web SvelteKit (adapter-node) rootless untuk demo/tunnel di host tanpa Bun/Node.
#
#   infra/dev-web.sh build     # salin sumber ke ext4, bun install + build di container
#   infra/dev-web.sh check     # salin sumber, lalu bun run check-types + bun run test
#   infra/dev-web.sh audit     # salin sumber, lalu bun audit (gagal bila ada advisori tinggi/kritis)
#   infra/dev-web.sh up        # jalankan build/ dengan node:22-alpine (host network)
#   infra/dev-web.sh down      # hentikan container
#   infra/dev-web.sh status    # status + cek HTTP
#
# Sumber dibangun di $EDUTREN_WEB_DIR (default ~/.local/share/edutren/web) karena
# `node_modules` di mount NTFS lambat dan symlink workspace bermasalah. Repo tidak
# diisi artefak build.
#
# Env yang dipakai saat `up`:
#   EDUTREN_WEB_PORT   default 3096
#   EDUTREN_WEB_ORIGIN default http://127.0.0.1:3096 (isi https://<host> di balik tunnel)
#   EDUTREN_API_PORT   default 8080; web memproksi /api/* ke 127.0.0.1:$EDUTREN_API_PORT
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
src="$repo/frontend"
# `ORIGIN` ikut ditanam ke unit saat `up`, jadi salah nilai membuat login gagal
# dengan `CSRF_ORIGIN_MISMATCH` di balik tunnel. Nilai publik disimpan di sini
# supaya `up` tanpa variabel tidak diam-diam kembali ke 127.0.0.1.
web_env="${EDUTREN_WEB_ENV:-$HOME/.config/edutren/web.env}"
if [ -f "$web_env" ]; then
    set -a
    # shellcheck disable=SC1090
    . "$web_env"
    set +a
fi
dir="${EDUTREN_WEB_DIR:-$HOME/.local/share/edutren/web}"
port="${EDUTREN_WEB_PORT:-3096}"
origin="${EDUTREN_WEB_ORIGIN:-http://127.0.0.1:$port}"
api_port="${EDUTREN_API_PORT:-8080}"
name=edutren-web
bun_image="${BUN_IMAGE:-docker.io/oven/bun:1}"
node_image="${NODE_IMAGE:-docker.io/library/node:22-bookworm-slim}"

podman_bun() {
    podman run --rm --userns=keep-id -u "$(id -u):$(id -g)" -e HOME=/tmp \
        -v "$dir:$dir" -w "$dir" "$bun_image" "$@"
}

sync_source() {
    command -v podman >/dev/null || { echo "podman tidak ada" >&2; exit 1; }
    command -v rsync >/dev/null || { echo "rsync tidak ada" >&2; exit 1; }
    mkdir -p "$dir"
    # Salinan dicerminkan (--delete) agar berkas yang sudah dihapus di repo tidak ikut
    # ter-build; node_modules dan artefak build dibiarkan supaya install berikutnya murah.
    rsync -a --delete \
        --exclude=node_modules --exclude=.svelte-kit --exclude=build --exclude=.turbo \
        "$src/" "$dir/"
    echo "sumber   : $src -> $dir"
    if [ ! -d "$dir/node_modules" ]; then
        podman_bun bun install
    else
        podman_bun bun install --frozen-lockfile >/dev/null || podman_bun bun install
    fi
}

build() {
    sync_source
    podman_bun bunx turbo run build --filter=web
    echo "build    : $dir/apps/web/build"
}

check() {
    sync_source
    podman_bun bun run check-types
    # Sebagian uji web membaca berkas repo di luar frontend/ (ROLE_GRANTS Rust,
    # manifest modul, generator) lewat path relatif `../backend` dan `../tools`;
    # keduanya dipasang hanya-baca di lokasi yang sama relatif terhadap salinan.
    local parent
    parent="$(dirname "$dir")"
    podman run --rm --userns=keep-id -u "$(id -u):$(id -g)" -e HOME=/tmp \
        -v "$dir:$dir" -v "$repo/backend:$parent/backend:ro" -v "$repo/tools:$parent/tools:ro" \
        -w "$dir" "$bun_image" bun run test
}

# F1.09: advisori tinggi/kritis menggagalkan; rendah/sedang dicetak sebagai catatan.
audit() {
    sync_source
    podman_bun bun audit --audit-level=high
}

# `--replace`: bila container lama tertinggal (mis. `--rm` gagal dibersihkan
# karena podman dihentikan systemd di tengah jalan), nama tidak lagi bentrok dan
# unit tidak terjebak restart-loop "name is already in use".
run_args=(
    run --rm --replace --name "$name" --network=host
    -e PORT="$port" -e HOST=127.0.0.1
    -e ORIGIN="$origin"
    -e NODE_ENV=production
    -e "PUBLIC_API_BASE_URL_INTERNAL=http://127.0.0.1:$api_port/api/v1"
    -v "$dir:/app:ro" -w /app/apps/web
    "$node_image" node build/index.js
)

# Container ad-hoc pernah berhenti sendiri (`Exited (0)`) sehingga tunnel
# memberi 502. Unit systemd pengguna dengan `Restart=always` membuatnya hidup
# kembali tanpa root.
up() {
    [ -f "$dir/apps/web/build/index.js" ] || { echo "belum dibangun: jalankan '$0 build'" >&2; exit 1; }
    podman rm -f "$name" >/dev/null 2>&1 || true
    if command -v systemctl >/dev/null && systemctl --user show-environment >/dev/null 2>&1; then
        local unit_dir="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
        mkdir -p "$unit_dir"
        cat > "$unit_dir/$name.service" <<UNIT
[Unit]
Description=Edutren web (adapter-node, ORIGIN $origin)
After=network-online.target

[Service]
Type=simple
Restart=always
RestartSec=5
ExecStartPre=-$(command -v podman) rm -f $name
ExecStart=$(command -v podman) ${run_args[*]}
ExecStopPost=-$(command -v podman) rm -f $name

[Install]
WantedBy=default.target
UNIT
        systemctl --user daemon-reload
        systemctl --user enable --now "$name.service"
        echo "web      : unit $name.service aktif — http://127.0.0.1:$port (ORIGIN $origin, API 127.0.0.1:$api_port)"
        return
    fi
    podman "${run_args[@]}" >/dev/null
    echo "web      : http://127.0.0.1:$port (ORIGIN $origin, API 127.0.0.1:$api_port)"
}

case "${1:-}" in
    build) build ;;
    check) check ;;
    audit) audit ;;
    up) up ;;
    down)
        if command -v systemctl >/dev/null && systemctl --user show-environment >/dev/null 2>&1; then
            systemctl --user disable --now "$name.service" >/dev/null 2>&1 || true
        fi
        podman rm -f "$name" >/dev/null 2>&1 || true
        echo "web dihentikan"
        ;;
    status)
        if command -v systemctl >/dev/null; then
            systemctl --user is-active "$name.service" 2>/dev/null | sed "s/^/unit $name.service: /"
        fi
        podman ps --filter "name=$name" --format '{{.Names}} {{.Status}}' ; true
        curl -s -o /dev/null -w "GET / -> %{http_code}\n" "http://127.0.0.1:$port/" || true
        curl -s -o /dev/null -w "GET /login -> %{http_code}\n" "http://127.0.0.1:$port/login" || true
        ;;
    *)
        echo "pakai: $0 {build|check|audit|up|down|status}" >&2
        exit 2
        ;;
esac
