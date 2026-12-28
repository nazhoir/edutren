# F4.10 — Audit laporan dan dasbor

- **Status**: SEBAGIAN (audit). Lingkup F4.10 belum terpenuhi: dasbor hanya per ruang kerja, belum ada agregasi Yayasan lewat kebijakan berbagi; belum ada ekspor XLSX; belum ada uji yang mencocokkan angka dasbor dengan kueri rujukan.
- **Waktu**: 2026-12-20T23:47:47+07:00
- **Dasar**: `docs/implementation-plan/TASKS.md` F4.10 — dasbor Yayasan (agregat lintas lembaga lewat kebijakan berbagi) dan lembaga; laporan baku per domain; ekspor CSV/XLSX/PDF dengan masking. Kriteria: angka dasbor cocok dengan kueri rujukan dalam uji.

## Temuan (dengan bukti)
1. **Dasbor hanya satu ruang kerja.** `backend/bins/edutren-server/src/dashboard.rs` (`GET /api/v1/dashboard`) menghitung dengan `auth.active_module_scope()`. Tidak ada agregasi lintas lembaga.
2. **Kebijakan berbagi tidak dibaca dasbor.** Tabel `core_sharing_policies` (migrasi `20261210000068_sharing_policies.sql`) dan CRUD-nya ada di `edutren-core/src/sharing.rs`, tetapi tidak ada kode yang membacanya untuk agregasi. Kolom `sharing_policy` di `core_tenants` juga hanya default.
3. **Ekspor XLSX tidak ada.** Pencarian `xlsx` di `backend/crates` dan `backend/bins` kosong. Ekspor generik hanya CSV (`edutren-core/src/export.rs`). PDF hanya untuk modul tertentu (`academic/report-periods/{id}/pdf`).
4. **Masking di ekspor belum seragam.** Masker bersama `edutren-shared/src/pii.rs` dipakai di `mod-students` dan `mod-recruitment`. `mod-employees` memakai salinan fungsinya sendiri (`mask_nik`, `mask_email` di `lib.rs`). Modul lain belum diperiksa.
5. **Halaman `/reports` bukan laporan baku.** Halaman web itu adalah daftar periode rapor (`Periode rapor`), bukan laporan per domain.
6. **Tidak ada uji dasbor.** Pencarian `/dashboard` di `backend/tests` hanya menemukan `domain_bindings.rs` (lookup path host). Tidak ada uji yang memeriksa angka `summary` terhadap kueri rujukan.

## Yang sudah benar (diperiksa kode)
- Angka per modul memakai filter `scope_type`/`scope_id` dan hanya untuk modul aktif (`module_enabled` lewat `core_workspace_modules`).
- Tagihan: `outstanding_minor` = `total_minor - paid_minor` untuk status `UNPAID`/`PARTIAL` (sesuai aturan `mod-invoicing`). Uang memakai `_minor`.
- Dasbor tidak mengembalikan baris mentah maupun kolom pribadi (`DashboardSummary` hanya angka).

## Perubahan dokumen
- Tidak ada perubahan kode. Gerbang `check_plan.py` dijalankan setelah entri log.

## Belum / keputusan
- Perlu keputusan pemilik: (a) bentuk agregasi Yayasan (SUM lintas lembaga per modul? batasan per kebijakan berbagi?), (b) apakah XLSX wajib untuk F4.10 atau cukup CSV dan PDF, (c) format laporan baku per domain yang diutamakan.
- Setelah keputusan: uji dasbor dengan data contoh (kueri rujukan per angka), uji masking ekspor per modul, dan verifikasi angka `outstanding_minor` terhadap `mod-invoicing`.
