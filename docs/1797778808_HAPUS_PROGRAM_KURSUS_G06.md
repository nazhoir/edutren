# G-06 — Hapus program kursus: galat bisnis, bukan 500

- **Status**: DONE (perbaikan dan uji); tidak ada ID tugas baru. Berada di bawah F4.05 (gap G-06 `courses.md`) dengan rujukan F1 audit tulis.
- **Waktu**: 2026-12-20T22:40:08+07:00
- **Pelaksana**: Claude (AI agent)
- **Disetujui pemilik**: "setujui G-06 dan commit lokal".

## Temuan awal yang dikoreksi
Catatan G-06 sebelumnya menulis bahwa penghapusan "tanpa audit". Itu keliru. Rute `DELETE /courses/programs/{id}`
dipasang di belakang `module_guard` (`bins/edutren-server/src/main.rs`, rute `/courses`), dan `module_guard` memanggil
`audit_write` untuk setiap metode tulis, termasuk DELETE. Gap yang tersisa:

- `crs_batches.program_id` memakai `ON DELETE RESTRICT`, jadi program yang punya batch gagal di FK dan klien menerima
  `500 DATABASE_ERROR`.
- `DELETE` untuk id yang tidak ada di ruang kerja tetap mengembalikan `200 {"ok": true}`.
- Penghapusan berantai ke `crs_competency_units` (CASCADE) tidak menimbulkan kehilangan nilai karena nilai hanya ada
  bila ada batch, dan batch sudah diblokir.

## Yang diubah
- `backend/crates/modules/mod-courses/src/lib.rs` (`delete_program`):
  - Menghitung batch pada program dan ruang kerja aktif dalam transaksi yang sama. Bila ada, mengembalikan
    `COURSE_PROGRAM_HAS_BATCHES` (409).
  - `rows_affected() == 0` mengembalikan `COURSE_PROGRAM_NOT_FOUND` (404).
- `backend/tests/tenant/Cargo.toml`: dependensi `mod-courses` untuk uji.
- `backend/tests/tenant/tests/courses_program_delete.rs` (baru): program dengan batch ditolak dan tetap ada; program tanpa
  batch terhapus; id asing mengembalikan 404.
- `docs/modules/courses.md`: baris G-06 diperbarui (ditutup, dengan koreksi klaim audit). Lampiran A diregenerasi.

## Verifikasi
- `infra/dev-rust.sh env ... cargo test -j 2 -p edutren-tenant-tests --test courses_program_delete` dengan peran produksi
  (`edutren_app` dan `edutren_migrator`): 1 lulus, 0 gagal.
- `cargo clippy -p edutren-tenant-tests --test courses_program_delete -- -D warnings`: lulus.
- `cargo clippy -p mod-courses --all-targets -- -D warnings`: lulus.
- `cargo fmt -p mod-courses -p edutren-tenant-tests -- --check`: lulus.
- `gen_module_specs.py --check`: OK 36/36 (setelah regenerasi `module_facts.py`).
- `check_plan.py`: OK.

## Belum
- Tidak dijalankan: `check_endpoint_guards.py` dan `cargo test --workspace` penuh. Pemeriksaan guard belum melihat rute
  `axum::routing::delete(...)`, sehingga endpoint ini masih tidak terhitung di angka 221 (temuan terpisah).
- Pola `axum::routing::delete(...)` di `tools/analysis/module_facts.py` dan `check_endpoint_guards.py` perlu dicatat di
  tugas F1 audit terpisah.
