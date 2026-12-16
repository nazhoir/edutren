# tools/analysis

Alat audit statis yang menghasilkan angka di `docs/system-analysis/`. Jalankan dari akar repo dengan Python 3.11+. Keluaran mentah ke `tools/analysis/out/` (jangan di-commit; masuk `.gitignore` di WP-0.1).

| Skrip | Fungsi | Keluaran |
|---|---|---|
| `inventory.py` | Parse router Axum semua crate; hitung endpoint, endpoint tulis, guard peran, audit, endpoint tanpa scope (per handler, bukan per query) | `out/endpoints.json` |
| `gen_inventory_md.py` | Bangun tabel `docs/system-analysis/07-endpoint-inventory.md` dari `out/endpoints.json` | Markdown |
| `fkscan.py` | Daftar FK lintas modul dan pembacaan SQL tabel modul lain dari migrasi dan kode | `out/fk_cross.json` |
| `gen_drawio.py` | Bangkitkan diagram: `python tools/analysis/gen_drawio.py docs/system-analysis/SYSTEM_WORKFLOW.drawio` | `.drawio` |
| `check_plan.py` | Periksa setiap T-xxx terjadwal tepat sekali, dependensi tidak mundur milestone, setiap WP ada di PROGRESS | kode keluar 0/1 |
| `check_endpoint_guards.py` | Bandingkan endpoint tulis dengan baseline `endpoint_guards.json`; gagal bila ada endpoint tulis baru tanpa baris harapan atau guard hilang | kode keluar 0/1 |
| `db_lint.py` | Lint modularitas DB: tabel tanpa pemilik, RLS/FORCE hilang, FK dan SQL lintas modul di luar daftar beku, kolom uang pecahan, migrasi campur modul | kode keluar 0/1 |
| `scope_lint.py` | Gerbang T-022: query berbasis `id` pada tabel ber-scope wajib punya predikat `scope_type`/`scope_id`; sisa temuan dibekukan di `scope_debt.json` | kode keluar 0/1 |
| `module_facts.py` | Ekstrak fakta per modul dari kode: rute + guard + DTO + kode galat (crate), tabel + kolom + CHECK + FK (migrasi), peran (`roles.rs`), mount/audiens (`main.rs`), konfigurasi UI generik (registri `lib/demo/modules/*.ts`, dibaca statis tanpa Node) | `out/module_facts.json` |
| `gen_demo_schema.py` | Bangkitkan skema UI demo (`frontend/apps/web/src/lib/demo/data/schema.generated.ts`): modul + tabel + kolom + CHECK + FK dari `out/module_facts.json` | TypeScript |
| `gen_module_specs.py` | Perbarui Lampiran A (`<!-- AUTO:BEGIN/END -->`) di `docs/modules/<kode>.md` dan indeks `docs/modules/README.md`. `--check`: gagal bila dokumen/bagian wajib hilang, lampiran basi, atau ada endpoint/tabel yang tidak disebut di bagian kurasi. `--brief <kode>`: ringkasan fakta untuk menulis dokumen | Markdown / kode keluar 0/1 |
| `gen_ui_capabilities.py` | Bangkitkan peta rute + metode (`ROUTE_METHODS`, `routeAllows`) dan tiga daftar tabel jalur generik (`GENERIC_WRITABLE_TABLES`, `GENERIC_READABLE_TABLES`, `GENERIC_READ_ONLY_TABLES`) dari router nyata; CI gagal bila artefak tertinggal | `frontend/apps/web/src/lib/app/capabilities.ts` |
| `gen_writable_columns.py` | Bangkitkan katalog kolom aman untuk PATCH/POST generik: kolom sistem, uang, status, hash, token, dan `*_at` ditolak | `backend/crates/edutren-core/src/writable_columns.rs` |

Baseline 2026-12-14: 372 endpoint-method modul (195 tulis, semuanya ber-guard dan teraudit) + 3 jalur generik `/rows`; 88 FK lintas modul; 34 pembacaan SQL lintas modul; 129 tugas di 46 WP. Baseline 2026-12-09 (WP-1.2) menyebut 303 endpoint-method, 179 tulis, 178 ber-guard, 6 diaudit.

`db_debt.json` **di-commit** sebagai daftar hutang modularitas database yang dibekukan (88 FK, 34 pembacaan SQL, 5 tabel ber-scope tanpa RLS, 5 migrasi campur modul). Daftar hanya boleh berkurang: `db_lint.py` gagal bila ada entri baru. Setelah hutang benar-benar diperbaiki, jalankan `python tools/analysis/db_lint.py --write` dan sertakan perubahan daftar di PR yang sama.

`endpoint_guards.json` **di-commit** sebagai daftar harapan otorisasi per endpoint tulis. Setelah menambah endpoint tulis (dengan guard yang ditinjau) atau menghapus endpoint, jalankan `python tools/analysis/check_endpoint_guards.py --write` dan sertakan perubahannya di PR yang sama.

`scope_debt.json` **di-commit** sebagai daftar temuan T-022 yang tersisa: query `id = $n` pada tabel ber-scope tanpa predikat, hampir semuanya pembacaan ulang baris yang baru dibuat/diubah di fungsi yang sama. Angka per berkas hanya boleh turun; `scope_lint.py` gagal bila bertambah. Setelah query diperbaiki, jalankan `python tools/analysis/scope_lint.py --update`.

Catatan: alat ini heuristik berbasis regex. Bila angka berubah tak terduga, periksa apakah pola kode baru (mis. makro router) belum dikenali parser sebelum menyimpulkan.

Di PowerShell set `$env:PYTHONIOENCODING='utf-8'` agar keluaran berbahasa Indonesia tampil benar.
