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

Baseline 2026-12-09 (WP-1.2): 303 endpoint-method, 179 tulis, 178 ber-guard (`require_permission`/`require_roles`/`role_matches_step`), 6 diaudit; 45 FK lintas modul; 21 pembacaan SQL lintas modul; 129 tugas di 46 WP.

`db_debt.json` **di-commit** sebagai daftar hutang modularitas database yang dibekukan (45 FK, 21 pembacaan SQL, 5 tabel ber-scope tanpa RLS, 129 tabel ber-RLS tanpa FORCE, 4 migrasi campur modul). Daftar hanya boleh berkurang: `db_lint.py` gagal bila ada entri baru. Setelah hutang benar-benar diperbaiki, jalankan `python tools/analysis/db_lint.py --write` dan sertakan perubahan daftar di PR yang sama.

`endpoint_guards.json` **di-commit** sebagai daftar harapan otorisasi per endpoint tulis. Setelah menambah endpoint tulis (dengan guard yang ditinjau) atau menghapus endpoint, jalankan `python tools/analysis/check_endpoint_guards.py --write` dan sertakan perubahannya di PR yang sama.

Catatan: alat ini heuristik berbasis regex. Bila angka berubah tak terduga, periksa apakah pola kode baru (mis. makro router) belum dikenali parser sebelum menyimpulkan.

Di PowerShell set `$env:PYTHONIOENCODING='utf-8'` agar keluaran berbahasa Indonesia tampil benar.
