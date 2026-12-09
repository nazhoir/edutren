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

Baseline 2026-12-09: 303 endpoint-method, 179 tulis, 10 ber-guard, 6 diaudit; 45 FK lintas modul; 129 tugas di 46 WP.

`endpoint_guards.json` **di-commit** sebagai daftar harapan otorisasi per endpoint tulis. Setelah menambah endpoint tulis (dengan guard yang ditinjau) atau menghapus endpoint, jalankan `python tools/analysis/check_endpoint_guards.py --write` dan sertakan perubahannya di PR yang sama.

Catatan: alat ini heuristik berbasis regex. Bila angka berubah tak terduga, periksa apakah pola kode baru (mis. makro router) belum dikenali parser sebelum menyimpulkan.

Di PowerShell set `$env:PYTHONIOENCODING='utf-8'` agar keluaran berbahasa Indonesia tampil benar.
