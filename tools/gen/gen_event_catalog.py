#!/usr/bin/env python3
"""Katalog event dibangkitkan dari manifest modul.

Konvensi nama: `<modul>.<entitas>.<kejadian>.v<n>`. Penerbit dideklarasikan di
`contracts.events_published`, konsumen di `contracts.events_consumed`.

Aturan semantik yang diperiksa:
  - nama event berawalan kode penerbit;
  - konsumen `optional: false` berarti penerbit wajib ada di `requires`;
  - setiap event punya penerbit dan minimal satu konsumen.

Pemakaian:
    python tools/gen/gen_event_catalog.py           # tulis katalog
    python tools/gen/gen_event_catalog.py --check   # fails when stale
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ANALYSIS = REPO / "tools" / "analysis"
GEN = REPO / "tools" / "gen"
CATALOG = REPO / "docs" / "system-analysis" / "specs" / "events-catalog.json"
NAME = re.compile(r"^([a-z][a-z0-9_]{1,39})\.[a-z][a-z0-9_]*\.[a-z][a-z0-9_]*\.v[0-9]+$")

sys.path[:0] = [str(HERE), str(ANALYSIS), str(GEN), str(REPO / "tools" / "check")]
import gen_module_manifests as gen  # noqa: E402


def manifests() -> dict[str, dict]:
    facts_by_module = json.loads(
        (ANALYSIS / "out" / "module_facts.json").read_text(encoding="utf-8")
    )["modules"]
    return {
        module: json.loads(
            (
                gen.crate_dir(module, facts_by_module[module])
                / f"{module}.module.json"
            ).read_text(encoding="utf-8")
        )
        for module in sorted(facts_by_module)
    }


def build() -> dict:
    declared = manifests()
    events: dict[str, dict] = {}
    for module, manifest in declared.items():
        for event in manifest.get("contracts", {}).get("events_published", []):
            if not NAME.match(event["name"]):
                raise SystemExit(f"nama event tidak sesuai konvensi: {event['name']}")
            if not event["name"].startswith(module + "."):
                raise SystemExit(f"event {event['name']} bukan milik {module}")
            events[event["name"]] = {
                "publisher": module,
                "schema": event["schema"],
                "consumers": [],
            }
    for module, manifest in declared.items():
        requires = {
            dep["module"] for dep in manifest.get("dependencies", {}).get("requires", [])
        }
        for consumed in manifest.get("contracts", {}).get("events_consumed", []):
            entry = events.get(consumed["name"])
            if entry is None:
                raise SystemExit(
                    f"{module} mengonsumsi event tak dikenal {consumed['name']}"
                )
            if consumed.get("from_module") != entry["publisher"]:
                raise SystemExit(
                    f"{module}: from_module {consumed.get('from_module')} "
                    f"!= penerbit {entry['publisher']}"
                )
            optional = consumed.get("optional", True)
            if not optional and entry["publisher"] not in requires:
                raise SystemExit(
                    f"{module}: konsumen wajib {consumed['name']} tetapi "
                    f"{entry['publisher']} tidak ada di requires"
                )
            entry["consumers"].append({"module": module, "optional": optional})
    for name, entry in events.items():
        if not entry["consumers"]:
            raise SystemExit(f"event {name} tanpa konsumen")
        entry["consumers"].sort(key=lambda c: c["module"])
    return {"version": 1, "events": dict(sorted(events.items()))}


def main(argv: list[str]) -> int:
    catalog = build()
    text = json.dumps(catalog, indent=2, ensure_ascii=False) + "\n"
    current = CATALOG.read_text(encoding="utf-8") if CATALOG.exists() else None
    if "--check" in argv:
        if current != text:
            print("BASI: jalankan gen_event_catalog.py")
            return 1
        print(f"katalog event: {len(catalog['events'])} event, mutakhir")
        return 0
    if current != text:
        CATALOG.write_text(text, encoding="utf-8")
        print(f"katalog event ditulis: {CATALOG.relative_to(REPO)}")
    print(
        f"event: {len(catalog['events'])}; "
        f"konsumen: {sum(len(e['consumers']) for e in catalog['events'].values())}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
