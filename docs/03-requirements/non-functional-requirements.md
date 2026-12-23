# Kebutuhan Non-Fungsional (Non-Functional Requirements) — Edutren

Dokumen ini menetapkan kebutuhan non-fungsional yang terukur: keamanan, integritas transaksi, kinerja, dan portabilitas.

Setiap NFR memuat tiga hal:
- **Ukur**: cara memeriksa kepatuhan, berupa perintah atau uji yang bisa diulang.
- **Status**: `DITEGAKKAN` bila sudah ada di kode dan diverifikasi; `TARGET` bila belum ada di kode.
- **Penegak**: ID tugas di [TASKS.md](../implementation-plan/TASKS.md) yang menutup kesenjangan atau memverifikasi NFR itu.

Acuan tugas: F0.05 (dokumen ini), F1 (keamanan), F4 (kelengkapan), F5 (web dan mobile), F6 (kinerja dan operasi).

---

## 1. Keamanan dan Isolasi (`NFR-SEC`)

- **NFR-SEC-01 — Isolasi data antar-organisasi berlapis.** Satu instalasi memuat satu Yayasan atau satu lembaga mandiri (K-67). Tabel data operasional dilindungi klausa tenant di layanan Rust dan *Row-Level Security* PostgreSQL.
  - Ukur: `infra/dev-test.sh cargo test -p edutren-tenant-tests --test cross_tenant`; `python3 tools/analysis/scope_lint.py` (baseline `scope_debt.json` harus nol).
  - Status: `TARGET`. Baseline hutang scope berisi 112 temuan dan RLS belum berlaku untuk empat tabel inti.
  - Penegak: F1.03, F1.04.

- **NFR-SEC-02 — Penegakan modul dan merek di middleware.** Panggilan ke endpoint modul yang tidak terpasang pada ruang kerja aktif ditolak dengan `403 MODULE_NOT_ENABLED`. Panggilan dari aplikasi white-label (`X-Client-Platform: ios | android` dan `X-Brand-App-Id`) harus cocok dengan merek ruang kerja (`BRAND_TENANT_MISMATCH`).
  - Ukur: uji tenant untuk modul nonaktif; uji merek salah harus menghasilkan `BRAND_TENANT_MISMATCH`.
  - Status: `DITEGAKKAN` untuk kode galat di `backend/crates/edutren-core/src/middleware.rs`. Cache merek dibersihkan setiap kali laporan lisensi diterima (`branding.rs`).
  - Penegak: F1.08 (invalidasi cache), F2.09 (white-label ujung-ke-ujung).

- **NFR-SEC-03 — Kriptografi kredensial dan sesi.**
  - Kata sandi dan PIN di-hash dengan Argon2id. Ukur: `grep -rn argon2 backend/crates/edutren-core/src`.
  - Token sesi aplikasi mobile disimpan di penyimpanan aman perangkat lewat `expo-secure-store`, bukan `AsyncStorage`. Ukur: `grep -rn expo-secure-store frontend/apps/mobile`.
  - Dokumen `Sign` yang selesai disegel dengan SHA-256. Ukur: uji verifikasi `GET /api/v1/public/verify/{id}`.
  - Status: `DITEGAKKAN` untuk ketiganya. Kebijakan sandi, lockout, MFA admin, dan masa berlaku sesi belum lengkap.
  - Penegak: F1.07.

- **NFR-SEC-04 — Berkas privat terpisah dari aset publik.** Berkas sensitif (SK, ijazah, KK, nota `Expenses`, lampiran pelamar) disimpan di penyimpanan privat dengan tautan sementara maksimal 10 menit, terpisah dari aset publik `Website` dan `Blog`.
  - Ukur: tidak ada dependensi S3/MinIO maupun kode presigned di `backend/`. Pemeriksaan: `grep -rn "presign" backend/crates` harus menemukan implementasinya.
  - Status: `TARGET`. Berkas saat ini disimpan dengan mekanisme lokal yang belum diaudit.
  - Penegak: F1.06 (perlindungan data pribadi). Lingkup penyimpanan berkas privat sudah dimasukkan ke F1.06 (keputusan pemilik).

## 2. Integritas Transaksi, Stok, dan Audit (`NFR-INT`)

- **NFR-INT-01 — Nominal uang sebagai bilangan bulat.** Nominal pada `Invoicing`, `Accounting`, `POS`, `Expenses`, dan `Payroll` memakai bilangan bulat tanpa tipe floating-point.
  - Ukur: `grep -rnE "f32|f64" backend/crates/modules/mod-{invoicing,accounting,pos,expenses,payroll}/src` harus kosong untuk nilai uang.
  - Status: `DITEGAKKAN` (pemeriksaan saat dokumen ditulis menemukan nol `f32`/`f64` di modul-modul itu).
  - Penegak: F4.07 (audit keuangan).

- **NFR-INT-02 — Penguncian baris untuk saldo dan stok.** Pemotongan saldo dompet dan pengurangan stok pada `POS` berjalan dalam transaksi dengan `SELECT ... FOR UPDATE`, sehingga saldo dan stok tidak minus saat transaksi serentak.
  - Ukur: uji konkurensi dua transaksi serentak pada saldo yang sama.
  - Status: `DITEGAKKAN` sebagian. `FOR UPDATE` dipakai di modul `inventory`, `invoicing`, `expenses`, `boarding`, `cbt`, dan lainnya. Belum ditemukan uji konkurensi untuk `POS` di `backend/tests`.
  - Penegak: F4.07.

- **NFR-INT-03 — Idempotensi mutasi lintas kanal.** Mutasi pembayaran, tap kartu, sinkronisasi klaim dari mobile, dan webhook pembayaran menyertakan `Idempotency-Key` unik.
  - Ukur: kirim permintaan yang sama dua kali; hasilnya harus satu catatan.
  - Status: `DITEGAKKAN` sebagian. Header `Idempotency-Key` ditangani di 10 berkas; webhook pembayaran belum tercakup penuh.
  - Penegak: F4.12 (kanal notifikasi) dan F4.07 (keuangan).

- **NFR-INT-04 — Jejak audit tidak dapat diubah.** Persetujuan `Approvals`, pembubuhan `Sign`, perubahan skema gaji, penyesuaian stok, dan jurnal koreksi tercatat di `core_audit_logs`, yang hanya menambah.
  - Ukur: uji bahwa `UPDATE` dan `DELETE` pada `core_audit_logs` gagal dengan pesan `append-only`.
  - Status: `DITEGAKKAN` di basis data. Trigger `trg_audit_logs_append_only` (migrasi `20261207000010_gap_fixes.sql`) menolak `UPDATE` dan `DELETE`. Pencatatan dilakukan oleh `write_audit.rs`. Uji penolakan belum ditemukan di `backend/tests`.
  - Penegak: F1.10 (tinjauan keamanan), F4.08 (persetujuan).

## 3. Kinerja, Memori, dan Skalabilitas (`NFR-PERF`)

- **NFR-PERF-01 — Anggaran memori.** Proses `edutren-server` menjaga RSS di bawah 150 MB saat idle dan di bawah 350 MB pada beban kerja 1.000 pengguna aktif. Backend memakai `mimalloc` dan cache `moka` (keduanya terdapat di `backend/`).
  - Ukur: uji beban dengan 1.000 pengguna virtual, catat RSS puncak.
  - Status: `TARGET`. Angka belum diukur.
  - Penegak: F6.06 (uji beban).

- **NFR-PERF-02 — Memori konstan untuk impor dan ekspor besar.** Impor atau ekspor ribuan baris dan pencetakan PDF massal diproses per blok sehingga konsumsi memori tidak sebanding dengan ukuran berkas.
  - Ukur: impor 100.000 baris dengan pengukuran RSS; kenaikan RSS harus tidak linear.
  - Status: `TARGET`.
  - Penegak: F4.11 (impor massal), F6.06.

- **NFR-PERF-03 — Latensi API.** Pembacaan daftar berindeks dan transaksi `POS` selesai di bawah 150 ms pada p95. Tugas massal berjalan asinkron.
  - Ukur: uji beban dengan p95 pada endpoint daftar dan `POST /api/v1/pos`.
  - Status: `TARGET`. Pekerjaan asinkron sudah memakai antrean PostgreSQL (`FOR UPDATE SKIP LOCKED`, outbox), tetapi angka belum diukur.
  - Penegak: F6.06.

- **NFR-PERF-04 — Ukuran UI dan render publik.** Halaman publik `Website`, `Blog`, dan `Repository` dirender di sisi server. Tabel besar di web dan mobile memakai virtualisasi baris.
  - Ukur: ukuran bundel per rute dan waktu render halaman publik.
  - Status: `TARGET`. Virtualisasi tabel mobile (`FlashList`) belum ada di `frontend/apps/mobile`.
  - Penegak: F5.05 (kinerja web).

- **NFR-DB-01 — Paginasi keyset di semua daftar besar.** Endpoint daftar memakai paginasi keyset berbasis `UUIDv7` dan tidak memakai `OFFSET` besar. Tidak ada query di dalam perulangan (N+1).
  - Ukur: `grep -rn "OFFSET" backend/crates/modules` harus kosong untuk daftar; uji jumlah query per permintaan.
  - Status: `TARGET`. Tipe `PaginatedResponse` dengan keyset sudah ada di `edutren-shared`. `OFFSET` masih dipakai di 3 berkas modul, dan 71 daftar masih memakai `LIMIT 200`.
  - Penegak: F4.01.

- **NFR-DB-02 — Partisi, indeks, dan tampilan terwujud.** Tabel transaksi besar dipartisi per periode. Laporan berat memakai materialized view yang diperbarui secara konkuren. Koneksi basis data dipoolingkan lewat PgBouncer.
  - Ukur: `\d+ <tabel>` menunjukkan partisi; `SELECT matviewname FROM pg_matviews` menunjukkan view; konfigurasi pooler ada di `infra/`.
  - Status: `TARGET`. Partisi hanya ada pada satu tabel audit (`PARTITION BY RANGE (created_at)`, migrasi `20261202000002_core_auth_modules_audit.sql`). Materialized view dan PgBouncer belum ada.
  - Penegak: F6.06 (penyetelan kapasitas).

## 4. Portabilitas dan Operasi (`NFR-PORT`)

- **NFR-PORT-01 — Satu basis kode untuk semua merek.** Aplikasi mobile tidak diduplikasi per klien white-label. Perbedaan merek datang dari manifes tenant dan aset yang diinjeksi di pipeline build.
  - Ukur: `frontend/apps/mobile` hanya satu aplikasi; manifes merek dibaca saat build.
  - Status: `TARGET`. Pipeline build merek belum ada.
  - Penegak: F2.09 (white-label), F5.04 (aplikasi mobile resmi).

- **NFR-PORT-02 — Kontrak API tunggal.** Backend menghasilkan spesifikasi OpenAPI 3.1 dan klien API dibangkitkan dari spesifikasi itu untuk web dan mobile.
  - Ukur: `python3 tools/analysis/gen_module_openapi.py --check` dan `python3 docs/system-analysis/specs/validate_manifests.py`.
  - Status: `DITEGAKKAN` sebagian. `utoipa` dipakai di backend dan paket `frontend/packages/api-client` ada. Keselarasan penuh antara spesifikasi dan klien belum diuji otomatis di CI.
  - Penegak: F7.01 (CI penuh).

- **NFR-PORT-03 — Kebutuhan server self-hosted minimum.** Bundel `infra/docker-compose.selfhosted.yml` berjalan pada 2 vCPU dan 4 GB RAM untuk sekitar 1.000 peserta didik.
  - Ukur: uji instalasi bersih dengan pemantauan RSS dan CPU.
  - Status: `TARGET`.
  - Penegak: F6.02 (Docker), F6.06 (kapasitas).
