#!/usr/bin/env bash
# Signs module packages (.pmod) and index.json with the release signing Ed25519 key.
#
# This script does NOT create, store, or print private keys. Keys are created and stored
# offline by the key holder.
#
# Formats that must match the server verification (backend/crates/edutren-core):
#   - .pmod package : Ed25519 over the raw SHA-256 digest (32 bytes) of the package file content
#   - index.json    : Ed25519 over the whole content of the index.json file
#   - the signature is written as 128-character hex to the file <file>.sig
#
# Usage:
#   sign_release.sh package --key KEY.pem --key-id ID  PACKAGE.pmod
#   sign_release.sh index   --key KEY.pem --key-id ID  index.json
#   sign_release.sh pubkey  --key KEY.pem --key-id ID  (print the EDUTREN_MODULE_ARTIFACT_KEYS entry)
set -euo pipefail

die() {
  echo "sign_release: $*" >&2
  exit 1
}

usage() {
  sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//'
  exit 2
}

[[ $# -ge 1 ]] || usage
MODE="$1"
shift

KEY=""
KEY_ID=""
TARGET=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --key) KEY="${2:-}"; shift 2 ;;
    --key-id) KEY_ID="${2:-}"; shift 2 ;;
    -h|--help) usage ;;
    *)
      [[ -z "$TARGET" ]] || die "hanya satu berkas target yang diterima: '$1'"
      TARGET="$1"
      shift
      ;;
  esac
done

[[ -n "$KEY" ]] || die "--key wajib diisi"
[[ -n "$KEY_ID" ]] || die "--key-id wajib diisi"
[[ "$KEY_ID" =~ ^[A-Za-z0-9._-]+$ ]] || die "--key-id hanya boleh huruf, angka, '.', '_' atau '-'"
case "$MODE" in
  package|index|pubkey) ;;
  *) usage ;;
esac
if [[ "$MODE" != pubkey ]]; then
  [[ -n "$TARGET" ]] || die "berkas target wajib diisi untuk mode '$MODE'"
  [[ -f "$TARGET" ]] || die "berkas tidak ditemukan: $TARGET"
fi

command -v openssl >/dev/null || die "openssl tidak ditemukan"
[[ -f "$KEY" ]] || die "berkas kunci tidak ditemukan"

# The private key must not be inside the repo.
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
KEY_REAL="$(realpath "$KEY")"
case "$KEY_REAL" in
  "$ROOT"/*) die "kunci privat berada di dalam repo; pindahkan ke media offline" ;;
esac

# Key file permissions: must not be readable or writable by the group/others.
MODE_BITS="$(stat -c %a "$KEY_REAL")"
if (( 0$MODE_BITS & 077 )); then
  die "izin berkas kunci terlalu longgar ($MODE_BITS); gunakan chmod 600"
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# The public key is derived from the private key; openssl asks for the passphrase when the key is encrypted.
openssl pkey -in "$KEY_REAL" -pubout -out "$WORK/pub.pem" 2>/dev/null \
  || die "gagal membaca kunci (bukan Ed25519 PEM atau passphrase salah)"
openssl pkey -pubin -in "$WORK/pub.pem" -noout -text 2>/dev/null | grep -q "ED25519" \
  || die "kunci bukan Ed25519"

PUB_HEX="$(openssl pkey -pubin -in "$WORK/pub.pem" -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n')"
[[ ${#PUB_HEX} -eq 64 ]] || die "gagal mengambil kunci publik"

if [[ "$MODE" == pubkey ]]; then
  echo "${KEY_ID}:${PUB_HEX}"
  exit 0
fi

case "$MODE" in
  package)
    SIG_FILE="${TARGET}.sig"
    openssl dgst -sha256 -binary -out "$WORK/msg.bin" "$TARGET"
    ;;
  index)
    SIG_FILE="${TARGET}.sig"
    cp "$TARGET" "$WORK/msg.bin"
    ;;
esac

[[ ! -e "$SIG_FILE" ]] || die "$SIG_FILE sudah ada; hapus dulu bila memang ingin menandatangani ulang"

openssl pkeyutl -sign -inkey "$KEY_REAL" -rawin -in "$WORK/msg.bin" -out "$WORK/sig.bin" 2>/dev/null \
  || die "penandatanganan gagal"

SIG_LEN="$(stat -c %s "$WORK/sig.bin")"
[[ "$SIG_LEN" -eq 64 ]] || die "panjang tanda tangan tidak 64 byte ($SIG_LEN)"

# Verify again with the public key before writing the file.
openssl pkeyutl -verify -pubin -inkey "$WORK/pub.pem" -rawin -in "$WORK/msg.bin" -sigfile "$WORK/sig.bin" >/dev/null 2>&1 \
  || die "verifikasi ulang gagal; tanda tangan tidak ditulis"

umask 022
od -An -v -tx1 "$WORK/sig.bin" | tr -d ' \n' > "$SIG_FILE"
echo >> "$SIG_FILE"

echo "ditandatangani: $TARGET -> $SIG_FILE (key_id=$KEY_ID)"
echo "kunci publik untuk EDUTREN_MODULE_ARTIFACT_KEYS: ${KEY_ID}:${PUB_HEX}"
