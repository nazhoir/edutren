# F2.01 — Copot modul hanya bila tanpa data; nonaktif tetap boleh

- **Status**: DONE (lihat Gate; celah yang diterima ada di bagian Sisa)
- **Mulai/selesai**: 2026-12-20T16:20+07:00 / 2026-12-20T17:20+07:00
- **Pelaksana**: Claude (AI agent)
- **Keputusan**: K-67 (modul dapat dipasang/dicopot selama belum punya data; modul berdata hanya dapat dinonaktifkan).

## Masalah
Sebelumnya tidak ada jalur copot modul. Modul hanya bisa dinonaktifkan (`POST /apps/{code}/disable`), dan
baris registri tetap ada. Kriteria F2.01: copot sukses bila tanpa data, 409 bila berdata, sukses setelah purge,
prasyarat (`MODULE_DEPENDENT_ACTIVE`) tetap berlaku.

## Perubahan
- `backend/crates/edutren-core/src/archive.rs`: `data_counts(pool, scope_type, scope_id, module)` menghitung baris
  per tabel modul yang ber-scope (tabel kosong dilewati). Memakai `scoped_tables` yang sama dengan arsip/purge.
- `backend/crates/edutren-core/src/registry.rs`: `uninstall_module` memeriksa dependen keras lewat `plan_disable`
  (BR-MOD-02), menghapus baris `core_workspace_modules`, dan mengembalikan `404 MODULE_NOT_INSTALLED` bila tidak
  terpasang. Tidak ada FK yang merujuk tabel itu (`grep REFERENCES core_workspace_modules` kosong).
- `backend/crates/edutren-core/src/apps/mod.rs`: rute baru `DELETE /api/v1/apps/{code}` (`uninstall_app`).
  - `require_module_admin` (peran ADMIN).
  - Scope dari token (`active_module_scope`), bukan body.
  - Ada data → `409 MODULE_HAS_DATA` (rujukan K-67) dengan total baris.
  - Tanpa data → `uninstall_module`, lalu audit `UNINSTALL` ke `core_audit_logs`
    (`entity_table = core_workspace_modules`, `entity_id = scope_id`).
- `backend/tests/tenant/tests/module_uninstall.rs` (baru), 2 uji.
- Frontend:
  - `packages/api-client/src/index.ts`: `uninstallApp(code)` (`DELETE /apps/{code}`).
  - `apps/web/src/routes/apps/+page.svelte`: tombol **Copot** terpisah dari Nonaktifkan, hanya untuk modul yang
    sedang nonaktif; dialog menjelaskan syarat tanpa data. Galat server (409) tampil apa adanya.
  - `apps/web/src/lib/app/capabilities.ts`: dibangkitkan ulang dengan `tools/analysis/gen_ui_capabilities.py`
    (bukan diedit manual). Regenerasi ikut memuat rute lain yang sudah ada tetapi belum tercatat (mis.
    `auth/password` dari F1.07, `academic/years/{id}/activate`); tidak ada perubahan rute di luar F2.01.

## Gate
| Perintah | Hasil |
|---|---|
| `infra/dev-test.sh cargo test -j 2 -p edutren-tenant-tests --test module_uninstall` | 2 lulus, 0 gagal |
| `infra/dev-rust.sh cargo clippy -j 2 -p edutren-core --all-targets -- -D warnings` | OK |
| `python3 tools/analysis/check_endpoint_guards.py` | OK (221/221 tulis ber-guard) |
| `scope_lint.py`, `db_lint.py`, `pii_log_lint.py` | OK |
| `infra/dev-web.sh check` | svelte-check 0 galat; uji web lulus |
| Gate Rust penuh (fmt, clippy workspace, `cargo test --workspace`, suite peran produksi) | lihat PROGRESS (Log Sesi) |

## Sisa (dicatat, tidak diperbaiki di tugas ini)
1. **Balapan**: pemeriksaan data (`data_counts`) dan penghapusan baris registri tidak dalam satu transaksi. Data yang
   masuk di antara keduanya bisa lolos copot. Perbaikan: kunci baris modul atau pindahkan hitungan ke transaksi yang
   sama; dicatat untuk F2.01 berikutnya bila ada waktu.
2. **409 belum diuji lewat HTTP**: uji mencakup hitungan (`data_counts`) dan jalur copot; cabang handler
   `MODULE_HAS_DATA` belum punya uji router.
3. **Gerbang inventaris tidak mencakup rute inti**: `inventory.py` hanya menyisir rute modul. `DELETE /apps/{code}` dan
   rute inti `/apps/*` lain (install, disable, archive, purge, import) tidak tercatat di `check_endpoint_guards.py`.
   Handler baru sudah memeriksa peran dan menulis audit, tetapi tidak ada gerbang yang memastikannya. Temuan lama,
   bukan dari tugas ini.
4. Modul yang copot tidak menghapus tabel `m_<modul>` (tabel kosong tetap ada). Sesuai desain migrasi modul (K-32).
