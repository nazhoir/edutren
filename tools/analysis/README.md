# tools/analysis, tools/gen, tools/check

Alat audit statis yang menghasilkan angka di `docs/system-analysis/`, dibagi tiga folder: `tools/analysis/` untuk fakta kode bersama (`module_facts.py`, `inventory.py`, `fkscan.py`, `gen_inventory_md.py`), `tools/gen/` untuk generator `gen_*.py`, dan `tools/check/` untuk gerbang beserta daftar bekunya (`*_debt.json`, `endpoint_guards.json`, `event_contract_frozen.json`, `lang_gate_allow.json`). Nama skrip di tabel di bawah ditulis tanpa folder. Jalankan dari akar repo dengan Python 3.11+. Keluaran mentah ke `tools/analysis/out/` (jangan di-commit; masuk `.gitignore`).

Cara singkat dari akar repo: `make check` menjalankan semua gerbang seperti CI, `make gen` menulis ulang semua berkas hasil generator dalam urutan yang benar.

| Skrip | Fungsi | Keluaran |
|---|---|---|
| `inventory.py` | Parse router Axum semua crate; hitung endpoint, endpoint tulis, guard peran, audit, endpoint tanpa scope (per handler, bukan per query) | `out/endpoints.json` |
| `gen_inventory_md.py` | Bangun tabel `docs/system-analysis/07-endpoint-inventory.md` dari `out/endpoints.json` | Markdown |
| `fkscan.py` | Daftar FK lintas modul dan pembacaan SQL tabel modul lain dari migrasi dan kode | `out/fk_cross.json` |
| `check_plan.py` | Periksa setiap T-xxx terjadwal tepat sekali, dependensi tidak mundur milestone, setiap WP ada di PROGRESS | kode keluar 0/1 |
| `check_endpoint_guards.py` | Bandingkan endpoint tulis dengan baseline `endpoint_guards.json`; gagal bila ada endpoint tulis baru tanpa baris harapan atau guard hilang | kode keluar 0/1 |
| `db_lint.py` | Lint modularitas DB: tabel tanpa pemilik, RLS/FORCE hilang, FK dan SQL lintas modul di luar daftar beku, kolom uang pecahan, migrasi campur modul | kode keluar 0/1 |
| `scope_lint.py` | Gerbang: query berbasis `id` pada tabel ber-scope wajib punya predikat `scope_type`/`scope_id`; sisa temuan dibekukan di `scope_debt.json` | kode keluar 0/1 |
| `module_facts.py` | Ekstrak fakta per modul dari kode: rute + guard + DTO + kode galat (crate), tabel + kolom + CHECK + FK (migrasi), peran (`roles.rs`), mount/audiens (`main.rs`), konfigurasi UI generik (`frontend/apps/web/src/lib/modules/<grup>/<kode>.ts`, dibaca statis tanpa Node) | `out/module_facts.json` |
| `gen_demo_schema.py` | Generator warisan untuk skema UI demo (direktori `frontend/apps/web/src/lib/demo` sudah dihapus sesuai K-53) | TypeScript |
| `gen_module_specs.py` | Perbarui Lampiran A (`<!-- AUTO:BEGIN/END -->`) di `docs/modules/<kode>.md` dan indeks `docs/modules/README.md`. `--check`: gagal bila dokumen/bagian wajib hilang, lampiran basi, atau ada endpoint/tabel yang tidak disebut di bagian kurasi. `--brief <kode>`: ringkasan fakta untuk menulis dokumen | Markdown / kode keluar 0/1 |
| `gen_module_catalog.py` | Tulis daftar kode, nama, dan kategori modul yang dipakai bersama situs. `--check`: gagal bila tertinggal, atau bila salinan di `../edutren-website` berbeda | `docs/modules/catalog.json` |
| `gen_coolify_compose.py` | Tulis berkas compose untuk Coolify (alamat situs mengikuti domain) dari `infra/compose/docker-compose.selfhosted.yml`. `--check`: gagal bila tertinggal, atau bila ada variabel yang akan ditampilkan Coolify sebagai isian | `infra/compose/docker-compose.coolify.yml` |
| `gen_ui_capabilities.py` | Bangkitkan peta rute + metode (`ROUTE_METHODS`, `routeAllows`) dan tiga daftar tabel jalur generik (`GENERIC_WRITABLE_TABLES`, `GENERIC_READABLE_TABLES`, `GENERIC_READ_ONLY_TABLES`) dari router nyata, serta kolom yang diterima jalur generik (`GENERIC_WRITABLE_COLUMNS`) dari `writable_columns.rs`, jadi jalankan setelah `gen_writable_columns.py`; CI gagal bila artefak tertinggal | `frontend/apps/web/src/lib/app/capabilities.ts` |
| `gen_writable_columns.py` | Bangkitkan katalog kolom aman untuk PATCH/POST generik: kolom sistem, uang, status, hash, token, dan `*_at` ditolak | `backend/crates/edutren-core/src/writable_columns.rs` |

Snapshot 2026-12-21: **63 modul aplikasi** (67 manifest termasuk 4 platform), **570** pasangan metode-path (`inventory.py`: 561 terautentikasi, 301 tulis), **304** endpoint tulis / **260** endpoint baca ber-guard (`check_endpoint_guards.py`), **386** path OpenAPI (`gen_module_openapi.py --check`), **0** temuan `scope_lint.py` (250 tabel ber-scope), dan **79** tugas di 8 fase (`check_plan.py`: 28 `DONE`).

`db_debt.json` **di-commit** sebagai daftar hutang modularitas database yang dibekukan (85 FK lintas modul, 0 pembacaan SQL lintas modul, 0 tabel ber-scope tanpa RLS, 6 migrasi campur modul). Daftar hanya boleh berkurang: `db_lint.py` gagal bila ada entri baru. Setelah hutang benar-benar diperbaiki, jalankan `python tools/check/db_lint.py --write` dan sertakan perubahan daftar di PR yang sama.

`endpoint_guards.json` **di-commit** sebagai daftar harapan otorisasi per endpoint tulis. Setelah menambah endpoint tulis (dengan guard yang ditinjau) atau menghapus endpoint, jalankan `python tools/check/check_endpoint_guards.py --write` dan sertakan perubahannya di PR yang sama.

`scope_debt.json` **di-commit** sebagai daftar temuan yang tersisa: query `id = $n` pada tabel ber-scope tanpa predikat, hampir semuanya pembacaan ulang baris yang baru dibuat/diubah di fungsi yang sama. Angka per berkas hanya boleh turun; `scope_lint.py` gagal bila bertambah. Setelah query diperbaiki, jalankan `python tools/check/scope_lint.py --update`.

Catatan: alat ini heuristik berbasis regex. Bila angka berubah tak terduga, periksa apakah pola kode baru (mis. makro router) belum dikenali parser sebelum menyimpulkan.

Di PowerShell set `$env:PYTHONIOENCODING='utf-8'` agar keluaran berbahasa Indonesia tampil benar.
