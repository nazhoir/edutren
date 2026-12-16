#!/usr/bin/env python3
"""Generator migrasi modul dari manifest (T-204).

Membuat DDL dasar satu tabel modul sesuai standar dokumen 10 bagian 7: kolom
tenant `scope_type/scope_id`, `ENABLE` + `FORCE ROW LEVEL SECURITY`, kebijakan
`postren_scope_allowed`, dan indeks keyset `(scope_type, scope_id, created_at, id)`.
Kolom uang tidak dibangkitkan (wajib `*_minor BIGINT` buatan manusia) dan tidak
ada tabel modul lain yang disentuh.

Pemakaian:
    python tools/modules/gen_module_migration.py <modul>            # SQL ke stdout
    python tools/modules/gen_module_migration.py <modul> --out f.sql
    python tools/modules/gen_module_migration.py --self-test
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
CRATES = REPO / "backend" / "crates" / "modules"
FORBIDDEN = ("DOUBLE PRECISION", "FLOAT8", "FLOAT4", "REAL")


def manifest_of(module: str) -> dict:
    for path in CRATES.glob(f"*/{module}.module.json"):
        return json.loads(path.read_text(encoding="utf-8"))
    raise SystemExit(f"manifest modul '{module}' tidak ditemukan")


def table_sql(table: str) -> str:
    policy = f"tenant_isolation_{table}"
    return f"""CREATE TABLE IF NOT EXISTS {table} (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    scope_type  VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION','INSTITUTION')),
    scope_id    UUID NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE {table} ENABLE ROW LEVEL SECURITY;
ALTER TABLE {table} FORCE ROW LEVEL SECURITY;
CREATE POLICY {policy} ON {table}
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE INDEX IF NOT EXISTS {table}_scope_keyset_idx
    ON {table} (scope_type, scope_id, created_at, id);
"""


def generate(manifest: dict, tables: list[str]) -> str:
    header = (
        f"-- Migrasi modul {manifest['id']} versi {manifest['version']} "
        f"(dibangkitkan dari manifest; T-204).\n"
        "-- Kolom uang: tambahkan *_minor BIGINT + currency CHAR(3) bila perlu.\n"
        "-- Hanya menyentuh tabel milik modul ini.\n\n"
    )
    body = "\n".join(table_sql(table) for table in tables)
    return header + body


def self_test() -> int:
    module, tables = "academic", ["edu_example_child", "edu_example_parent"]
    sql = generate(manifest_of(module), tables)
    for table in tables:
        assert f"CREATE TABLE IF NOT EXISTS {table}" in sql, table
        assert f"ALTER TABLE {table} ENABLE ROW LEVEL SECURITY;" in sql, table
        assert f"ALTER TABLE {table} FORCE ROW LEVEL SECURITY;" in sql, table
        assert f"CREATE POLICY tenant_isolation_{table} ON {table}" in sql, table
        assert "postren_scope_allowed(scope_type, scope_id)" in sql, table
        assert f"ON {table} (scope_type, scope_id, created_at, id);" in sql, table
        assert "scope_type  VARCHAR(20) NOT NULL" in sql, table
    for word in FORBIDDEN:
        assert word not in sql, f"kolom pecahan terlarang: {word}"
    assert "DOUBLE" not in sql.upper()
    print(f"self-test OK: {len(tables)} tabel contoh, {len(sql.splitlines())} baris SQL")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv or not argv:
        return self_test()
    module = argv[0]
    manifest = manifest_of(module)
    tables = [table["name"] for table in manifest["data"]["tables"]]
    sql = generate(manifest, tables)
    if "--out" in argv:
        out = Path(argv[argv.index("--out") + 1])
        out.write_text(sql, encoding="utf-8")
        print(f"{len(tables)} tabel -> {out}")
    else:
        sys.stdout.write(sql)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
