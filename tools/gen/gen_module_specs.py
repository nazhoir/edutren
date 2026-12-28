#!/usr/bin/env python3
"""Generator + pemeriksa spesifikasi modul `docs/modules/`.

Setiap `docs/modules/<kode>.md` terdiri dari bagian kurasi (ditulis manusia/agent)
dan **Lampiran A** di antara penanda `<!-- AUTO:BEGIN -->` dan `<!-- AUTO:END -->`
yang dibangkitkan dari `tools/analysis/out/module_facts.json` (lihat module_facts.py).

Pemakaian (dari akar repo):
  python tools/analysis/module_facts.py              # refresh the facts from code
  python tools/gen/gen_module_specs.py          # segarkan Lampiran A + indeks README
  python tools/gen/gen_module_specs.py --check  # CI gate: documents complete & in sync
  python tools/gen/gen_module_specs.py --brief invoicing   # fact summary for writers

Pemeriksaan `--check`:
  1. Setiap kode modul punya `docs/modules/<kode>.md`.
  2. Semua judul bagian wajib (1–14 + Lampiran A) ada.
  3. Lampiran A sama dengan hasil bangkitan terbaru (tidak tertinggal dari kode).
  4. Bagian kurasi menyebut setiap endpoint kode sebagai `METHOD /path`.
  5. Bagian kurasi menyebut setiap tabel milik modul.
"""
from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ANALYSIS = REPO / "tools" / "analysis"
GEN = REPO / "tools" / "gen"
FACTS = ANALYSIS / "out" / "module_facts.json"
DOCS = REPO / "docs" / "modules"
BEGIN, END = "<!-- AUTO:BEGIN -->", "<!-- AUTO:END -->"

REQUIRED_HEADINGS = [
    "## 1. Identitas",
    "## 2. Tujuan dan Ruang Lingkup",
    "## 3. Fitur",
    "## 4. Entitas dan Relasi",
    "## 5. Halaman dan UI",
    "## 6. Form dan Input",
    "## 7. Tombol dan Aksi",
    "## 8. Operasi Massal",
    "## 9. Matriks CRUD",
    "## 10. Alur Status",
    "## 11. Aturan Bisnis dan Validasi",
    "## 12. Hak Akses",
    "## 13. Integrasi, Audit, dan Notifikasi",
    "## 14. Gap dan Prioritas",
    "## Lampiran A",
]

CATEGORY_LABEL = {
    "Finance": "Keuangan",
    "Operations": "Operasional",
    "HumanResources": "SDM",
    "Governance": "Tata Kelola",
    "WebAndLearning": "Web & Pembelajaran",
    "Education": "Pendidikan",
    "HigherEducation": "Perguruan Tinggi",
}


def load_facts(refresh: bool = True):
    if refresh or not FACTS.exists():
        subprocess.run([sys.executable, str(ANALYSIS / "module_facts.py")], check=True, capture_output=True)
    return json.loads(FACTS.read_text(encoding="utf-8"))


def esc(text) -> str:
    return str(text if text is not None else "").replace("|", "\\|").replace("\n", " ")


def guard_text(g: dict, audience: str = "staff") -> str:
    if audience == "public":
        return "publik (tanpa token)"
    if audience == "unmounted":
        return "TIDAK TERPASANG di gateway (handler ada, rute tidak terdaftar)"
    parts = []
    if g.get("permissions"):
        joiner = " atau " if g.get("mode") == "any" else " + "
        parts.append(joiner.join(g["permissions"]))
    if g.get("roles"):
        parts.append("peran " + ", ".join(g["roles"]))
    if g.get("step_role"):
        parts.append("peran langkah approval")
    if g.get("superadmin"):
        parts.append("superadmin")
    if g.get("identity"):
        parts.append("identitas: " + ", ".join(g["identity"]))
    return "; ".join(parts) or "terautentikasi (tanpa izin khusus)"


def field_list(fields) -> str:
    if not fields:
        return "—"
    return ", ".join(f"`{f['name']}`{'?' if f['optional'] else ''}" for f in fields)


def render_auto(m: dict) -> str:
    out = [BEGIN, "", "> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;",
           "> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.", ""]
    roles_text = ", ".join("`%s` (%s)" % (r["code"], esc(r["label"])) for r in m["roles"]) or "—"
    out += [
        "### A.1 Ringkasan kode",
        "",
        "| Atribut | Nilai |",
        "|---|---|",
        f"| Kode | `{m['code']}` |",
        f"| Nama manifest | {esc(m['name'])} |",
        f"| Tier | {'Inti (core)' if m['tier'] == 'core' else 'Plugin'} |",
        f"| Kategori | {CATEGORY_LABEL.get(m['category'], m['category'])} (`{m['category']}`) |",
        f"| Crate | {', '.join(f'`{c}`' for c in m['crates']) or '—'} |",
        f"| Prefix API | {', '.join(f'`/api/v1{p}`' for p in m['prefixes']) or '—'} |",
        f"| Prasyarat (informasi, tidak ditegakkan) | {', '.join(f'`{d}`' for d in m['depends_on']) or '—'} |",
        f"| Peran terkait | {roles_text} |",
        f"| UI web generik `/modules/{m['code']}` | {'ya' if m['web_config'] else 'tidak'} |",
        f"| Halaman/layar lain yang memanggil API | {', '.join(f'`{r}`' for r in m['ui_references']) or '—'} |",
        f"| Jumlah endpoint / tabel | {len(m['routes'])} / {len(m['tables'])} |",
        "",
        "### A.2 Endpoint",
        "",
        "| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |",
        "|---|---|---|---|---|---|---|---|---|",
    ]
    for r in m["routes"]:
        req = r["request"] or ", ".join(f"{k}:{v}" for k, v in r["extractors"].items() if k in ("path", "multipart", "bytes")) or "—"
        resp = r["response"]
        resp_text = {"page": f"halaman `{resp['type']}`", "list": f"daftar `{resp['type']}`",
                     "optional": f"opsional `{resp['type']}`", "one": f"`{resp['type']}`"}.get(resp["shape"], esc(resp["type"]))
        audit = "domain + gateway" if r["audit"] else ("gateway" if r["audience"] in ("staff", "portal") and r["method"] != "GET" else "—")
        out.append(
            f"| {r['method']} | `{r['path']}` | `{r['handler']}` | {r['audience']} | {esc(guard_text(r['guard'], r['audience']))} | "
            f"{esc(req)} | {resp_text} | {audit} | {'wajib' if r['idempotency'] else '—'} |"
        )
    # A.3 DTO request
    out += ["", "### A.3 DTO request", ""]
    seen = set()
    for r in m["routes"]:
        if not r["request"] or r["request"] in seen:
            continue
        seen.add(r["request"])
        out.append(f"**`{r['request']}`** — dipakai `{r['method']} {r['path']}`")
        out.append("")
        if r["request_fields"]:
            out += ["| Field | Tipe Rust | Wajib | Keterangan |", "|---|---|---|---|"]
            for f in r["request_fields"]:
                out.append(f"| `{f['name']}` | `{esc(f['type'])}` | {'tidak' if f['optional'] else 'ya'} | {esc(f['doc']) or '—'} |")
        else:
            out.append("_Struktur tidak ditemukan di crate (tipe bersama atau alias)._")
        out.append("")
    if not seen:
        out += ["_Tidak ada endpoint dengan body/query terstruktur._", ""]
    # A.4 DTO response
    out += ["### A.4 DTO response", ""]
    seen = set()
    for r in m["routes"]:
        t = r["response"]["type"]
        if t in seen or not r.get("response_fields"):
            continue
        seen.add(t)
        out.append(f"- **`{t}`**: {field_list(r['response_fields'])}")
    if not seen:
        out.append("_Tidak ada DTO response terstruktur._")
    # A.5 Tables
    out += ["", "### A.5 Tabel dan kolom", ""]
    for t in m["tables"]:
        out.append(f"**`{t['name']}`** — migrasi `{t['migration']}`; RLS: {'ya' if t['rls'] else 'tidak'}"
                   + (f"; {esc(t['description'])}" if t["description"] else ""))
        out += ["", "| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |", "|---|---|---|---|---|---|"]
        for name, c in t["columns"].items():
            allowed = ", ".join(f"`{v}`" for v in c["enum"]) if c["enum"] else "—"
            ref = f"`{c['references']}`" if c["references"] else "—"
            out.append(
                f"| `{name}` | `{esc(c['type'])}` | {'ya' if c['not_null'] else 'tidak'} | "
                f"{esc(c['default']) or '—'} | {allowed} | {ref} |"
            )
        if t["unique"]:
            out.append("")
            out.append("Unik: " + "; ".join(f"`{esc(u)}`" for u in t["unique"]))
        out.append("")
    if not m["tables"]:
        out += ["_Modul tidak memiliki tabel sendiri._", ""]
    # A.6 Relasi
    out += ["### A.6 Relasi", ""]
    if m["relations"] or m["incoming_relations"]:
        out += ["| Dari | Ke | Modul tujuan | Lintas modul |", "|---|---|---|---|"]
        for rel in m["relations"]:
            out.append(f"| `{rel['from']}` | `{rel['to']}` | `{rel['to_module']}` | {'ya' if rel['cross_module'] else 'tidak'} |")
        for rel in m["incoming_relations"]:
            out.append(f"| `{rel['from']}` (modul `{rel['from_module']}`) | `{rel['to']}` | `{m['code']}` | masuk |")
    else:
        out.append("_Tidak ada FK._")
    # A.7 Error codes
    out += ["", "### A.7 Kode galat", ""]
    errs = {}
    for r in m["routes"]:
        for e in r["errors"]:
            entry = errs.setdefault(e["code"], {"rule": e["rule"], "message": e["message"], "routes": []})
            entry["routes"].append(f"{r['method']} {r['path']}")
            entry["rule"] = entry["rule"] or e["rule"]
            entry["message"] = entry["message"] or e["message"]
    if errs:
        out += ["| Kode | Aturan | Pesan | Endpoint |", "|---|---|---|---|"]
        for code, e in sorted(errs.items()):
            out.append(f"| `{code}` | {esc(e['rule']) or '—'} | {esc(e['message']) or '—'} | {esc('; '.join(sorted(set(e['routes']))))} |")
    else:
        out.append("_Tidak ada kode galat khusus._")
    # A.8 UI generik
    out += ["", "### A.8 Konfigurasi UI web generik", ""]
    cfg = m["web_config"]
    views = (cfg or {}).get("views") or []
    if views:
        out.append(f"Judul: **{esc(cfg.get('title'))}** — layar `/{m['code']}/<key>` dirender `DynamicModuleView`.")
        out += ["", "| Key | Layar | Tabel | Tampil di menu |", "|---|---|---|---|"]
        for view in views:
            out.append(
                f"| `{esc(view['key'])}` | {esc(view.get('label'))} | `{esc(view.get('table'))}` | "
                f"{'tidak (tab anak/tautan)' if view.get('hidden') else 'ya'} |"
            )
    else:
        out.append("_Belum ada konfigurasi UI generik untuk modul ini._")
    out += ["", END]
    return "\n".join(out)


def curated_part(text: str) -> str:
    if BEGIN in text and END in text:
        return text[: text.index(BEGIN)] + text[text.index(END) + len(END):]
    return text


def replace_auto(text: str, auto: str) -> str:
    if BEGIN in text and END in text:
        return text[: text.index(BEGIN)] + auto + text[text.index(END) + len(END):]
    return text.rstrip() + "\n\n## Lampiran A — Kondisi Kode (otomatis)\n\n" + auto + "\n"


INDEX_BEGIN, INDEX_END = "<!-- INDEX:BEGIN -->", "<!-- INDEX:END -->"


def render_index(facts) -> str:
    rows = [INDEX_BEGIN, "",
            "| # | Modul | Kode | Tier | Kategori | Endpoint | Tabel | UI web generik | Spesifikasi |",
            "|--:|---|---|---|---|--:|--:|---|---|"]
    for i, (code, m) in enumerate(facts["modules"].items(), 1):
        rows.append(
            f"| {i} | {esc(m['name'])} | `{code}` | {'Inti' if m['tier'] == 'core' else 'Plugin'} | "
            f"{CATEGORY_LABEL.get(m['category'], m['category'])} | {len(m['routes'])} | {len(m['tables'])} | "
            f"{'ya' if m['web_config'] else 'belum'} | [{code}.md](./{code}.md) |"
        )
    rows += ["", INDEX_END]
    return "\n".join(rows)


def refresh(facts) -> list[str]:
    changed = []
    for code, m in facts["modules"].items():
        path = DOCS / f"{code}.md"
        if not path.exists():
            continue
        text = path.read_text(encoding="utf-8")
        new = replace_auto(text, render_auto(m))
        if new != text:
            path.write_text(new, encoding="utf-8", newline="\n")
            changed.append(path.name)
    readme = DOCS / "README.md"
    if readme.exists():
        text = readme.read_text(encoding="utf-8")
        if INDEX_BEGIN in text and INDEX_END in text:
            new = text[: text.index(INDEX_BEGIN)] + render_index(facts) + text[text.index(INDEX_END) + len(INDEX_END):]
            if new != text:
                readme.write_text(new, encoding="utf-8", newline="\n")
                changed.append("README.md")
    return changed


def check(facts) -> int:
    problems = []
    for code, m in facts["modules"].items():
        path = DOCS / f"{code}.md"
        if not path.exists():
            problems.append(f"{code}: dokumen docs/modules/{code}.md belum ada")
            continue
        text = path.read_text(encoding="utf-8")
        for heading in REQUIRED_HEADINGS:
            if not re.search(rf"^{re.escape(heading)}", text, re.M):
                problems.append(f"{code}: judul wajib hilang: {heading}")
        if BEGIN not in text or END not in text:
            problems.append(f"{code}: Lampiran A otomatis tidak ada")
        elif text[text.index(BEGIN): text.index(END) + len(END)] != render_auto(m):
            problems.append(f"{code}: Lampiran A tertinggal dari kode; jalankan gen_module_specs.py")
        curated = curated_part(text)
        for r in m["routes"]:
            needle = f"{r['method']} {r['path']}"
            if needle not in curated:
                problems.append(f"{code}: endpoint tidak dibahas di bagian kurasi: {needle}")
        for t in m["tables"]:
            if t["name"] not in curated:
                problems.append(f"{code}: tabel tidak dibahas di bagian kurasi: {t['name']}")
    readme = DOCS / "README.md"
    if not readme.exists() or INDEX_BEGIN not in readme.read_text(encoding="utf-8"):
        problems.append("docs/modules/README.md atau indeksnya belum ada")
    elif render_index(facts) not in readme.read_text(encoding="utf-8"):
        problems.append("indeks docs/modules/README.md tertinggal; jalankan gen_module_specs.py")
    for p in problems:
        print("MASALAH:", p)
    documented = sum(1 for code in facts["modules"] if (DOCS / f"{code}.md").exists())
    print(f"spesifikasi: {documented}/{len(facts['modules'])} modul; {len(problems)} masalah")
    print("OK" if not problems else "GAGAL")
    return 1 if problems else 0


def brief(facts, code: str) -> None:
    m = facts["modules"][code]
    print(f"# {m['name']} `{code}` tier={m['tier']} cat={m['category']} deps={m['depends_on']} prefixes={m['prefixes']} crates={m['crates']}")
    print(f"roles={[r['code'] for r in m['roles']]} ui_generic={'Y' if m['web_config'] else '-'} ui_refs={m['ui_references']}")
    print("## routes")
    for r in m["routes"]:
        req = field_list(r["request_fields"]) if r["request"] else ""
        print(f"- {r['method']} {r['path']} [{r['handler']}] {r['audience']} guard={guard_text(r['guard'], r['audience'])}"
              f"{' IDEMP' if r['idempotency'] else ''}{' AUDIT' if r['audit'] else ''} audit_actions={r['audit_actions']}")
        if r["request"]:
            print(f"    req {r['request']}: {req}")
            for f in r["request_fields"] or []:
                if f["doc"]:
                    print(f"      {f['name']}: {f['doc']}")
        print(f"    resp {r['response']['shape']} {r['response']['type']}: {field_list(r.get('response_fields'))}")
        print(f"    writes={r['tables_write']} reads={r['tables_read']}")
        for e in r["errors"]:
            print(f"    ! {e['code']} {e['rule'] or ''} {e['message'] or ''}")
    print("## tables")
    for t in m["tables"]:
        print(f"- {t['name']} ({t['migration']}) {t['description'][:160]}")
        for name, c in t["columns"].items():
            bits = [c["type"], "NN" if c["not_null"] else "null"]
            if c["default"]:
                bits.append(f"def={c['default']}")
            if c["enum"]:
                bits.append(f"enum={c['enum']}")
            if c["references"]:
                bits.append(f"ref={c['references']}")
            print(f"    {name}: {' '.join(bits)}")
        if t["unique"]:
            print(f"    UNIQUE {t['unique']}")
    print("## incoming", [f"{r['from']}->{r['to']}" for r in m["incoming_relations"]])
    if m["web_config"]:
        print("## web_config", json.dumps(m["web_config"], ensure_ascii=False))


def main() -> int:
    args = sys.argv[1:]
    facts = load_facts(refresh="--no-refresh" not in args)
    if "--brief" in args:
        brief(facts, args[args.index("--brief") + 1])
        return 0
    if "--check" in args:
        return check(facts)
    changed = refresh(facts)
    print(f"diperbarui: {', '.join(changed) if changed else 'tidak ada perubahan'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
