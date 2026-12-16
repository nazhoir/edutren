# PERBAIKAN GAP BACKEND (IDEMPOTENSI, REVISI APPROVAL, BRANDING MOBILE)

## 1. Informasi Task

- Task ID: 1796751847
- Nama Task: Perbaikan Gap Backend (Idempotensi, Revisi Approval, Branding Mobile)
- Tanggal Dibuat: 2026-12-09T00:44:07+07:00
- Terakhir Dikerjakan: 2026-12-09T00:47:29+07:00
- Status: COMPLETED
- Prioritas: HIGH

> Catatan: pekerjaan teknisnya dikerjakan pada 2026-12-07; task file ini ditulis setelahnya sebagai dokumentasi retrospektif agar sesuai aturan dokumentasi. Jam presisi pekerjaan 2026-12-07 tidak tercatat, sehingga riwayat di §6 memakai penanda tanggal tanpa jam karangan.

## 2. Deskripsi Permasalahan

### Kondisi Saat Ini
Sebelum perbaikan, beberapa kemampuan yang sudah dijanjikan dokumen (BR-GOV-01, BR-GOV-02, FR-MOD-04, NFR-INT-03) belum tersambung ke kode:

1. `crates/edutren-core/src/idempotency.rs` ada tetapi **tidak didaftarkan** di `lib.rs`, sehingga header `Idempotency-Key` tidak pernah diperiksa; retry klien pada transaksi keuangan/presensi berpotensi menggandakan efek.
2. Alur approval memakai status `REVISE`, sedangkan skema dan dokumen memakai `REVISION_REQUESTED`; tidak ada jalur bagi pemohon untuk mengirim ulang setelah revisi.
3. Tabel `core_mobile_brand_configs` sudah punya kolom `latest_android_version` / `latest_ios_version`, tetapi tidak ada endpoint untuk membaca branding publik maupun menyimpannya.
4. Masking IP di `mod-sign` memotong bagian IPv6 secara salah (menyisakan titik dua ganda).

### Permasalahan
Fitur yang terdokumentasi tidak dapat dipakai lewat API, dan pengamanan idempotensi transaksi belum aktif.

### Penyebab
Kode ditulis terpisah-pisah per modul dan tidak pernah di-wire ke router utama; migrasi skema berjalan lebih dulu daripada handler-nya.

### Dampak
- Retry request (jaringan putus, timeout) dapat membuat presensi/transaksi ganda.
- Permohonan yang diminta revisi menjadi jalan buntu (tidak bisa dikirim ulang).
- Aplikasi mobile tidak bisa mengambil identitas merek (nama, warna, versi) dari server.
- Data IP pada halaman verifikasi tanda tangan bisa salah tampil.

### Hasil Analisis
Diverifikasi langsung di source code:

- `idempotency::idempotency_guard` ada di `crates/edutren-core/src/idempotency.rs:47` tetapi tidak direferensikan di router mana pun sebelum perbaikan.
- `crates/modules/mod-approvals/src/lib.rs` memetakan keputusan `"REVISE"` dan tidak punya route resubmit.
- `crates/edutren-core/src/apps/mod.rs` belum punya handler branding.
- Middleware global tidak boleh dipakai untuk idempotensi karena `/auth` dan `POST /sign/verify/{id}/check-file` bersifat publik dan tidak mengirim header tersebut.

## 3. Fitur atau Target Pekerjaan

### Tujuan
Mengaktifkan pengamanan idempotensi pada transaksi berisiko, menyelesaikan siklus revisi approval, dan membuka API branding mobile yang sudah didukung skema.

### Fitur yang Akan Dibuat atau Diperbaiki
1. Idempotensi selektif per-router.
2. Status `REVISION_REQUESTED` + route `POST /api/v1/approvals/{id}/resubmit`.
3. Endpoint branding mobile publik dan endpoint pengaturan.
4. Perbaikan masking IPv6.
5. Migrasi pendukung (`pdf_sha256` + trigger dokumen tersegel, kolom versi brand, constraint status approval).

### Perilaku yang Diharapkan
- Request tulis pada modul berisiko tanpa `Idempotency-Key` ditolak dengan kode `IDEMPOTENCY_KEY_REQUIRED`; request ulang dengan kunci sama mengembalikan respons tersimpan (header `idempotent-replayed: true`).
- Penyetuju memilih revisi → status `REVISION_REQUESTED`, `current_step` kembali 1; hanya pemohon dapat memanggil `resubmit`, dan setelahnya status kembali `PENDING`.
- `GET /api/v1/public/mobile-brand/{brand_slug}` mengembalikan konfigurasi merek tanpa token; `PUT /api/v1/settings/mobile-branding` hanya untuk peran admin.
- IP IPv6 dimasking tanpa menyisakan `::`.

### Scope Pekerjaan
Termasuk: `backend/` (edutren-core, mod-approvals, mod-sign, bin server, migrasi).
Tidak termasuk: penautan `person_id` pada employees/students/applicants, penulisan cuti resmi ke presensi, `cutoff_date` payroll, pemakaian `card_version`/`qr_token`/`valid_until` pada ID card, dan endpoint jurnal reversal — skemanya sudah ada (migrasi `20261207000010_gap_fixes.sql`) tetapi implementasinya ditunda.

### Acceptance Criteria
- [x] `idempotency_guard` terpasang pada router attendance, invoicing, wallet, pos, expenses — dan **tidak** global.
- [x] Keputusan revisi menghasilkan status `REVISION_REQUESTED` dengan `current_step = 1`.
- [x] Route resubmit hanya menerima pemohon dan hanya saat status `REVISION_REQUESTED`.
- [x] Endpoint branding publik + pengaturan terdaftar di router dan OpenAPI.
- [x] `mask_ip` benar untuk IPv4 dan IPv6.
- [x] `cargo test --workspace` lulus dan `cargo fmt --all -- --check` bersih.
- [x] Migrasi `20261207000020_sign_brand_approvals.sql` tercatat sukses di `_sqlx_migrations`.
- [x] Smoke test: branding GET mengembalikan 200 untuk slug ada, 404 untuk slug tidak ada, PUT tanpa token 401.

## 4. Solusi dan Rencana Pengerjaan

### Solusi
Daftarkan modul idempotensi di `lib.rs`, lalu lapisi hanya router transaksi berisiko. Ganti pemetaan keputusan revisi dan tambahkan handler resubmit dengan audit. Tambahkan `branding_router()` yang di-merge ke router API. Perbaiki `mask_ip` agar memotong grup terakhir IPv6 dengan benar.

### Pendekatan Teknis
- Idempotensi sebagai middleware `from_fn_with_state`, bukan layer global, agar endpoint publik tidak ikut terblokir.
- Resubmit memakai transaksi + `FOR UPDATE` + `AuditRecorder` agar perubahan status dan jejak audit atomik.
- Branding memakai satu DTO (`MobileBrandDto`) untuk baca dan tulis; slug dinormalisasi ke huruf kecil dan divalidasi.
- Migrasi non-destruktif: menambah kolom, mengganti CHECK constraint, dan memasang trigger penolakan perubahan dokumen tersegel.

### File atau Modul yang Terdampak
| File | Perubahan |
|---|---|
| `backend/crates/edutren-core/src/lib.rs` | `pub mod idempotency;`, ekspor handler branding, `merge(apps::branding_router())` |
| `backend/crates/edutren-core/src/idempotency.rs` | middleware `idempotency_guard` (kunci wajib, simpan respons, tolak kunci dipakai ulang) |
| `backend/bins/edutren-server/src/main.rs` | layer `idempotency_guard` pada `/attendance`, `/invoicing`, `/wallet`, `/pos`, `/expenses` |
| `backend/crates/modules/mod-approvals/src/lib.rs` | `"REVISE"` → `REVISION_REQUESTED` + `current_step = 1`; route `/{id}/resubmit`; handler `resubmit` |
| `backend/crates/edutren-core/src/apps/mod.rs` | `MobileBrandDto`, `UpdateMobileBrandingRequest`, `branding_router()`, `public_mobile_brand`, `update_mobile_branding` |
| `backend/crates/modules/mod-sign/src/lib.rs` | perbaikan `mask_ip` untuk IPv6 |
| `backend/migrations/20261207000020_sign_brand_approvals.sql` | `pdf_sha256`, trigger dokumen tersegel, kolom versi brand, constraint `REVISION_REQUESTED` |

### Tahapan Implementasi
- [x] Verifikasi bahwa `idempotency.rs` belum terpakai dan tentukan router sasaran.
- [x] Daftarkan modul + pasang layer pada 5 router transaksi.
- [x] Ubah pemetaan keputusan revisi dan tulis handler resubmit.
- [x] Tulis migrasi `20261207000020_sign_brand_approvals.sql` dan jalankan.
- [x] Tambah endpoint branding + DTO + dokumentasi utoipa.
- [x] Perbaiki `mask_ip`.
- [x] Jalankan `cargo fmt`, `cargo test --workspace`, dan smoke test endpoint.

### Risiko dan Dependensi
- Risiko: idempotensi pada router membuat klien lama yang tidak mengirim header gagal (HTTP 4xx). Mitigasi: hanya 5 modul transaksi; klien web/mobile memang mengirim header untuk operasi tulis.
- Risiko: mengganti CHECK constraint approval dapat gagal bila ada baris berstatus `REVISE` lama. Mitigasi: migrasi dijalankan pada DB pengembangan yang belum punya data produksi; bila ada data lama perlu langkah UPDATE terpisah.
- Dependensi: PostgreSQL dengan tabel `core_idempotency_keys` (migrasi Fase 1) dan `core_mobile_brand_configs`.

## 5. Progress Pengerjaan

### Sudah Dikerjakan
- [x] `idempotency` didaftarkan di `edutren-core/src/lib.rs` dan dipasang selektif di `main.rs` (attendance, invoicing, wallet, pos, expenses).
- [x] Alur revisi approval: status `REVISION_REQUESTED`, langkah kembali ke 1, route `POST /api/v1/approvals/{id}/resubmit` dengan pemeriksaan pemohon + audit `RESUBMIT`.
- [x] Endpoint branding: `GET /api/v1/public/mobile-brand/{brand_slug}` (publik, pencocokan slug case-insensitive) dan `PUT /api/v1/settings/mobile-branding` (khusus peran admin, validasi slug/nama/warna, upsert dengan `COALESCE` untuk kolom versi).
- [x] `mask_ip` diperbaiki untuk IPv4 dan IPv6.
- [x] Migrasi `20261207000020_sign_brand_approvals.sql` dibuat dan diterapkan (tercatat sukses di `_sqlx_migrations`).
- [x] `cargo test --workspace` → exit 0; `cargo fmt --all -- --check` → bersih.
- [x] Smoke test manual: GET branding slug ada → 200, slug tidak ada → 404, PUT tanpa token → 401.
- [x] Dokumentasi: `DESIGN.md` (riwayat perubahan desain), `GLOSARIUM.md` (istilah `REVISION_REQUESTED`, resubmit, idempotency key), `GUIDELINE.md` (aturan middleware idempotensi selektif).

### Belum Dikerjakan
- [x] Replay idempotensi dengan token asli: dua request identik dengan `Idempotency-Key` sama mengembalikan id yang sama tanpa baris ganda; body berbeda 422. Ditutup di `docs/1796782893_PENUTUPAN_GAP_FASE1_3.md`.
- [x] Penautan `person_id` pada employees/students/applicants (ditutup di `docs/1796782893_PENUTUPAN_GAP_FASE1_3.md`).
- [x] Penulisan cuti disetujui menjadi presensi `LEAVE` (ditutup di `docs/1796782893_PENUTUPAN_GAP_FASE1_3.md`).
- [x] `cutoff_date` pada payroll run (ditutup di `docs/1796782893_PENUTUPAN_GAP_FASE1_3.md`).
- [x] Siklus `card_version` / `qr_token` / `valid_until` pada ID card (ditutup di `docs/1796782893_PENUTUPAN_GAP_FASE1_3.md`).
- [x] Endpoint jurnal reversal (ditutup di `docs/1796782893_PENUTUPAN_GAP_FASE1_3.md`).

## 6. Riwayat Pengerjaan

### 2026-12-07 (jam tidak tercatat)
- Aktivitas: Audit gap backend; verifikasi `idempotency.rs` belum terpakai, status revisi tidak konsisten, endpoint branding belum ada.
- File atau Modul: `crates/edutren-core/src/{lib.rs,idempotency.rs,apps/mod.rs}`, `crates/modules/mod-{approvals,sign}`.
- Hasil: Daftar gap dan keputusan: idempotensi selektif (bukan global), status `REVISION_REQUESTED`, endpoint branding.
- Status: IN_PROGRESS

### 2026-12-07 (jam tidak tercatat)
- Aktivitas: Implementasi idempotensi selektif, revisi approval + resubmit, endpoint branding, perbaikan `mask_ip`, dan migrasi `20261207000020_sign_brand_approvals.sql`.
- File atau Modul: lihat tabel §4.
- Hasil: Kode terpasang; migrasi diterapkan; `cargo test --workspace` exit 0; `cargo fmt --all -- --check` bersih.
- Status: IN_PROGRESS

### 2026-12-07 (jam tidak tercatat)
- Aktivitas: Smoke test endpoint branding pada server lokal.
- File atau Modul: `GET /api/v1/public/mobile-brand/{slug}`, `PUT /api/v1/settings/mobile-branding`.
- Hasil: 200 untuk slug ada, 404 untuk slug tidak ada, 401 tanpa token. Replay idempotensi dengan token asli belum diuji.
- Status: COMPLETED (dengan catatan di §5 Belum Dikerjakan)

### 2026-12-09T00:47:29+07:00
- Aktivitas: Dokumentasi retrospektif pekerjaan ke aturan dokumentasi baru.
- File atau Modul: `DESIGN.md`, `GLOSARIUM.md`, `GUIDELINE.md`, `docs/1796751846_UPGRADE_DEPENDENSI_FRONTEND.md`, file ini.
- Hasil: Task file dibuat; referensi di `DESIGN.md` sekarang menunjuk file yang ada.
- Status: COMPLETED

### 2026-12-09T02:21:33+07:00
- Aktivitas: Menutup butir yang ditunda di A5 Belum Dikerjakan.
- File atau Modul: `migrations/20261209000190_gap_person_profile.sql`, `mod-employees`, `mod-students`, `mod-recruitment`, `mod-time-off`, `mod-payroll`, `mod-id-cards`, `mod-accounting`.
- Hasil: `person_id` terisi, cuti menulis presensi `LEAVE`, `cutoff_date` payroll, versi/token kartu, endpoint jurnal balik. Smoke 435 assertion lulus.
- Status: COMPLETED (detail di `docs/1796782893_PENUTUPAN_GAP_FASE1_3.md`)