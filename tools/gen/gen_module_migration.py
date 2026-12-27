#!/usr/bin/env python3
"""Generator potongan migrasi tenancy modul.

Pemakaian:
  python tools/gen/gen_module_migration.py <module_id>            # semua tabel di manifest
  python tools/gen/gen_module_migration.py <module_id> --table <nama_tabel> [--allow-new]
  python tools/gen/gen_module_migration.py --self-test

Keluaran: potongan SQL standar dari manifest `data.tables` — kolom scope,
indeks keyset, `ENABLE`+`FORCE ROW LEVEL SECURITY`, dan kebijakan
`edutren_scope_allowed`. Potongan ini lulus `db_lint.py`; `--self-test`
membuktikannya dengan parser lint yang sama.
"""
import json
import sys
from pathlib import Path

HERE = Path(__file__).parent
REPO = HERE.parents[1]
ANALYSIS = REPO / "tools" / "analysis"
GEN = REPO / "tools" / "gen"
sys.path[:0] = [str(HERE), str(ANALYSIS), str(GEN), str(REPO / "tools" / "check")]
from db_lint import tenancy_facts  # noqa: E402

MODULES = REPO / "backend" / "crates" / "modules"


def manifests():
    for path in sorted(MODULES.glob("*/*.module.json")):
        data = json.loads(path.read_text(encoding="utf-8"))
        if "id" in data:
            yield path, data


def find_module(module_id):
    for path, data in manifests():
        if data["id"] == module_id:
            return path, data
    return None, None


def render(table, module_id):
    policy = f"tenant_isolation_{table}"
    return f"""-- Tenancy standar untuk `{table}` (modul `{module_id}`).
-- Isi kolom domain di antara kolom scope dan `created_at`.
CREATE TABLE {table} (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_{table}_scope_keyset ON {table} (scope_type, scope_id, id);

ALTER TABLE {table} ENABLE ROW LEVEL SECURITY;
ALTER TABLE {table} FORCE ROW LEVEL SECURITY;
CREATE POLICY {policy} ON {table}
    USING (edutren_scope_allowed(scope_type, scope_id));
"""


def self_test():
    probe = "zz_lint_probe"
    scoped, enabled, forced, policy = tenancy_facts([render(probe, "contoh")])
    expected = {probe}
    assert scoped == expected, scoped
    assert enabled == expected, enabled
    assert forced == expected, forced
    assert policy == expected, policy
    # Tenant tables without a policy must be detected by the lint.
    tanpa_kebijakan = render(probe, "contoh").split("CREATE POLICY")[0]
    scoped, enabled, forced, policy = tenancy_facts([tanpa_kebijakan])
    assert scoped == expected and enabled == expected and forced == expected
    assert policy == set(), policy
    print(f"self-test OK: {probe} lengkap (RLS+FORCE+kebijakan), tanpa kebijakan terdeteksi")


def main(argv):
    if "--self-test" in argv:
        self_test()
        return 0
    if not argv or argv[0].startswith("-"):
        print(__doc__)
        return 2
    module_id = argv[0]
    path, manifest = find_module(module_id)
    if manifest is None:
        print(f"GAGAL: manifest modul '{module_id}' tidak ditemukan")
        return 1
    declared = [t["name"] for t in manifest.get("data", {}).get("tables", [])]
    if "--table" not in argv:
        print("\n".join(render(table, module_id) for table in declared))
        return 0
    table_index = argv.index("--table") + 1
    if table_index >= len(argv):
        print(__doc__)
        return 2
    table = argv[table_index]
    if table not in declared and "--allow-new" not in argv:
        print(f"GAGAL: '{table}' tidak ada di data.tables {path.name}; pakai --allow-new bila memang tabel baru")
        return 1
    print(render(table, module_id))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
