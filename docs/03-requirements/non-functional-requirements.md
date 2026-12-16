# Kebutuhan Non-Fungsional (Non-Functional Requirements) - Edutren

Dokumen ini menetapkan standar teknis keamanan, integritas modular, performa, kualitas aplikasi Web & Mobile (Expo), serta portabilitas infrastruktur Edutren.

---

## 1. Keamanan, Isolasi Tenant, & Gating Modul (`NFR-SEC`)

- **NFR-SEC-01 (Isolasi Multi-Tenant Berlapis):** Seluruh tabel data operasional dilindungi klausa konteks di layanan Rust dan *Row-Level Security* (RLS) PostgreSQL berdasarkan `institution_id` dan `foundation_id` sehingga kebocoran data lintas organisasi tertutup rapat.
- **NFR-SEC-02 (Penegakan Runtime Modul & Platform Client):**
  - Panggilan ke endpoint API milik modul yang belum dipasang pada ruang kerja aktif wajib ditolak di tingkat middleware dengan kode `403 MODULE_NOT_ENABLED`.
  - Panggilan API menggunakan kredensial aplikasi native Android/iOS (`X-Client-Platform: ios | android`) wajib memverifikasi token *entitlement* langganan Mobile milik ruang kerja terkait (serta kecocokan `X-Tenant-Brand-Id` untuk aplikasi *Custom Branding*).
- **NFR-SEC-03 (Kriptografi Kredensial, PIN, & Dokumen *Sign*):**
  - Kata sandi akun dan PIN kartu RFID wajib di-hash dengan **Argon2id**.
  - Pada aplikasi mobile React Native / Expo, token sesi wajib disimpan di ruang terenkripsi perangkat (**iOS Keychain** / **Android Keystore** via `expo-secure-store`), bukan di `AsyncStorage` biasa.
  - Dokumen PDF yang selesai ditandatangani pada modul `Sign` wajib disegel dengan nilai hash **SHA-256** beserta catatan waktu dan jejak IP yang tidak dapat diubah.
- **NFR-SEC-04 (Keamanan Berkas Privat vs Aset Publik):** Berkas sensitif (SK, ijazah, KK, bukti nota `Expenses`, lampiran pelamar `Recruitment`) disimpan pada bucket privat S3/MinIO dengan *Presigned URL* berumur maksimal 10 menit, terpisah dari bucket aset publik untuk halaman `Website` dan `Blog`.

---

## 2. Integritas Transaksi Keuangan, Stok, & Audit (`NFR-INT`)

- **NFR-INT-01 (Presisi Bilangan Bulat Mata Uang):** Seluruh nominal pada `Invoicing`, `Accounting`, `POS`, `Expenses`, dan `Payroll` wajib menggunakan bilangan bulat `BIGINT` tanpa tipe *floating-point* (`f32`/`f64`).
- **NFR-INT-02 (Penguncian Atomik Dompet & Persediaan):** Pemotongan saldo Dompet Santri dan pengurangan stok barang fisik `Inventory` saat transaksi `POS` wajib berjalan dalam transaksi `ACID` menggunakan `SELECT ... FOR UPDATE` guna mencegah saldo minus maupun stok minus saat terjadi beban puncak serentak.
- **NFR-INT-03 (Idempotensi Lintas Kanal):** Seluruh mutasi pembayaran, tap kartu RFID, sinkronisasi klaim `Expenses` dari mobile, dan *webhook* Payment Gateway wajib menyertakan `Idempotency-Key` unik.
- **NFR-INT-04 (Audit Log Tak Terhapuskan):** Seluruh tindakan persetujuan `Approvals`, pembubuhan `Sign`, perubahan skema gaji `Payroll`, penyesuaian stok opname `Inventory`, dan jurnal koreksi `Accounting` terekam permanen di tabel `audit_logs` (*append-only*).

---

## 3. Efisiensi Memori, CPU, Database, & Skalabilitas (`NFR-PERF` & `NFR-DB`)

- **NFR-PERF-01 (Anggaran Memori & CPU Ultra-Rendah):**
  - Backend Rust menggunakan global allocator **`mimalloc`** dan cache memori dalam proses (**`Moka` TinyLFU** L1 cache `< 100 ns`). Pada profil deployment `lite` (tanpa Redis/MinIO terpisah), proses `edutren-server` wajib menjaga jejak memori idle di bawah **150 MB RAM** dan beban kerja aktif 1.000 pengguna di bawah **350 MB RAM**.
  - Modul yang berstatus `OFF` pada suatu ruang kerja wajib memiliki **0 beban CPU latar belakang** (tidak ada cron/worker yang memindai modul tersebut) dan **0 ukuran unduhan JS** di sisi client berkat pemisahan bundel dinamis (*lazy-loaded chunks*).
- **NFR-PERF-02 (Streaming I/O Konstan Memori):** Impor/ekspor Excel ribuan baris, ekspor pelaporan pemerintah, dan pencetakan bundel PDF wajib diproses secara *streaming* per blok/baris sehingga konsumsi RAM tidak pernah melonjak sebanding ukuran berkas.
- **NFR-PERF-03 (Target Latensi API):** Pembacaan daftar berbasis indeks dan transaksi tap `POS` selesai di bawah **100-150 ms** (p95); tugas massal dijalankan asinkron melalui antrean worker (`Redis` pada profil `scale` atau PostgreSQL `FOR UPDATE SKIP LOCKED` pada profil `lite`).
- **NFR-PERF-04 (SSR Publik & Virtualisasi Tabel UI):** Halaman publik `Website`, `Blog`, dan `Repository` dirender via SSR; sedangkan tabel bervolume besar di Web (`@edutren/ui`) dan Mobile (`FlashList`) menggunakan virtualisasi baris agar CPU peramban/ponsel tetap ringan.
- **NFR-DB-01 (Wajib Keyset/Cursor Pagination & Nol N+1):** Seluruh endpoint daftar besar wajib menggunakan *Keyset Pagination* berbasis `UUIDv7` (`WHERE id < $cursor`, tanpa `OFFSET` besar); eksekusi query SQL di dalam perulangan kode aplikasi (`N+1 query`) dilarang keras dan wajib diganti batching `UNNEST` / `JOIN`.
- **NFR-DB-02 (Partisi Tabel, Indeks Parsial, & Materialized Views):** Tabel transaksi/log masif (`edu_attendance_records`, `pos_orders`, `fin_journal_lines`, `core_audit_logs`) dipartisi per periode (`PARTITION BY RANGE`); laporan berat (Neraca Saldo & LKPS Akreditasi) menggunakan *Materialized Views* yang diperbarui secara `CONCURRENTLY` serta *Prepared Statement Cache* SQLx + `PgBouncer`.

---

## 4. Otomasi *Custom Branding* & Portabilitas Infrastruktur (`NFR-PORT`)

- **NFR-PORT-01 (Konfigurasi Tunggal Multi-Brand pada Mobile):** Kode sumber `frontend/apps/mobile` dilarang menduplikasi repositori per klien *white-label*; pembedaan merek dilakukan murni melalui injeksi berkas manifes tenant (`app.config.ts` dinamis + aset merek) pada pipeline **EAS Build / CI** sehingga perbaikan bug langsung dinikmati oleh aplikasi resmi maupun seluruh aplikasi *Custom Branding*.
- **NFR-PORT-02 (Kontrak API Tunggal untuk Web & Mobile):** Backend Rust menghasilkan spesifikasi **OpenAPI 3.1** otomatis (`utoipa`), yang dipakai bersama untuk membangkitkan tipe data dan klien API di workspace bersama `frontend/packages/api-client`, menjamin keselarasan 100% antara SvelteKit Web dan Expo Mobile.
- **NFR-PORT-03 (Efisiensi Server Self-Hosted):** Bundel Docker Compose edisi Self-Hosted tetap mampu berjalan pada server berkapasitas minimal **2 vCPU dan 4 GB RAM** untuk skala hingga 1.000 peserta didik, karena modul yang tidak dipasang tidak membebani antrean pemrosesan latar belakang.
