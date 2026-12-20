#!/usr/bin/env python3
"""Validasi manifest modul dan grup Edutren.

Pemakaian:  python validate_manifests.py [direktori]   (bawaan: ./examples)
Butuh paket `jsonschema` (pip install jsonschema).

Pemeriksaan:
  1. Skema JSON (module-manifest.schema.json / module-group.schema.json)
  2. Semantik: id sesuai nama berkas, kunci izin/event berawalan id modul, tabel unik,
     izin menu/halaman terdaftar, requires tidak sekaligus recommends, modul sidecar
     punya biner, anggota grup unik.
Keluar dengan kode 1 bila ada galat. Peringatan tidak menggagalkan.
"""
import json
import sys
from pathlib import Path

from jsonschema import Draft202012Validator

HERE = Path(__file__).parent
target = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "examples"
mod_schema = Draft202012Validator(json.loads((HERE / "module-manifest.schema.json").read_text(encoding="utf-8")))
grp_schema = Draft202012Validator(json.loads((HERE / "module-group.schema.json").read_text(encoding="utf-8")))

errors, warnings = [], []


def err(f, msg):
    errors.append(f"{f.name}: {msg}")


def warn(f, msg):
    warnings.append(f"{f.name}: {msg}")


def check_module(f, m):
    if f.name.split(".")[0] != m["id"]:
        err(f, f"id '{m['id']}' tidak sama dengan awalan nama berkas")
    perms = {p["key"] for p in m.get("permissions", [])}
    for p in perms:
        if not p.startswith(m["id"] + "."):
            err(f, f"izin '{p}' harus berawalan '{m['id']}.'")
    for ev in m.get("contracts", {}).get("events_published", []):
        if not ev["name"].startswith(m["id"] + "."):
            err(f, f"event '{ev['name']}' harus berawalan '{m['id']}.'")
    names = [t["name"] for t in m["data"]["tables"]]
    host = m["data"].get("host_module")
    if m["kind"] == "domain" and not names and not host:
        err(f, "modul domain tanpa tabel data")
    if host:
        # Faset: tabelnya milik modul induk, dan induk itu wajib menjadi prasyarat.
        requires = {d["module"] for d in m.get("dependencies", {}).get("requires", [])}
        if host not in requires:
            err(f, f"faset '{m['id']}' harus mewajibkan modul induk '{host}'")
        if names:
            err(f, "faset tidak boleh mencantumkan tabel; tabelnya milik modul induk")
    if len(names) != len(set(names)):
        err(f, "nama tabel tidak unik")
    for t in m["data"].get("public_tables", []) + m["data"]["uninstall"].get("protected_tables", []):
        if t not in names:
            err(f, f"tabel '{t}' tidak dideklarasikan di data.tables")
    web = m.get("ui", {}).get("web", {})
    for item in web.get("menu", []) + web.get("pages", []):
        perm = item.get("permission")
        if perm and perm not in perms:
            err(f, f"izin UI '{perm}' tidak ada di permissions")
    for scr in m.get("ui", {}).get("mobile", {}).get("screens", []):
        perm = scr.get("permission")
        if perm and perm not in perms:
            err(f, f"izin layar mobile '{perm}' tidak ada di permissions")
        native = set(scr.get("requires_native", []))
        declared = set(m["ui"]["mobile"].get("requires_native", []))
        if native - declared:
            err(f, f"layar '{scr['id']}' membutuhkan native {sorted(native - declared)} yang tidak diumumkan di ui.mobile.requires_native")
    deps = m.get("dependencies", {})
    req = {d["module"] for d in deps.get("requires", [])}
    rec = {d["module"] for d in deps.get("recommends", [])}
    if req & rec:
        err(f, f"modul ada di requires dan recommends: {sorted(req & rec)}")
    if m["id"] in req | rec:
        err(f, "modul bergantung pada dirinya sendiri")
    if m["runtime"]["model"] == "sidecar":
        for t in m["runtime"]["binary"]["targets"]:
            if set(t["sha256"]) == {"0"}:
                warn(f, "sha256 biner masih placeholder (nol)")
    rt = m["runtime"]
    if rt.get("data_access") == "api_only" and m["data"]["tenant_column"] == "scope" and m["data"].get("tables"):
        warn(f, "data_access=api_only: tabel di data.tables dikelola gateway/SDK, bukan oleh modul langsung")
    if m["trust_tier"] == 2 and m.get("sharing"):
        err(f, "modul tingkat 2 tidak boleh mendeklarasikan dataset berbagi (sharing)")
    if rt.get("isolation") == "container" and not rt.get("image"):
        err(f, "isolation=container memerlukan runtime.image (referensi image bersematan digest)")
    if rt.get("image") and "@sha256:" not in rt["image"]["reference"]:
        err(f, "runtime.image.reference harus disematkan dengan digest (@sha256:...)")
    if rt.get("model") == "sidecar" and rt["resources"].get("db_connections", 4) > 10:
        warn(f, "db_connections > 10 untuk sidecar; pertimbangkan unit runtime gabungan")
    if m["kind"] == "domain" and "scope" != m["data"]["tenant_column"]:
        warn(f, "modul domain tanpa tenant_column=scope; pastikan data memang global")
    if any(t["pii"] == "sensitive" for t in m["data"]["tables"]) and m["data"]["uninstall"].get("default_policy") == "purge":
        warn(f, "tabel sensitif dengan kebijakan default purge; disarankan archive")


def check_group(f, g):
    mods = [x["module"] for x in g["members"]]
    if len(mods) != len(set(mods)):
        err(f, "anggota grup tidak unik")
    if not any(x["role"] == "required" for x in g["members"]):
        warn(f, "grup tanpa anggota required")


for f in sorted(target.rglob("*.json")):
    data = json.loads(f.read_text(encoding="utf-8"))
    if f.name.endswith(".module.json"):
        validator, kind = mod_schema, "module"
    elif f.name.endswith(".group.json"):
        validator, kind = grp_schema, "group"
    else:
        continue
    problems = sorted(validator.iter_errors(data), key=lambda e: list(e.path))
    for p in problems:
        loc = "/".join(str(x) for x in p.path) or "(root)"
        err(f, f"skema: {loc}: {p.message}")
    if not problems:
        (check_module if kind == "module" else check_group)(f, data)
    print(f"{'OK  ' if not any(e.startswith(f.name) for e in errors) else 'FAIL'} {f.name}")

for w in warnings:
    print("PERINGATAN", w)
for e in errors:
    print("GALAT", e)
sys.exit(1 if errors else 0)
