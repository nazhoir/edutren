#!/usr/bin/env python3
"""OpenAPI per modul + gabungan untuk gateway (T-202).

Kontrak dari kode (bukan anotasi `utoipa`): setiap rute modul di
`module_facts.json` menjadi operasi dengan `x-postren-module` dan
`x-postren-permission` (kunci izin manifest). Hasilnya dipakai tiga hal:

  * `backend/crates/modules/<crate>/api/<id>.openapi.json` — kontrak di paket;
  * `backend/crates/postren-core/src/module_openapi_paths.json` — bahan
    penggabungan runtime `/api/docs/openapi.json` (hanya modul terpasang);
  * uji konformansi: setiap operasi wajib memakai izin yang dideklarasikan.

Pemakaian:
    python tools/analysis/gen_module_openapi.py           # tulis berkas
    python tools/analysis/gen_module_openapi.py --check   # gagal bila basi
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
MERGED = REPO / "backend" / "crates" / "postren-core" / "src" / "module_openapi_paths.json"

sys.path.insert(0, str(HERE))
import gen_module_manifests as gen  # noqa: E402


def permission_key(module: str, route: dict) -> str | None:
    guard = route.get("guard") or {}
    for permission in guard.get("permissions") or []:
        action = gen.ACTION[permission][0]
        return f"{module}.{action}"
    if route["path"].startswith("/portal/"):
        return f"{module}.portal"
    if route["path"].startswith("/public/"):
        return None
    return f"{module}.role_access"


def operation(module: str, route: dict) -> dict:
    permission = permission_key(module, route)
    status = "204" if route["method"] == "DELETE" else "200"
    operation = {
        "operationId": f"{route['method'].lower()}_{module}_{route['handler']}",
        "summary": route["handler"].replace("_", " "),
        "tags": [module],
        "x-postren-module": module,
        "responses": {
            status: {"description": "OK"},
            "400": {"description": "Permintaan tidak sah (MODUL_ALASAN)."},
            "401": {"description": "Token tidak ada/kedaluwarsa."},
            "403": {"description": "Izin atau modul tidak aktif (MODUL_ALASAN)."},
        },
    }
    if permission:
        operation["x-postren-permission"] = permission
    if not route["path"].startswith("/public/"):
        operation["security"] = [{"bearer_auth": []}]
    return operation


def module_paths(module: str) -> dict[str, dict]:
    facts = FACTS[module]
    paths: dict[str, dict] = {}
    for route in facts["routes"]:
        full = f"/api/v1{route['path']}"
        paths.setdefault(full, {})[route["method"].lower()] = operation(module, route)
    return dict(sorted(paths.items()))


def spec(module: str) -> dict:
    return {
        "openapi": "3.1.0",
        "info": {
            "title": f"{FACTS[module]['name']} API",
            "version": "0.1.0",
            "description": FACTS[module]["summary"],
        },
        "servers": [{"url": "/api/v1"}],
        "components": {
            "securitySchemes": {
                "bearer_auth": {"type": "http", "scheme": "bearer", "bearerFormat": "JWT"}
            }
        },
        "tags": [{"name": module, "description": FACTS[module]["summary"]}],
        "paths": module_paths(module),
        "x-postren-manifest": {"id": module, "version": "0.1.0"},
    }


def out_path(module: str) -> Path:
    crate = gen.crate_dir(module, FACTS[module])
    return crate / "api" / f"{module}.openapi.json"


def main(argv: list[str]) -> int:
    global FACTS
    if not (HERE / "out" / "module_facts.json").exists():
        gen.module_facts.main()
    FACTS = json.loads((HERE / "out" / "module_facts.json").read_text(encoding="utf-8"))[
        "modules"
    ]
    check = "--check" in argv
    stale: list[Path] = []
    merged: dict[str, dict] = {}
    for module in sorted(FACTS):
        document = spec(module)
        text = json.dumps(document, indent=2, ensure_ascii=False) + "\n"
        path = out_path(module)
        current = path.read_text(encoding="utf-8") if path.exists() else None
        if current != text:
            stale.append(path)
            if not check:
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(text, encoding="utf-8")
        merged[module] = {
            "prefix": FACTS[module]["prefixes"][0].lstrip("/"),
            "paths": document["paths"],
        }

    merged_text = json.dumps({"modules": merged}, indent=1, ensure_ascii=False) + "\n"
    current = MERGED.read_text(encoding="utf-8") if MERGED.exists() else None
    merged_stale = current != merged_text
    if merged_stale:
        stale.append(MERGED)
        if not check:
            MERGED.write_text(merged_text, encoding="utf-8")

    print(
        f"openapi: {len(merged)} modul; operasi: "
        f"{sum(len(v['paths']) for v in merged.values())} path; basi: {len(stale)}"
    )
    if check and stale:
        for path in stale:
            print(f"  BASI {path.relative_to(REPO)}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
