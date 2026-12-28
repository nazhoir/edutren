#!/usr/bin/env python3
"""Gerbang: query berbasis ID pada tabel ber-scope wajib punya predikat scope.

Tabel ber-scope adalah tabel yang punya kolom `scope_type` dan `scope_id`
(dibaca dari `backend/migrations/*.sql`). Query SELECT/UPDATE/DELETE yang
menyaring `id = $n` pada tabel seperti itu tetapi tidak menyebut `scope_type`
atau `scope_id` dianggap temuan.

Temuan yang tersisa dibekukan di `scope_debt.json` (pola sama dengan
`db_debt.json`): gerbang gagal bila jumlah per berkas bertambah. Turunkan
angka itu setiap kali query diperbaiki; jangan menaikkannya.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
BACKEND = REPO / "backend"
DEBT_FILE = Path(__file__).resolve().parent / "scope_debt.json"

SQL_RE = re.compile(r'(?is)(r#?"|r"|")([^"]{0,4000}?)"')


def scoped_tables() -> set[str]:
    tables: set[str] = set()
    for f in (BACKEND / "migrations").glob("*.sql"):
        text = f.read_text(encoding="utf-8")
        for m in re.finditer(r"CREATE TABLE (?:[a-z_0-9]+\.)?(\w+)\s*\((.*?)\n\);", text, re.S | re.I):
            name, body = m.group(1), m.group(2)
            if re.search(r"\bscope_type\b", body) and re.search(r"\bscope_id\b", body):
                tables.add(name)
    return tables


def findings(tables: set[str]) -> list[dict]:
    out: list[dict] = []
    for f in sorted((BACKEND / "crates" / "modules").rglob("*.rs")):
        text = f.read_text(encoding="utf-8")
        for m in SQL_RE.finditer(text):
            sql = m.group(2)
            if not re.search(r"\b(?:SELECT|UPDATE|DELETE)\b", sql, re.I):
                continue
            if not re.search(r"\bid\s*=\s*\$", sql, re.I):
                continue
            used = set(re.findall(r"\b(?:FROM|UPDATE|JOIN|INTO)\s+(?:\w+\.)?(\w+)", sql, re.I))
            if not (used & tables):
                continue
            if "scope_type" in sql or "scope_id" in sql:
                continue
            # Reasoned exception: a `scope-lint: allow — <reason>` comment within 3 lines
            # before the literal (e.g. cross-tenant public verification in a system transaction).
            before = text[: m.start()].split("\n")[-4:]
            if any("scope-lint: allow" in ln for ln in before):
                continue
            out.append(
                {
                    "file": str(f.relative_to(BACKEND)).replace("\\", "/"),
                    "line": text.count("\n", 0, m.start()) + 1,
                    "sql": " ".join(sql.split())[:120],
                }
            )
    return out


def load_debt() -> dict:
    if not DEBT_FILE.exists():
        return {"files": {}}
    return json.loads(DEBT_FILE.read_text(encoding="utf-8"))


def counts(rows: list[dict]) -> dict[str, int]:
    per: dict[str, int] = {}
    for row in rows:
        per[row["file"]] = per.get(row["file"], 0) + 1
    return per


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--update", action="store_true", help="tulis ulang baseline")
    args = parser.parse_args()

    tables = scoped_tables()
    rows = findings(tables)
    per = counts(rows)
    total = len(rows)

    if args.update:
        data = {
            "note": (
                "Temuan yang belum diberi predikat scope. Angka per berkas "
                "hanya boleh turun; gerbang gagal bila bertambah."
            ),
            "tables_scanned": len(tables),
            "total": total,
            "files": dict(sorted(per.items())),
            "items": rows,
        }
        DEBT_FILE.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
        print(f"baseline ditulis: {total} temuan pada {len(per)} berkas")
        return 0

    debt = load_debt()
    base = debt.get("files", {})
    regressions: list[str] = []
    for file, count in sorted(per.items()):
        allowed = base.get(file, 0)
        if count > allowed:
            regressions.append(f"{file}: {count} > {allowed}")

    print(f"tabel ber-scope: {len(tables)}")
    print(f"temuan: {total} (baseline {debt.get('total', 0)})")
    if regressions:
        print("REGRESI (tambahkan predikat scope):")
        for line in regressions:
            print(f"  {line}")
        return 1
    improved = debt.get("total", 0) - total
    if improved > 0:
        print(f"membaik {improved} temuan; jalankan --update untuk memperbarui baseline")
    print("Status: OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
