#!/usr/bin/env bash
# Signs container images (Docker/Podman) with the release signing Ed25519 key,
# the same scheme as .pmod packages (sign_release.sh). Uses cosign.
#
# This script does NOT create, store, or print private keys. Keys are created and stored
# offline by the key holder (see docs/07-deployment/kunci-penandatanganan-offline.md).
#
# Rules:
#   - Images may only be referenced by digest (REPO@sha256:...). A signature on a tag can
#     be moved by anyone who can write to the registry, so tags are rejected.
#   - The private key must be in encrypted cosign format (ECDSA P-256, made by 'cosign generate-key-pair'),
#     outside the repo, with permissions of at most 600. .pmod packages still use Ed25519 (sign_release.sh).
#   - The key passphrase (if any) is taken by cosign from COSIGN_PASSWORD; the script does not print it.
#   - Signatures are stored in the registry as cosign referrers. There is no upload to Rekor
#     (--tlog-upload=false), because production installations do not always have internet access.
#
# Usage:
#   sign_image.sh sign   --key KEY.pem  REPO@sha256:DIGEST
#   sign_image.sh verify --pubkey KEY_PUB.pem  REPO@sha256:DIGEST
#   sign_image.sh pubkey --key KEY.pem        (print the PEM public key to stdout)
set -euo pipefail

die() {
  echo "sign_image: $*" >&2
  exit 1
}

usage() {
  sed -n '2,19p' "$0" | sed 's/^# \{0,1\}//'
  exit 2
}

[[ $# -ge 1 ]] || usage
MODE="$1"
shift

KEY=""
PUBKEY=""
TARGET=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --key) KEY="${2:-}"; shift 2 ;;
    --pubkey) PUBKEY="${2:-}"; shift 2 ;;
    -h|--help) usage ;;
    *)
      [[ -z "$TARGET" ]] || die "hanya satu image target yang diterima: '$1'"
      TARGET="$1"
      shift
      ;;
  esac
done

command -v cosign >/dev/null || die "cosign tidak ditemukan di PATH"

check_private_key() {
  local key="$1"
  [[ -n "$key" ]] || die "--key wajib diisi"
  [[ -f "$key" ]] || die "berkas kunci tidak ditemukan"
  local real root mode_bits
  real="$(realpath "$key")"
  root="$(cd "$(dirname "$0")/../.." && pwd)"
  case "$real" in
    "$root"/*) die "kunci privat berada di dalam repo; pindahkan ke media offline" ;;
  esac
  mode_bits="$(stat -c %a "$real")"
  if (( 0$mode_bits & 077 )); then
    die "izin berkas kunci terlalu longgar ($mode_bits); gunakan chmod 600"
  fi
  # cosign only reads its own key format (ECDSA P-256, encrypted). Ed25519 PKCS#8
  # is rejected by cosign ("unsupported pem type"), so the format is checked here so the message is clear.
  if ! grep -q "BEGIN ENCRYPTED SIGSTORE PRIVATE KEY" "$real"; then
    die "bukan kunci cosign terenkripsi; buat dengan 'cosign generate-key-pair' di mesin offline"
  fi
  KEY_REAL="$real"
}

case "$MODE" in
  sign)
    check_private_key "$KEY"
    ;;
  verify)
    [[ -n "$PUBKEY" ]] || die "--pubkey wajib diisi untuk mode verify"
    [[ -f "$PUBKEY" ]] || die "berkas kunci publik tidak ditemukan"
    ;;
  pubkey)
    check_private_key "$KEY"
    cosign public-key --key "$KEY_REAL"
    exit 0
    ;;
  *) usage ;;
esac

[[ -n "$TARGET" ]] || die "image target wajib diisi (REPO@sha256:DIGEST)"
[[ "$TARGET" =~ @sha256:[0-9a-f]{64}$ ]] \
  || die "image harus dirujuk lewat digest (REPO@sha256:<64 hex>), bukan tag"

# An HTTP registry is only for local tests. Production requires TLS (cosign's default flag).
EXTRA=()
if [[ "${SIGN_IMAGE_INSECURE_REGISTRY:-0}" == "1" ]]; then
  EXTRA=(--allow-insecure-registry)
fi

case "$MODE" in
  sign)
    cosign sign "${EXTRA[@]}" --key "$KEY_REAL" --tlog-upload=false --yes "$TARGET"
    echo "sign_image: image ditandatangani: $TARGET" >&2
    ;;
  verify)
    cosign verify "${EXTRA[@]}" --key "$PUBKEY" --insecure-ignore-tlog=true "$TARGET" >/dev/null
    echo "sign_image: tanda tangan valid: $TARGET" >&2
    ;;
esac
