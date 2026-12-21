#!/usr/bin/env python3
"""Pembuat dan pemverifikasi paket modul `.pmod`.

Struktur arsip mengikuti blueprint §9.1: `module.json` di akar paket, lalu
`contracts/`, `migrations/`, dan `api/` bila ada. Paket ditandatangani kunci
publisher Ed25519; `index.json` katalog juga ditandatangani.

Pemakaian:
    python tools/modules/edutren_pack.py build courses --out dist --key-file publisher.hex
    python tools/modules/edutren_pack.py index dist --key-file publisher.hex
    python tools/modules/edutren_pack.py verify dist/courses-0.1.0.pmod --public-key <hex>
    python tools/modules/edutren_pack.py self-test
"""
from __future__ import annotations

import hashlib
import json
import sys
import tempfile
import zipfile
from pathlib import Path

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.asymmetric.ed25519 import (
    Ed25519PrivateKey,
    Ed25519PublicKey,
)
from cryptography.hazmat.primitives.serialization import (
    Encoding,
    PublicFormat,
)

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
CRATES = REPO / "backend" / "crates" / "modules"
SCHEMA = REPO / "docs" / "system-analysis" / "specs" / "module-manifest.schema.json"


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def package_dir(module: str) -> Path:
    for path in CRATES.glob(f"*/{module}.module.json"):
        return path.parent
    raise SystemExit(f"manifest modul '{module}' tidak ditemukan")


def collect(module: str) -> list[tuple[str, bytes]]:
    """Isi paket: `module.json` + kontrak/migrasi/OpenAPI milik modul."""
    root = package_dir(module)
    files: list[tuple[str, bytes]] = [
        ("module.json", (root / f"{module}.module.json").read_bytes())
    ]
    for name in ("contracts", "migrations", "api"):
        directory = root / name
        if not directory.is_dir():
            continue
        for path in sorted(directory.rglob("*")):
            if path.is_file():
                files.append(
                    (f"{name}/{path.relative_to(directory)}".replace("\\", "/"), path.read_bytes())
                )
    return files


def validate_manifest(raw: bytes) -> dict:
    from jsonschema import Draft202012Validator

    manifest = json.loads(raw.decode("utf-8"))
    schema = json.loads(SCHEMA.read_text(encoding="utf-8"))
    errors = list(Draft202012Validator(schema).iter_errors(manifest))
    if errors:
        detail = "; ".join(
            f"{'/'.join(map(str, error.path))}: {error.message}" for error in errors[:5]
        )
        raise SystemExit(f"manifest tidak valid: {detail}")
    return manifest


def pack_name(manifest: dict) -> str:
    return f"{manifest['id']}-{manifest['version']}.pmod"


def build(module: str, out_dir: Path, key: Ed25519PrivateKey) -> Path:
    files = collect(module)
    manifest = validate_manifest(dict(files)["module.json"])
    out_dir.mkdir(parents=True, exist_ok=True)
    archive = out_dir / pack_name(manifest)
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as bundle:
        for name, data in files:
            info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            bundle.writestr(info, data)
    digest = sha256_hex(archive.read_bytes())
    archive.with_name(archive.name + ".sha256").write_text(f"{digest}\n", encoding="utf-8")
    signature = key.sign(bytes.fromhex(digest))
    archive.with_name(archive.name + ".sig").write_text(
        signature.hex() + "\n", encoding="utf-8"
    )
    return archive


def verify(archive: Path, public_key_hex: str) -> dict:
    """Verifikasi offline: checksum lalu tanda tangan. Gagal -> SystemExit."""
    key = Ed25519PublicKey.from_public_bytes(bytes.fromhex(public_key_hex))
    data = archive.read_bytes()
    digest = sha256_hex(data)
    checksum_file = archive.with_name(archive.name + ".sha256")
    if not checksum_file.exists():
        raise SystemExit(f"checksum {checksum_file.name} tidak ada")
    if checksum_file.read_text(encoding="utf-8").split()[0] != digest:
        raise SystemExit("checksum paket tidak cocok")
    signature_file = archive.with_name(archive.name + ".sig")
    if not signature_file.exists():
        raise SystemExit(f"tanda tangan {signature_file.name} tidak ada")
    try:
        key.verify(bytes.fromhex(signature_file.read_text().strip()), bytes.fromhex(digest))
    except InvalidSignature:
        raise SystemExit("tanda tangan paket tidak valid") from None
    with zipfile.ZipFile(archive) as bundle:
        manifest = json.loads(bundle.read("module.json").decode("utf-8"))
    validate_manifest(json.dumps(manifest).encode("utf-8"))
    if archive.name != pack_name(manifest):
        raise SystemExit("nama paket tidak sesuai id/versi manifest")
    return manifest


def build_index(dist: Path, key: Ed25519PrivateKey) -> Path:
    artifacts = []
    for archive in sorted(dist.glob("*.pmod")):
        with zipfile.ZipFile(archive) as bundle:
            manifest = json.loads(bundle.read("module.json").decode("utf-8"))
        artifacts.append(
            {
                "name": archive.name,
                "module": manifest["id"],
                "version": manifest["version"],
                "sha256": sha256_hex(archive.read_bytes()),
            }
        )
    body = {"format": 1, "publisher": "edutren", "artifacts": artifacts}
    raw = json.dumps(body, indent=2, sort_keys=True, ensure_ascii=False).encode("utf-8")
    index = dist / "index.json"
    index.write_bytes(raw)
    dist.joinpath("index.json.sig").write_text(
        key.sign(raw).hex() + "\n", encoding="utf-8"
    )
    return index


def load_key(path: Path) -> Ed25519PrivateKey:
    return Ed25519PrivateKey.from_private_bytes(bytes.fromhex(path.read_text().strip()))


def public_hex(key: Ed25519PrivateKey) -> str:
    return key.public_key().public_bytes(Encoding.Raw, PublicFormat.Raw).hex()


def self_test() -> int:
    """Paket valid lolos verifikasi; checksum/tanda tangan salah ditolak."""
    key = Ed25519PrivateKey.generate()
    other = Ed25519PrivateKey.generate()
    with tempfile.TemporaryDirectory() as tmp:
        dist = Path(tmp) / "dist"
        archive = build("courses", dist, key)
        verify(archive, public_hex(key))

        tampered = Path(tmp) / "tampered.pmod"
        data = bytearray(archive.read_bytes())
        data[-1] ^= 0xFF
        tampered.write_bytes(bytes(data))
        tampered.with_name(tampered.name + ".sha256").write_text(
            archive.with_name(archive.name + ".sha256").read_text()
        )
        tampered.with_name(tampered.name + ".sig").write_text(
            archive.with_name(archive.name + ".sig").read_text()
        )
        # the checksum changes too because the content changed
        expect_failure(lambda: verify(tampered, public_hex(key)), "checksum")

        # checksum fixed, but the signature still belongs to the old content -> rejected
        tampered.with_name(tampered.name + ".sha256").write_text(
            sha256_hex(tampered.read_bytes()) + "\n"
        )
        expect_failure(lambda: verify(tampered, public_hex(key)), "tanda tangan")

        # signed with another key -> rejected by the publisher key
        expect_failure(lambda: verify(archive, public_hex(other)), "tanda tangan")

        index = build_index(dist, key)
        raw = index.read_bytes()
        signature = bytes.fromhex(dist.joinpath("index.json.sig").read_text().strip())
        key.public_key().verify(signature, raw)
        tampered_index = raw.replace(b"0.1.0", b"0.1.1")
        expect_failure(
            lambda: key.public_key().verify(signature, tampered_index), "index"
        )
    print("self-test OK: paket valid lolos, checksum/tanda tangan salah ditolak")
    return 0


def expect_failure(action, label: str) -> None:
    try:
        action()
    except SystemExit as error:
        print(f"  ditolak ({label}): {error}")
        return
    except InvalidSignature:
        print(f"  ditolak ({label}): InvalidSignature")
        return
    raise AssertionError(f"{label} seharusnya ditolak")


def main(argv: list[str]) -> int:
    if not argv or argv[0] == "self-test":
        return self_test()
    command = argv[0]
    if command == "build":
        module = argv[1]
        out = Path(argv[argv.index("--out") + 1]) if "--out" in argv else REPO / "dist"
        key = load_key(Path(argv[argv.index("--key-file") + 1]))
        archive = build(module, out, key)
        print(f"paket: {archive} ({archive.stat().st_size} byte)")
        return 0
    if command == "index":
        dist = Path(argv[1])
        key = load_key(Path(argv[argv.index("--key-file") + 1]))
        index = build_index(dist, key)
        print(f"katalog: {index}")
        return 0
    if command == "verify":
        archive = Path(argv[1])
        public = argv[argv.index("--public-key") + 1]
        manifest = verify(archive, public)
        print(f"OK {manifest['id']} {manifest['version']}")
        return 0
    raise SystemExit(f"perintah tidak dikenal: {command}")


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
