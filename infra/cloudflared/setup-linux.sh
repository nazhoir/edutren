# Edutren Cloudflare Tunnel (Linux, without root).
#
# Run from the repo root:
#   infra/cloudflared/setup-linux.sh            # create the tunnel + DNS + the user systemd unit
#   infra/cloudflared/setup-linux.sh --dry-run  # print the plan, without calling the API
#
# Prerequisites:
#   - `cloudflared` on PATH (version 2024+).
#   - A Cloudflare API token in a file; only the key name is printed:
#       CLOUDFLARE_API_TOKEN_FILE (default ~/.config/edutren/cloudflare-token)
#     Minimum permissions: Account > Cloudflare Tunnel > Edit,
#                   Zone > DNS > Edit, Zone > Zone > Read.
#
# Result:
#   ~/.cloudflared/<tunnel-id>.json   tunnel credentials (0600)
#   ~/.cloudflared/config.yml         ingress: web :3096, the rest 404
#   ~/.config/systemd/user/edutren-tunnel.service
set -euo pipefail

hostname="${EDUTREN_TUNNEL_HOSTNAME:-edutren.raporta.web.id}"
zone_name="${EDUTREN_TUNNEL_ZONE:-raporta.web.id}"
tunnel_name="${EDUTREN_TUNNEL_NAME:-edutren}"
web_port="${EDUTREN_WEB_PORT:-3096}"
api_port="${EDUTREN_API_PORT:-8080}"
token_file="${CLOUDFLARE_API_TOKEN_FILE:-$HOME/.config/edutren/cloudflare-token}"
cf_dir="$HOME/.cloudflared"
dry_run=0
[ "${1:-}" = "--dry-run" ] && dry_run=1

die() { echo "GAGAL: $*" >&2; exit 1; }

command -v cloudflared >/dev/null || die "cloudflared tidak ada di PATH"
cf_bin="$(command -v cloudflared)"
[ -f "$token_file" ] || die "berkas token tidak ada: $token_file"
token="$(tr -d '\n\r' < "$token_file")"
[ -n "$token" ] || die "berkas token kosong: $token_file"

api() {
    local method=$1 path=$2 body=${3:-}
    if [ -n "$body" ]; then
        curl -sS -m 30 -X "$method" \
            -H "Authorization: Bearer $token" \
            -H "Content-Type: application/json" \
            --data "$body" "https://api.cloudflare.com/client/v4$path"
    else
        curl -sS -m 30 -X "$method" \
            -H "Authorization: Bearer $token" \
            -H "Content-Type: application/json" \
            "https://api.cloudflare.com/client/v4$path"
    fi
}

# `success:false` from the API is translated into the errors[0] message, not a JSON dump.
json_field() { python3 -c "import json,sys;d=json.load(sys.stdin);$1"; }

echo "zona       : $zone_name"
echo "hostname   : $hostname"
echo "tunnel     : $tunnel_name"
echo "web/API    : 127.0.0.1:$web_port (web memproksi /api/v1 ke 127.0.0.1:$api_port)"
echo "token file : $token_file"

zone_json="$(api GET "/zones?name=$zone_name")"
zone_id="$(json_field "print((d.get('result') or [{}])[0].get('id',''))" <<<"$zone_json")"
account_id="$(json_field "print((d.get('result') or [{}])[0].get('account',{}).get('id',''))" <<<"$zone_json")"
[ -n "$zone_id" ] || die "zona $zone_name tidak terlihat oleh token (butuh izin Zone:Read)"
[ -n "$account_id" ] || die "account id zona $zone_name tidak terbaca"
echo "zone_id    : $zone_id"
echo "account_id : $account_id"

if [ "$dry_run" = 1 ]; then
    echo "dry-run: berhenti sebelum membuat tunnel/DNS."
    exit 0
fi

tunnel_json="$(api GET "/accounts/$account_id/cfd_tunnel?name=$tunnel_name&is_deleted=false")"
if ! json_field "sys.exit(0 if d.get('success') else 1)" <<<"$tunnel_json"; then
    json_field "print('API menolak daftar tunnel:', (d.get('errors') or [{}])[0].get('message','?'))" <<<"$tunnel_json" >&2
    die "token belum berizin 'Account > Cloudflare Tunnel > Edit'"
fi
tunnel_id="$(json_field "print((d.get('result') or [{}])[0].get('id',''))" <<<"$tunnel_json")"

if [ -n "$tunnel_id" ]; then
    echo "tunnel ada : $tunnel_id (dipakai ulang)"
    # The connector token is only returned on creation; fetch it again through the subresource.
    token_json="$(api GET "/accounts/$account_id/cfd_tunnel/$tunnel_id/token")"
    connector="$(json_field "print((d.get('result') or ''))" <<<"$token_json")"
else
    create_json="$(api POST "/accounts/$account_id/cfd_tunnel" \
        "{\"name\":\"$tunnel_name\",\"config_src\":\"local\"}")"
    if ! json_field "sys.exit(0 if d.get('success') else 1)" <<<"$create_json"; then
        json_field "print('API menolak pembuatan tunnel:', (d.get('errors') or [{}])[0].get('message','?'))" <<<"$create_json" >&2
        die "pembuatan tunnel gagal"
    fi
    tunnel_id="$(json_field "print((d.get('result') or {}).get('id',''))" <<<"$create_json")"
    connector="$(json_field "print((d.get('result') or {}).get('token',''))" <<<"$create_json")"
    echo "tunnel baru: $tunnel_id"
fi
[ -n "$tunnel_id" ] || die "tunnel id kosong"
[ -n "$connector" ] || die "token konektor kosong; buat ulang tunnel atau pakai tunnel terkelola dashboard"

# Connector token = base64(JSON {"a":account,"t":tunnel,"s":secret}); older `cloudflared`
# versions only accept a credentials file, so write that form.
mkdir -p "$cf_dir"
chmod 700 "$cf_dir"
python3 - "$cf_dir/$tunnel_id.json" "$connector" <<'PY'
import base64, json, pathlib, sys
out, token = pathlib.Path(sys.argv[1]), sys.argv[2]
raw = json.loads(base64.b64decode(token + "=" * (-len(token) % 4)))
creds = {"AccountTag": raw["a"], "TunnelSecret": raw["s"], "TunnelID": raw["t"]}
out.write_text(json.dumps(creds) + "\n")
out.chmod(0o600)
PY
echo "kredensial : $cf_dir/$tunnel_id.json"

cat > "$cf_dir/config.yml" <<YAML
# Created by infra/cloudflared/setup-linux.sh — do not store secrets here.
tunnel: $tunnel_id
credentials-file: $cf_dir/$tunnel_id.json

ingress:
  # API documentation is served by the gateway; the web does not proxy it.
  - hostname: $hostname
    path: ^/swagger-ui
    service: http://127.0.0.1:$api_port
  - hostname: $hostname
    path: ^/api/docs/
    service: http://127.0.0.1:$api_port
  # The rest is the SvelteKit web; /api/* is forwarded to the internal API by /api/[...path].
  - hostname: $hostname
    service: http://127.0.0.1:$web_port
  - service: http_status:404
YAML
chmod 600 "$cf_dir/config.yml"
echo "config     : $cf_dir/config.yml"

# DNS: one proxied CNAME to the tunnel. Idempotent (PUT replaces the existing one).
dns_json="$(api GET "/zones/$zone_id/dns_records?name=$hostname")"
record_id="$(json_field "print((d.get('result') or [{}])[0].get('id',''))" <<<"$dns_json")"
target="$tunnel_id.cfargotunnel.com"
payload="{\"type\":\"CNAME\",\"name\":\"$hostname\",\"content\":\"$target\",\"proxied\":true}"
if [ -n "$record_id" ]; then
    api PUT "/zones/$zone_id/dns_records/$record_id" "$payload" >/dev/null
    echo "dns        : CNAME $hostname -> $target (diperbarui)"
else
    api POST "/zones/$zone_id/dns_records" "$payload" >/dev/null
    echo "dns        : CNAME $hostname -> $target (baru)"
fi

# User systemd unit: the tunnel lives without root, tied to the user's login.
unit_dir="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
mkdir -p "$unit_dir"
cat > "$unit_dir/edutren-tunnel.service" <<UNIT
[Unit]
Description=Edutren Cloudflare Tunnel ($hostname)
After=network-online.target

[Service]
Type=simple
ExecStart=$cf_bin tunnel --config %h/.cloudflared/config.yml run $tunnel_id
# cloudflared exits with code 0 when all connections drop ("no more
# connections active and exiting"), so `on-failure` would never bring it
# back; `always` is required for a long-running tunnel.
Restart=always
RestartSec=5
StartLimitIntervalSec=0

[Install]
WantedBy=default.target
UNIT

if command -v systemctl >/dev/null; then
    systemctl --user daemon-reload || true
    systemctl --user enable --now edutren-tunnel.service || {
        echo "unit ditulis tetapi gagal dijalankan; cek 'systemctl --user status edutren-tunnel'" >&2
        exit 1
    }
    echo "unit       : edutren-tunnel.service aktif (systemd --user)"
else
    echo "unit       : $unit_dir/edutren-tunnel.service (systemctl tidak ada)"
fi

echo
echo "Cek: curl -sS -o /dev/null -w '%{http_code}\\n' https://$hostname/health"
echo "     curl -sS -o /dev/null -w '%{http_code}\\n' https://$hostname/api/docs/openapi.json"
