import json, collections, datetime

from pathlib import Path
REPO = Path(__file__).resolve().parents[2]
OUT_DIR = REPO / "tools" / "analysis" / "out"
OUT_DIR.mkdir(parents=True, exist_ok=True)
SP = str(OUT_DIR) + "/"
rows = json.load(open(SP + "endpoints.json"))
OUT = str(REPO / "docs" / "system-analysis" / "07-endpoint-inventory.md")

total = len(rows)
auth = sum(r["auth"] for r in rows)
writes = [r for r in rows if r["writes"]]
guarded = [r for r in writes if r["role"] != "-"]
noscope = [r for r in rows if r["auth"] and not r["scope"]]
audited = [r for r in writes if r["audit"]]

by = collections.OrderedDict()
for r in sorted(rows, key=lambda x: (x["prefix"], x["path"], x["method"])):
    by.setdefault(r["prefix"], []).append(r)

L = []
L.append("# 07 — Inventaris Endpoint Modul (dihasilkan dari kode)\n")
L.append("Tabel ini dihasilkan otomatis dengan membaca fungsi `router()` pada setiap crate `mod-*` dan menelusuri badan handler beserta fungsi pembantu lokal satu tingkat. Prefix berasal dari `bins/postren-server/src/main.rs`. Endpoint inti (`auth`, `org`, `apps`, `domains`, `module_artifacts`) tidak termasuk di sini.\n")
L.append("**Cara membaca kolom**\n")
L.append("- **Guard**: `ROLE` = handler (atau helper lokalnya) memanggil `require_roles`/`require_superadmin`; `STEP` = peran divalidasi terhadap langkah approval (`role_matches_step`); `-` = tidak ditemukan pemeriksaan peran.")
L.append("- **Scope**: handler memakai `active_module_scope()`/`scope_id`. `tidak` berarti tidak ada pemeriksaan tenant yang terlihat pada handler dan helper lokalnya.")
L.append("- **Tulis**: metode bukan GET, atau badan memuat `INSERT/UPDATE/DELETE`.")
L.append("- **Audit**: handler (atau helper lokal) memanggil `AuditRecorder`.")
L.append("- Heuristik ini membaca teks kode. Guard yang dipanggil dari modul lain (misalnya `mod_invoicing::record_payment`) atau dari middleware tidak terdeteksi. Gunakan tabel ini sebagai **daftar periksa**, bukan bukti akhir.\n")
L.append("## Ringkasan\n")
L.append("| Metrik | Jumlah |")
L.append("|---|---:|")
L.append(f"| Pasangan endpoint-method modul | {total} |")
L.append(f"| Memakai `AuthContext` | {auth} |")
L.append(f"| Publik (tanpa `AuthContext`) | {total-auth} |")
L.append(f"| Endpoint tulis | {len(writes)} |")
L.append(f"| Endpoint tulis dengan guard peran | {len(guarded)} |")
L.append(f"| Endpoint tulis **tanpa** guard peran | {len(writes)-len(guarded)} |")
L.append(f"| Endpoint tulis yang mencatat audit | {len(audited)} |")
L.append(f"| Endpoint terautentikasi tanpa pemeriksaan scope | {len(noscope)} |")
L.append("")
L.append("Endpoint terautentikasi tanpa pemeriksaan scope: " + (", ".join(f"`{r['method']} {r['prefix']}{r['path']}`" for r in noscope) if noscope else "tidak ada") + ".\n")
L.append("## Rekap per prefix\n")
L.append("| Prefix | Total | Tulis | Tulis ber-guard | Tulis beraudit |")
L.append("|---|---:|---:|---:|---:|")
for k, v in by.items():
    w = [r for r in v if r["writes"]]
    L.append(f"| `{k}` | {len(v)} | {len(w)} | {sum(r['role']!='-' for r in w)} | {sum(r['audit'] for r in w)} |")
L.append("")
L.append("## Daftar lengkap\n")
for k, v in by.items():
    L.append(f"### `{k}`\n")
    L.append("| Method | Path | Handler | Guard | Scope | Tulis | Audit |")
    L.append("|---|---|---|---|---|---|---|")
    for r in v:
        L.append("| {m} | `{p}` | `{h}` | {g} | {s} | {w} | {a} |".format(
            m=r["method"], p=(r["prefix"] + r["path"]).replace("//", "/"), h=r["handler"],
            g=r["role"], s="ya" if r["scope"] else ("publik" if not r["auth"] else "**tidak**"),
            w="ya" if r["writes"] else "-", a="ya" if r["audit"] else "-"))
    L.append("")
open(OUT, "w", encoding="utf-8").write("\n".join(L) + "\n")
print("written", OUT, len(L), "lines")
