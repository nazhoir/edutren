"""Bangkitkan skema data UI demo dari fakta kode.

Sumber: `tools/analysis/out/module_facts.json` (dibuat `module_facts.py`).
Keluaran: `frontend/apps/web/src/lib/shared/schema/schema.generated.ts` — daftar modul dan
tabel milik modul (kolom, tipe, wajib, default, nilai CHECK, rujukan FK) sehingga UI demo
memakai nama kolom yang sama dengan database. Jalankan dari akar repo:

    python tools/gen/gen_demo_schema.py
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
ANALYSIS = REPO / "tools" / "analysis"
GEN = REPO / "tools" / "gen"
FACTS = ANALYSIS / "out" / "module_facts.json"
OUT = REPO / "frontend" / "apps" / "web" / "src" / "lib" / "shared" / "schema" / "schema.generated.ts"


def kind_of(name: str, sql: str, enum) -> str:
    up = sql.upper()
    if enum:
        return "enum"
    if up.startswith("UUID"):
        return "uuid"
    if up.startswith(("BIGINT", "INT", "INTEGER", "SMALLINT", "SERIAL", "BIGSERIAL")):
        return "money" if name.endswith("_minor") else "int"
    if up.startswith(("NUMERIC", "DECIMAL", "REAL", "DOUBLE", "FLOAT")):
        return "decimal"
    if up.startswith("BOOL"):
        return "bool"
    if up.startswith("DATE"):
        return "date"
    if up.startswith("TIMESTAMP"):
        return "datetime"
    if up.startswith("TIME"):
        return "time"
    if up.startswith(("JSON",)):
        return "json"
    if up.startswith("BYTEA"):
        return "bytes"
    if up.endswith("[]"):
        return "json"
    return "text"


def ts(value) -> str:
    return json.dumps(value, ensure_ascii=False)


def main() -> int:
    if not FACTS.exists():
        subprocess.run([sys.executable, str(ANALYSIS / "module_facts.py")], check=True)
    facts = json.loads(FACTS.read_text(encoding="utf-8"))
    out = [
        "// Dibangkitkan oleh tools/gen/gen_demo_schema.py dari fakta kode (module_facts.json).",
        "// Jangan diedit manual; jalankan ulang skrip setelah migrasi berubah.",
        'import type { ModuleMeta, TableDef } from "../core/types";',
        "",
        "export const MODULE_META: ModuleMeta[] = [",
    ]
    tables_out = []
    for code, m in facts["modules"].items():
        meta = {
            "code": code,
            "name": m["name"],
            "summary": m.get("summary", ""),
            "category": m["category"],
            "categoryRank": m["category_rank"],
            "tier": m["tier"],
            "dependsOn": m["depends_on"],
            "roles": m.get("roles", []),
            "prefixes": m.get("prefixes", []),
            "routeCount": len(m.get("routes", [])),
            "tables": [t["name"] for t in m["tables"]],
        }
        out.append(f"\t{ts(meta)},")
        for t in m["tables"]:
            cols = []
            for name, col in t["columns"].items():
                sql = col["type"]
                enum = col.get("enum")
                c = {"name": name, "sql": sql, "kind": kind_of(name, sql, enum), "required": bool(col["not_null"]) and col["default"] is None}
                if col["not_null"]:
                    c["notNull"] = True
                if col["default"] is not None:
                    c["default"] = re.sub(r"\s+", " ", str(col["default"]))
                if col["references"]:
                    c["ref"] = col["references"]
                if enum:
                    c["enum"] = enum
                if col.get("unique"):
                    c["unique"] = True
                cols.append(c)
            tables_out.append(
                f"\t{t['name']}: {{ name: {ts(t['name'])}, module: {ts(code)}, unique: {ts(t.get('unique', []))}, columns: [\n"
                + "".join(f"\t\t{ts(c)},\n" for c in cols)
                + "\t] },"
            )
    out.append("];")
    out.append("")
    out.append("export const TABLES: Record<string, TableDef> = {")
    out.extend(tables_out)
    out.append("};")
    out.append("")
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text("\n".join(out), encoding="utf-8", newline="\n")
    print(f"ditulis: {OUT.relative_to(REPO).as_posix()} ({len(facts['modules'])} modul, {len(tables_out)} tabel)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
