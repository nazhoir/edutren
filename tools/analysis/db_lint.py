#!/usr/bin/env python3
"""Lint modularitas database + gerbang daftar hutang beku.

Pemakaian:
  python tools/analysis/db_lint.py            # periksa terhadap db_debt.json (CI)
  python tools/analysis/db_lint.py --write    # tulis ulang daftar beku (hanya setelah ditinjau)

Pemeriksaan (T-226):
  1. Tabel tanpa pemilik (prefiks tak dikenal) di migrasi.
  2. Tabel ber-tenant (`scope_type`/`scope_id`) tanpa RLS, dan tabel ber-RLS tanpa FORCE.
  3. FK lintas modul di luar daftar hutang.
  4. SQL lintas modul baru di crate `mod-*` di luar daftar hutang.
  5. Kolom uang bertipe pecahan (`DOUBLE PRECISION`/`REAL`/`FLOAT`).
  6. Migrasi baru yang membuat tabel milik lebih dari satu modul.

Daftar hutang hanya boleh berkurang: entri baru menggagalkan pemeriksaan;
entri yang hilang dilaporkan agar daftar beku diperbarui dengan `--write`.
"""
import collections
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).parent
REPO = HERE.parents[1]
sys.path.insert(0, str(HERE))
from fkscan import owner, scan  # noqa: E402

DEBT = HERE / "db_debt.json"
MODULES = REPO / "backend" / "crates" / "modules"
MONEY = re.compile(r"(amount|price|cost|salary|fee|balance|total|tarif|denda|tax|pajak|nominal|gaji|honor|subtotal|debit|kredit|credit|minor|uang)", re.I)
FLOAT = re.compile(r"\b(DOUBLE PRECISION|REAL|FLOAT8|FLOAT4|FLOAT)\b", re.I)
SCOPE = re.compile(r"\bscope_type\s+(TEXT|VARCHAR)", re.I)


def crate_owners(d: Path):
    """Modul pemilik untuk satu crate `mod-*`; beberapa crate melayani dua kode modul."""
    name = d.name[4:].replace("-", "_")
    special = {
        "qa": {"quality_assurance", "lppm"},
        "website": {"website", "blog"},
    }
    return special.get(name, {name})


def migration_facts():
    tables, fks = scan()
    enabled, forced, scoped = set(), set(), set()
    created_by = collections.defaultdict(set)
    floats = set()
    for f in sorted((REPO / "backend" / "migrations").glob("*.sql")):
        s = f.read_text(encoding="utf-8")
        for m in re.finditer(r"CREATE TABLE(?: IF NOT EXISTS)? ([a-z_0-9]+)\s*\((.*?)\n\)(?:\s*PARTITION[^;]*)?;", s, re.S):
            created_by[f.name].add(owner(m.group(1)))
            if SCOPE.search(m.group(2)):
                scoped.add(m.group(1))
            for line in m.group(2).splitlines():
                if FLOAT.search(line) and MONEY.search(line):
                    floats.add(f"{m.group(1)}: {line.strip()}")
        for m in re.finditer(r"ALTER TABLE ([a-z_0-9]+)[^;]*ENABLE ROW LEVEL SECURITY", s, re.I):
            enabled.add(m.group(1))
        for m in re.finditer(r"ALTER TABLE ([a-z_0-9]+)[^;]*FORCE ROW LEVEL SECURITY", s, re.I):
            forced.add(m.group(1))
        # FORCE diterapkan lewat loop dinamis ke semua tabel yang sudah ber-RLS.
        if "FORCE ROW LEVEL SECURITY" in s and "EXECUTE format" in s:
            forced |= enabled
        for m in re.finditer(r"FOREACH\s+table_name\s+IN\s+ARRAY\s+ARRAY\s*\[(.*?)\]", s, re.S | re.I):
            for t in re.findall(r"'([a-z_0-9]+)'", m.group(1)):
                enabled.add(t)
    return tables, fks, enabled, forced, scoped, dict(created_by), floats


def sql_facts(tables):
    cross = set()
    for crate in sorted(p for p in MODULES.iterdir() if p.is_dir()):
        mine = crate_owners(crate)
        for f in crate.rglob("*.rs"):
            s = f.read_text(encoding="utf-8")
            for m in re.finditer(r"\b(?:FROM|JOIN|INTO|UPDATE|DELETE\s+FROM)\s+([a-z_][a-z0-9_]*)", s, re.I):
                t = m.group(1)
                o = tables.get(t)
                if o and o not in mine and o != "core":
                    cross.add(f"{'/'.join(crate_owners(crate))}: {t}")
    return cross


def facts():
    tables, fks, enabled, forced, scoped, created_by, floats = migration_facts()
    cross_fk = set()
    for t, c, ref, _ in fks:
        a, b = tables.get(t, owner(t)), tables.get(ref, owner(ref))
        if a != b and b != "core":
            cross_fk.add(f"{a}->{b}: {t}.{c}")
    return {
        "unmapped_tables": sorted(t for t, o in tables.items() if o == "?"),
        "cross_fks": sorted(cross_fk),
        "cross_sql": sorted(sql_facts(tables)),
        "rls_missing": sorted(scoped - enabled),
        "rls_no_force": sorted(enabled - forced),
        "money_float": sorted(floats),
        "mixed_migrations": sorted(
            f for f, owners in created_by.items()
            if len({o for o in owners if o not in ("core", "?")}) > 1
        ),
    }


def main():
    write = "--write" in sys.argv
    now = facts()
    if write:
        DEBT.write_text(json.dumps(now, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"daftar beku ditulis: {DEBT.relative_to(REPO)}")
        totals = ", ".join(f"{k}={len(v)}" for k, v in now.items())
        print(totals)
        return 0

    frozen = json.loads(DEBT.read_text(encoding="utf-8"))
    failed = False
    for key, items in now.items():
        old = set(frozen.get(key, []))
        new = sorted(set(items) - old)
        gone = sorted(old - set(items))
        if new:
            failed = True
            print(f"GAGAL {key}: {len(new)} entri baru")
            for item in new:
                print(f"  + {item}")
        if gone:
            print(f"INFO {key}: {len(gone)} entri hilang (jalankan --write setelah ditinjau)")
            for item in gone:
                print(f"  - {item}")
    if failed:
        print("Status: GAGAL (hutang baru tidak boleh ditambahkan)")
        return 1
    print("Status: OK (tidak ada pelanggaran modularitas baru)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
