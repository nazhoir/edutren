#!/usr/bin/env bash
# Menandatangani image container (Docker/Podman) dengan kunci Ed25519 penandatanganan rilis,
# skema yang sama dengan paket .pmod (sign_release.sh). Memakai cosign.
#
# Skrip ini TIDAK membuat, menyimpan, atau mencetak kunci privat. Kunci dibuat dan disimpan
# offline oleh pemegang kunci (lihat docs/07-deployment/kunci-penandatanganan-offline.md).
#
# Aturan:
#   - Image hanya boleh dirujuk lewat digest (REPO@sha256:...). Tanda tangan pada tag bisa
#     dipindahkan oleh pihak yang bisa menulis registry, jadi tag ditolak.
#   - Kunci privat harus format cosign terenkripsi (ECDSA P-256, dibuat 'cosign generate-key-pair'),
#     di luar repo, dengan izin maksimal 600. Paket .pmod tetap memakai Ed25519 (sign_release.sh).
#   - Passphrase kunci (bila ada) diambil cosign dari COSIGN_PASSWORD; skrip tidak mencetaknya.
#   - Tanda tangan disimpan di registry sebagai referrer cosign. Tidak ada upload ke Rekor
#     (--tlog-upload=false), karena instalasi produksi tidak selalu punya akses internet.
#
# Pemakaian:
#   sign_image.sh sign   --key KUNCI.pem  REPO@sha256:DIGEST
#   sign_image.sh verify --pubkey KUNCI_PUB.pem  REPO@sha256:DIGEST
#   sign_image.sh pubkey --key KUNCI.pem        (cetak kunci publik PEM ke stdout)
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
  # cosign hanya membaca format kunciannya sendiri (ECDSA P-256, terenkripsi). PKCS#8 Ed25519
  # ditolak cosign ("unsupported pem type"), jadi format dicek di sini agar pesannya jelas.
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

# Registry HTTP hanya untuk uji lokal. Produksi wajib TLS (flag default cosign).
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
