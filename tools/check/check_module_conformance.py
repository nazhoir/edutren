#!/usr/bin/env python3
"""Daftar periksa konformansi modul.

Mengotomasi butir dokumen 09 bagian 8 yang dapat diukur statis: manifest
(lengkap, mutakhir, sesuai kode), izin + guard tulis + audit, RLS/FORCE tiap
tabel modul, uang tanpa pecahan, privasi FK lintas modul, dan UI.

Laporan: `docs/modules/conformance.md` + `tools/analysis/out/module_conformance.json`.
Ambang lulus: semua modul hijau; CI menjalankannya sebagai gerbang sebelum paket
diterbitkan.

Pemakaian:
    python tools/check/check_module_conformance.py            # laporan + gerbang
    python tools/check/check_module_conformance.py --json     # short numbers
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

from jsonschema import Draft202012Validator

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ANALYSIS = REPO / "tools" / "analysis"
GEN = REPO / "tools" / "gen"
OUT = ANALYSIS / "out"
SPECS = REPO / "docs" / "system-analysis" / "specs"
REPORT_MD = REPO / "docs" / "modules" / "conformance.md"

sys.path[:0] = [str(HERE), str(ANALYSIS), str(GEN), str(REPO / "tools" / "check")]
import db_lint  # noqa: E402
import gen_module_manifests as gen  # noqa: E402
import gen_module_openapi as openapi  # noqa: E402

CHECKS = [
    ("manifest", "Manifest ada dan lolos skema v1"),
    ("sync", "Manifest sama dengan hasil bangkitan kode"),
    ("table_parity", "data.tables sama dengan tabel milik modul di migrasi"),
    ("permission", "Setiap guard rute punya izin di manifest"),
    ("write_guard", "Setiap endpoint tulis ber-guard"),
    ("write_audit", "Setiap endpoint tulis teraudit gateway"),
    ("openapi", "OpenAPI modul sesuai manifest (api_prefix + permissions)"),
    ("rls", "Setiap tabel ber-tenant punya ENABLE + FORCE RLS"),
    ("money", "Tidak ada kolom uang pecahan"),
    ("fk_privacy", "FK lintas modul hanya ke tabel public/core"),
    ("ui", "Modul punya konfigurasi UI generik"),
]


def load_facts() -> dict:
    path = OUT / "module_facts.json"
    if not path.exists():
        gen.module_facts.main()
    return json.loads(path.read_text(encoding="utf-8"))["modules"]


def manifest_path(module: str, facts: dict) -> Path:
    return gen.crate_dir(module, facts) / f"{module}.module.json"


def check_module(module: str, facts: dict, context: dict) -> dict[str, list[str]]:
    problems: dict[str, list[str]] = {key: [] for key, _ in CHECKS}
    path = manifest_path(module, facts)
    manifest = None
    if not path.exists():
        problems["manifest"].append(f"{path.relative_to(REPO)} tidak ada")
        return problems
    manifest = json.loads(path.read_text(encoding="utf-8"))
    for error in context["schema"].iter_errors(manifest):
        problems["manifest"].append(f"{'/'.join(map(str, error.path))}: {error.message}")
    expected = gen.manifest_of(module, facts)
    if manifest != expected:
        problems["sync"].append("jalankan gen_module_manifests.py")

    declared = {t["name"] for t in manifest.get("data", {}).get("tables", [])}
    owned = {t["name"] for t in facts["tables"]}
    for missing in sorted(owned - declared):
        problems["table_parity"].append(f"tabel {missing} tidak dideklarasikan")
    for extra in sorted(declared - owned):
        problems["table_parity"].append(f"tabel {extra} bukan milik modul")

    permissions = {p["key"] for p in manifest.get("permissions", [])}
    for route in facts["routes"]:
        guard = route.get("guard") or {}
        for permission in guard.get("permissions") or []:
            action = gen.ACTION[permission][0]
            key = f"{module}.{action}"
            if key not in permissions:
                problems["permission"].append(f"{route['method']} {route['path']} → {key}")
        if (guard.get("roles") or guard.get("step_role") or guard.get("mode")) and (
            f"{module}.role_access" not in permissions
        ):
            problems["permission"].append(f"{route['method']} {route['path']} → role_access")
        if route["path"].startswith("/portal/") and f"{module}.portal" not in permissions:
            problems["permission"].append(f"{route['method']} {route['path']} → portal")
        if route["method"] != "GET":
            # `/public/*` routes really have no guard (signature verification, sites)
            # and are recorded as public surface in GUIDELINE §5.
            if route["path"].startswith("/public/"):
                continue
            if not (guard.get("permissions") or guard.get("roles") or guard.get("step_role")):
                problems["write_guard"].append(f"{route['method']} {route['path']}")
            expected_audit = context["audit"].get(
                f"{route['method']} {route['path']}"
            ) or context["audit"].get(f"{route['method']} {route['path']}/")
            if not expected_audit or not expected_audit.get("audit"):
                problems["write_audit"].append(f"{route['method']} {route['path']}")

    for table in sorted(owned):
        if table in context["rls_missing"] or table in context["rls_no_force"]:
            problems["rls"].append(table)
    for entry in context["money_float"]:
        if entry.split(":")[0] in owned:
            problems["money"].append(entry)

    spec_path = openapi.out_path(module)
    if not spec_path.exists():
        problems["openapi"].append("api/*.openapi.json tidak ada")
    else:
        document = json.loads(spec_path.read_text(encoding="utf-8"))
        if document != openapi.spec(module):
            problems["openapi"].append("jalankan gen_module_openapi.py")
        declared_prefix = manifest["runtime"]["api_prefix"]
        if document["info"]["title"] != f"{facts['name']} API":
            problems["openapi"].append("judul tidak sesuai nama modul")
        if not declared_prefix:
            problems["openapi"].append("runtime.api_prefix kosong")
        for path, item in document["paths"].items():
            if not path.startswith("/api/v1/"):
                problems["openapi"].append(f"{path} di luar /api/v1")
            for method, operation in item.items():
                key = operation.get("x-edutren-permission")
                if key is None:
                    continue
                if not key.startswith(module + "."):
                    problems["openapi"].append(f"{method.upper()} {path} → {key}")
                if key not in permissions:
                    problems["openapi"].append(
                        f"{method.upper()} {path} memakai izin {key} yang tidak ada di manifest"
                    )

    public_by_module = context["public_tables"]
    for relation in facts["relations"]:
        if not relation["cross_module"]:
            continue
        target = gen.module_facts.code_of_owner(relation["to_module"])
        if relation["to"] not in public_by_module.get(target, set()):
            problems["fk_privacy"].append(
                f"{relation['from']} -> {relation['to']} ({target} tidak mem-publish tabel)"
            )

    if not facts.get("web_config"):
        problems["ui"].append("tidak ada konfigurasi tampilan generik")
    return problems


def main(argv: list[str]) -> int:
    facts_by_module = load_facts()
    openapi.FACTS = facts_by_module
    schema = Draft202012Validator(
        json.loads((SPECS / "module-manifest.schema.json").read_text(encoding="utf-8"))
    )
    now = db_lint.facts()
    context = {
        "schema": schema,
        "audit": json.loads(
            (HERE / "endpoint_guards.json").read_text(encoding="utf-8")
        ),
        "rls_missing": set(now["rls_missing"]),
        "rls_no_force": set(now["rls_no_force"]),
        "money_float": set(now["money_float"]),
        "cross_fks": set(now["cross_fks"]),
        "public_tables": {},
    }
    for module, facts in facts_by_module.items():
        path = manifest_path(module, facts)
        if path.exists():
            manifest = json.loads(path.read_text(encoding="utf-8"))
            context["public_tables"][module] = {
                t for t in manifest.get("data", {}).get("public_tables", [])
            }

    report = {
        module: check_module(module, facts, context)
        for module, facts in sorted(facts_by_module.items())
    }
    failed = {m: p for m, p in report.items() if any(p.values())}

    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "module_conformance.json").write_text(
        json.dumps(report, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    write_markdown(report, failed, facts_by_module)

    if "--json" in argv:
        print(json.dumps({m: sum(len(v) for v in p.values()) for m, p in report.items()}))
    print(f"modul: {len(report)}; lulus: {len(report) - len(failed)}; gagal: {len(failed)}")
    for module, problems in failed.items():
        total = sum(len(v) for v in problems.values())
        detail = "; ".join(f"{k}={len(v)}" for k, v in problems.items() if v)
        print(f"  GAGAL {module}: {total} temuan ({detail})")
        if module in failed and problems:
            for key, items in problems.items():
                for item in items[:3]:
                    print(f"      {key}: {item}")
    print(f"laporan: {REPORT_MD.relative_to(REPO)}")
    return 1 if failed else 0


def write_markdown(report: dict, failed: dict, facts_by_module: dict) -> None:
    lines = [
        "# Konformansi Modul",
        "",
        "Dibangkitkan `python tools/check/check_module_conformance.py`. "
        "Jangan sunting manual. Modul yang gagal tidak boleh diterbitkan ke katalog.",
        "",
        f"Ringkasan: **{len(report) - len(failed)}/{len(report)} modul lulus**.",
        "",
        "| Modul | Tabel | Rute | " + " | ".join(key for key, _ in CHECKS) + " |",
        "|---|---|---|" + "---|" * len(CHECKS),
    ]
    for module, problems in report.items():
        facts = facts_by_module[module]
        cells = [
            "OK" if not problems[key] else f"{len(problems[key])} temuan"
            for key, _ in CHECKS
        ]
        lines.append(
            f"| [{module}](./{module}.md) | {len(facts['tables'])} | {len(facts['routes'])} | "
            + " | ".join(cells)
            + " |"
        )
    lines += ["", "## Butir Pemeriksaan", ""]
    lines += [f"- `{key}` — {label}" for key, label in CHECKS]
    REPORT_MD.write_text("\n".join(lines) + "\n", encoding="utf-8")


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
