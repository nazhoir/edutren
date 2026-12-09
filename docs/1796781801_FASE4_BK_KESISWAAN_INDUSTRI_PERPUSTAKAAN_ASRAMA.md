# FASE 4 - BK, KESISWAAN, INDUSTRI, PERPUSTAKAAN, DAN BOARDING

## 1. Informasi Task

- Task ID: 1796781801
- Nama Task: Fase 4 - Bimbingan Konseling, Kesiswaan & E-Vote, Industri/DU-DI, e-Perpus, serta Boarding & Pesantren
- Tanggal Dibuat: 2026-12-09T02:03:21+07:00
- Terakhir Dikerjakan: 2026-12-09T02:03:21+07:00
- Status: COMPLETED
- Prioritas: HIGH

## 2. Deskripsi Permasalahan

### Kondisi Saat Ini
Fase 4 sudah menutup akademik inti, kurikulum, jadwal, penilaian, rapor, LMS, modul ajar, dan CBT (task 1796752404, 1796753592, 1796779819). Lima modul pendidikan lain masih terdaftar di `postren-shared/src/modules.rs` tetapi belum punya crate, migrasi, endpoint, maupun uji.

### Permasalahan
Sekolah belum bisa mencatat sesi/kasus BK, poin pelanggaran dan surat peringatan, ekskul/OSIS dan pemilihan elektronik, PKL/DU-DI, sirkulasi perpustakaan, atau kehidupan asrama. Modul akademik yang sudah jadi tidak punya kanal tindak lanjut non-akademik.

### Penyebab
Lingkup Fase 4 sengaja dipecah; kelima modul ini ditunda saat task akademik dan dicatat sebagai sisa pekerjaan.

### Dampak
Tanpa modul ini, data kesiswaan dan pesantren tetap di luar sistem, sehingga laporan yayasan, rapor kepribadian, dan audit mutu tidak lengkap.

### Hasil Analisis
- `docs/01 Task.md` - Fase 4 mencakup FR-EDU-09 (BK), FR-EDU-10 (kesiswaan), FR-EDU-11 (industri), FR-EDU-12 (perpustakaan), FR-EDU-13 (boarding).
- `docs/04-architecture/database-design.md` - nama tabel resmi per modul (`bk_*`, `stu_*`, `ind_*`, `lib_*`, `brd_*`) dan kolom wajibnya.
- `docs/00 REFERENCE/03-Kurikulum-Penilaian-BK-Rapor.md` - alur BK, poin pelanggaran, dan sirkulasi perpustakaan.
- Pola yang sudah baku: router tipis, DTO `serde` snake_case, `active_module_scope()`, `begin_tenant_tx` untuk penulisan multi-tabel, `ON CONFLICT DO NOTHING` + `rows_affected` untuk 409.

## 3. Fitur atau Target Pekerjaan

### Tujuan
Menutup seluruh operasi non-akademik Fase 4 sehingga setiap modul katalog pendidikan punya crate, tabel, endpoint, dan bukti uji.

### Fitur yang Akan Dibuat atau Diperbaiki
- Migrasi `20261209000070_fase4_counseling.sql`: `bk_sessions`, `bk_cases`, `bk_interests`, `bk_summons`, RLS.
- Migrasi `20261209000080_fase4_student_affairs.sql`: `stu_discipline_points`, `stu_warning_letters`, `stu_orgs`, `stu_evote_*`, RLS.
- Migrasi `20261209000090_fase4_industry.sql`: `ind_partners`, `ind_placements`, `ind_journals`, `ind_bkk_jobs`, RLS.
- Migrasi `20261209000100_fase4_library.sql`: `lib_books`, `lib_copies`, `lib_circulations`, `lib_ebooks`, `lib_ebook_reads`, RLS.
- Migrasi `20261209000110_fase4_boarding.sql`: `brd_dormitories`, `brd_placements`, `brd_tahfidz`, `brd_leave_permits`, `brd_health_visits`, RLS.
- Crate `mod-counseling`, `mod-student-affairs`, `mod-industry`, `mod-library`, `mod-boarding` beserta registrasi `module_guard` di `postren-server/src/main.rs`.
- Sidecar `services/cbt-lan-node` (token LAN, toleransi jam, merge hasil) dan `services/face-recognition` (codec embedding BYTEA, cosine, group-vote).

### Perilaku yang Diharapkan
- BK: sesi punya status (`SCHEDULED`/`DONE`/`CANCELLED`), kasus terhubung siswa, pemanggilan orang tua unik per kasus, dan minat/karier tercatat per siswa.
- Kesiswaan: poin pelanggaran menjumlah per siswa; surat peringatan mengikuti ambang poin dan unik per level; E-Vote hanya menerima suara dari pemilih terdaftar dan satu suara per pemilih.
- Industri: PKL terhubung mitra dan siswa, jurnal harian divalidasi pembimbing (409 bila sudah divalidasi), lowongan BKK terpisah dari PKL.
- Perpustakaan: stok eksemplar dihitung dari `lib_copies`, peminjaman menolak stok habis dan anggota nonaktif, pengembalian menghitung denda terlambat, e-book hanya format `PDF`/`EPUB` dan mencatat sesi baca.
- Boarding: kapasitas asrama tidak terlampaui, penempatan aktif unik per siswa, tahfidz mencatat setoran, izin pulang punya alur status, kunjungan kesehatan tercatat per santri.

### Scope Pekerjaan
Termasuk: lima migrasi, lima crate modul, dua sidecar, unit test, dan perluasan smoke test HTTP.
Tidak termasuk: antarmuka web/mobile dan integrasi pembayaran denda (dicatat di bagian 5).

### Acceptance Criteria
- [x] Lima migrasi diterapkan dan tercatat `success = t` di `_sqlx_migrations`.
- [x] Semua tabel baru ber-RLS (`relrowsecurity = t`).
- [x] Lima crate terdaftar di workspace dan server, dengan `module_guard` masing-masing.
- [x] Unit test sidecar lulus (token case-insensitive, toleransi jam, cosine/group-vote).
- [x] Smoke test HTTP mencakup kelima modul dan lulus.

## 4. Solusi

### Pendekatan
Setiap modul mengikuti pola `mod-*` yang sudah ada: satu router, DTO request/response terpisah, validasi teks/angka di helper lokal, dan query runtime sqlx dengan filter `scope_type`/`scope_id` eksplisit.

### Keputusan Teknis
- Invarian yang murah ditegakkan di database: partial unique index untuk penempatan aktif, `CHECK` untuk kapasitas/poin, dan FK komposit per scope.
- E-Vote menyimpan suara di tabel ballots dengan unique `(election_id, voter_id)` sehingga double-vote ditolak di level database.
- Denda perpustakaan dihitung saat pengembalian dari `due_on` dan `returned_at`, bukan disimpan sebagai angka yang bisa basi.
- Sidecar dibuat crate murni tanpa transport agar logikanya bisa diuji tanpa jaringan; transport ada di deployment.

### Alternatif yang Ditolak
- Menyatukan kelima modul ke `mod-academic`: ditolak karena mematikan satu modul akan ikut mematikan yang lain (melanggar prinsip zero-overhead).
- Menyimpan stok buku sebagai kolom counter: ditolak karena rawan drift; stok diturunkan dari eksemplar.

### Dampak Implementasi
`postren-server` bertambah lima dependency crate dan lima nest route; bobot build naik, tetapi modul nonaktif tetap tidak memuat route.

## 5. Progress

### Sudah Selesai
- Migrasi `20261209000070`-`20261209000110` diterapkan; verifikasi `_sqlx_migrations.success = t`.
- RLS aktif pada seluruh tabel baru (14/14 diperiksa).
- Lima crate + `cbt-lan-node` + `face-recognition` terdaftar; `cargo fmt`, `cargo clippy -D warnings`, `cargo test --workspace` exit 0.
- Smoke test diperluas; gabungan seluruh Fase 4 dan Fase 5 lulus 401 assertion.

### Belum Selesai
- Denda perpustakaan belum masuk modul `invoicing` (masih angka di response).
- E-Vote belum punya audit trail kriptografis; hanya unique voter.
- Antarmuka web/mobile untuk kelima modul belum dibuat.

### Risiko dan Catatan
- Kapasitas asrama dikunci `SELECT ... FOR UPDATE`; uji beban konkuren belum dijalankan (masuk Fase 6).
- Sidecar belum punya image container; hanya crate + unit test.

## 6. Riwayat Pekerjaan

- 2026-12-09T02:03:21+07:00 - Task dibuat dan langsung ditutup: lima migrasi, lima crate, dua sidecar, dan smoke test hijau.