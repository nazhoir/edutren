#!/usr/bin/env python3
"""Uji kontrak event dan gerbang kompatibilitas.

Diperiksa:
  1. katalog mutakhir (`gen_event_catalog.py --check`);
  2. setiap event punya skema JSON di paket penerbit dan contoh payload yang valid;
  3. perubahan skema tidak kompatibel gagal: properti wajib baru, properti hilang,
     atau tipe berubah dibanding tanda tangan beku `event_contract_frozen.json`.

Menambah properti opsional tidak menggagalkan. Setelah perubahan yang disengaja
dan disetujui, jalankan `--write` untuk memperbarui tanda tangan beku.

Pemakaian:
    python tools/check/check_event_contracts.py
    python tools/check/check_event_contracts.py --write
"""
from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

from jsonschema import Draft202012Validator

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ANALYSIS = REPO / "tools" / "analysis"
GEN = REPO / "tools" / "gen"
CATALOG = REPO / "docs" / "system-analysis" / "specs" / "events-catalog.json"
FROZEN = HERE / "event_contract_frozen.json"

sys.path[:0] = [str(HERE), str(ANALYSIS), str(GEN), str(REPO / "tools" / "check")]
import gen_module_manifests as gen  # noqa: E402


def schema_path(catalog_entry: dict) -> Path:
    """Skema berada di dalam paket penerbit."""
    facts = json.loads(
        (ANALYSIS / "out" / "module_facts.json").read_text(encoding="utf-8")
    )["modules"]
    crate = gen.crate_dir(catalog_entry["publisher"], facts[catalog_entry["publisher"]])
    return crate / catalog_entry["schema"]


def fingerprint(schema: dict) -> dict:
    properties = schema.get("properties", {})
    types = {
        name: json.dumps(spec.get("type"), sort_keys=True)
        for name, spec in sorted(properties.items())
    }
    digest = hashlib.sha256(
        json.dumps(schema, sort_keys=True).encode("utf-8")
    ).hexdigest()
    return {
        "sha256": digest,
        "required": sorted(schema.get("required", [])),
        "types": types,
    }


def compare(name: str, old: dict, new: dict) -> list[str]:
    problems = []
    added_required = set(new["required"]) - set(old["required"])
    if added_required:
        problems.append(f"{name}: properti wajib baru {sorted(added_required)}")
    for prop in sorted(set(old["types"]) - set(new["types"])):
        problems.append(f"{name}: properti hilang {prop}")
    for prop in sorted(set(old["types"]) & set(new["types"])):
        if old["types"][prop] != new["types"][prop]:
            problems.append(
                f"{name}: tipe {prop} berubah {old['types'][prop]} -> {new['types'][prop]}"
            )
    return problems


def main(argv: list[str]) -> int:
    write = "--write" in argv
    catalog = json.loads(CATALOG.read_text(encoding="utf-8"))
    frozen = (
        json.loads(FROZEN.read_text(encoding="utf-8"))
        if FROZEN.exists()
        else {"events": {}}
    )
    now = {"events": {}}
    problems: list[str] = []

    for name, entry in catalog["events"].items():
        path = schema_path(entry)
        if not path.exists():
            problems.append(f"{name}: skema {path.relative_to(REPO)} tidak ada")
            continue
        schema = json.loads(path.read_text(encoding="utf-8"))
        try:
            Draft202012Validator.check_schema(schema)
        except Exception as error:  # noqa: BLE001 - validation message as is
            problems.append(f"{name}: skema tidak valid: {error}")
            continue
        example = path.with_name(path.name.replace(".schema.json", ".example.json"))
        if not example.exists():
            problems.append(f"{name}: contoh payload {example.name} tidak ada")
        else:
            payload = json.loads(example.read_text(encoding="utf-8"))
            for error in Draft202012Validator(schema).iter_errors(payload):
                problems.append(
                    f"{name}: contoh payload melanggar skema "
                    f"{'/'.join(map(str, error.path))}: {error.message}"
                )
        now["events"][name] = fingerprint(schema)
        if name in frozen["events"]:
            problems += compare(name, frozen["events"][name], now["events"][name])

    for name in sorted(set(frozen["events"]) - set(catalog["events"])):
        problems.append(f"{name}: event dihapus dari katalog (perubahan tidak kompatibel)")

    if write:
        FROZEN.write_text(
            json.dumps(now, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
        )
        print(f"tanda tangan beku ditulis: {FROZEN.relative_to(REPO)}")

    print(f"event: {len(catalog['events'])}; masalah: {len(problems)}")
    for problem in problems:
        print(f"  GALAT {problem}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
