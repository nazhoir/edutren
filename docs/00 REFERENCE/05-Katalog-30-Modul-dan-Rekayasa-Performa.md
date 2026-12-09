# Katalog Definitif 34 Modul (On/Off) & Rekayasa Performa Tinggi

Dokumen ini memastikan seluruh fitur Postren terbagi tegas ke dalam **34 modul murni dan independen** (dikelompokkan bersih berdasarkan jenis domainnya) yang pasti dapat diaktifkan maupun dinonaktifkan tanpa meninggalkan beban CPU/memori, didukung optimasi database PostgreSQL dan fondasi *reusable code* bebas duplikasi.

---

## 1. Mekanisme Pasang-Lepas Modul Dua Lapis (*Dual-Layer Modularity*)

Setiap modul dikemas sebagai crate Rust terpisah (`backend/crates/mod-*`) dan chunk antarmuka terpisah (*lazy-loaded route group*):

1. **Lapis Kompilasi (*Cargo Feature Flags*):** Administrator *Self-Hosted* yang ingin membangun binary khusus super mungil dapat mematikan fitur crate yang tidak pernah dipakai (contoh: mematikan `mod-siakad` untuk instalasi khusus SD/SMP). Secara bawaan, rilis resmi mengaktifkan ke-30 crate dalam satu binary tunggal.
2. **Lapis Runtime per Tenant (*Zero-Overhead Dormant State*):**
   - Status aktif modul per `foundation_id` / `institution_id` disimpan di tabel `core_workspace_modules` dan di-cache pada memori L1 (`Moka` TinyLFU, waktu baca `< 100 ns`).
   - **Saat Modul `OFF` (Nonaktif):**
     - **0 Beban Memori & Bundle Client:** SvelteKit (`apps/web`) dan Expo (`apps/mobile`) memuat halaman modul menggunakan `dynamic import()`. Kode JS/UI modul yang nonaktif tidak pernah diunduh atau dieksekusi di perangkat pengguna.
     - **0 Beban CPU Latar Belakang:** Penjadwal tugas berkala (*cron/worker*) hanya memindai ruang kerja yang menyalakan modul terkait.
     - **0 Kebocoran Endpoint:** Middleware `ModuleGuard` langsung menolak panggilan `/api/v1/<modul>/*` sebelum menyentuh database.
     - **Data Aman (*Non-Destructive*):** Menonaktifkan modul tidak menghapus data historis di database, sehingga aktivasi ulang berjalan instan.

---

## 2. Matriks Definitif 34 Modul Postren (Dikelompokkan Berdasarkan Jenis)

Seluruh modul berdiri di atas **`postren-core`** (Auth, Users, Yayasan/Lembaga, Profil Induk NIK, Apps Manager) dan **`postren-shared`** (pustaka bersama):

| No | Kode Modul | Crate Backend | Prasyarat Wajib (`depends_on`) | Jembatan Opsional (*Hooks* saat modul lain `ON`) |
| :---: | :--- | :--- | :--- | :--- |
| 1 | `invoicing` | `mod-invoicing` | `core` | `accounting` (jurnal piutang/kas), `wallet` (bayar tagihan & auto-debit saldo) |
| 2 | `accounting` | `mod-accounting` | `invoicing` | ISAK 35/SAK EP, Konsolidasi Yayasan, RAPBS, & toggle SPJ BOS (ARKAS/ERKAM) |
| 3 | `expenses` | `mod-expenses` | `employees` | `approvals` (validasi), `payroll` / `accounting` (pencairan) |
| 4 | `wallet` | `mod-wallet` | `core` | **Dompet Cashless (Kartu RFID/QR & Sidik Jari), Tabungan/Simpanan, & Bayar Tagihan**; terhubung ke `pos`, `invoicing`, `library` (denda), `id_cards`, & `accounting` |
| 5 | `pos` | `mod-pos` | `invoicing` | `inventory` (potong stok), `wallet` (bayar Cashless Kartu & Sidik Jari), `accounting` |
| 6 | `inventory` | `mod-inventory` | `core` | `approvals` (permintaan barang), `accounting` (valuasi HPP) |
| 7 | `assets` | `mod-assets` | `core` | `accounting` (penyusutan aset tetap), `approvals` (peminjaman) |
| 8 | `employees` | `mod-employees` | `core` | `approvals` (usulan SK Yayasan), `sign` (TTD SK/Kontrak), `id_cards` (kartu GTK) |
| 9 | `recruitment` | `mod-recruitment` | `employees` | `website` (tayang lowongan otomatis di halaman `/karir`) |
| 10 | `time_off` | `mod-time-off` | `employees` | `attendance` (status cuti), `academic` (pemicu Guru Pengganti) |
| 11 | `payroll` | `mod-payroll` | `employees`, `attendance`, `time_off` | `expenses` (reimburse), `accounting` (jurnal gaji & BPJS) |
| 12 | `appraisals` | `mod-appraisals` | `employees` | `academic` (umpan balik evaluasi pengajar/dosen) |
| 13 | `approvals` | `mod-approvals` | `core` | Dipakai bersama oleh SK GTK, Expenses, RAB, Aset, Kegiatan |
| 14 | `sign` | `mod-sign` | `core` | **Murni Tanda Tangan Online (E-Sign PDF SHA-256 & QR)** untuk semua modul |
| 15 | `letters` | `mod-letters` | `core` | Pembuat Surat Resmi, SK, & Perizinan; 1-klik kirim tanda tangan ke `sign` |
| 16 | `id_cards` | `mod-id-cards` | `core` | **Universal ID Card Studio** (editor 2 sisi CR80/kustom, E-Card, siklus RFID/QR) terintegrasi ke `students`, `employees`, `wallet`, `library`, `cbt`, & `sign` |
| 17 | `website` | `mod-website` | `core` | Menampilkan portal PPDB (`students`), Karir, Katalog Kursus, & `repository` |
| 18 | `blog` | `mod-blog` | `website` | SEO *sitemap* & publikasi berita kegiatan |
| 19 | `elearning` | `mod-elearning` | `core` | `teaching_modules` (tarik materi), `academic` (nilai tugas & remedial otomatis) |
| 20 | `cbt` | `mod-cbt` | `core` | `sign` (Berita Acara), `academic` (nilai ujian), `students` (tes PPDB), `id_cards` (kartu ujian) |
| 21 | `library` | `mod-library` | `core` | `invoicing`/`wallet` (denda), `academic` (bebas pustaka), `id_cards` (kartu perpus) |
| 22 | `students` | `mod-students` | `core` | **Buku Induk NIK + PPDB/PSB/PMB Hibrida** (Tersentral Yayasan & Terpisah Lembaga) |
| 23 | `attendance` | `mod-attendance` | `core` | Sidecar `face-recognition` (opsional *group photo*), `counseling` (alert alpa) |
| 24 | `academic` | `mod-academic` | `students`, `employees` | **Akademik & SIAKAD Adaptif 4 Rumpun:** Multi-Level/Peminatan/Rombel/Fakultas/Prodi, Multi-Kurikulum, Jadwal/Guru Pengganti, Penilaian, Multi-Rapor, KRS/KHS/BAP/Yudisium/SKPI, Bimbingan TA, & KKN/MBKM |
| 25 | `teaching_modules` | `mod-teaching-modules` | `academic` | **Modul Ajar 1-Klik + Fitur AI Generator** (draf Modul Ajar, LKPD, & soal `cbt`) -> terbit ke `elearning` |
| 26 | `counseling` | `mod-counseling` | `students` | Peringatan dini otomatis dari `attendance`, `academic`, & `student_affairs` |
| 27 | `student_affairs` | `mod-student-affairs` | `students` | Poin, SP (`letters`/`sign`), Ekskul (masuk Rapor/SKPI), OSIS/BEM, & E-Vote |
| 28 | `industry` | `mod-industry` | `students` | Mitra DU/DI (`sign`), Jurnal Harian PKL SMK, nilai ke `academic`, BKK |
| 29 | `boarding` | `mod-boarding` | `students` | Asrama (*Sakan*), Tahfidz & Kitab, Izin QR Gerbang, & Poskestren |
| 30 | `pddikti_connector`| `mod-pddikti` | `academic` | Sinkronisasi API Neo Feeder / EMIS Pendis + Ekspor/Impor Excel |
| 31 | `repository` | `mod-repository` | `academic` | **Institutional Repository** (OAI-PMH/Dublin Core, auto-ingest TA pasca yudisium) |
| 32 | `journal` | `mod-journal` | `core` | **Portal Jurnal Ilmiah** (OJS-style *double-blind peer review*, DOI Crossref, + sync OJS eksternal) |
| 33 | `quality_assurance`| `mod-qa-spmi` | `academic` | SPMI PPEPP (AMI/PTK/RTM) & Auto-Populasi LKPS dari `academic`/HR/LPPM/Accounting |
| 34 | `lppm_activities` | `mod-lppm` | `employees` | Hibah Penelitian/PkM, BKD SISTER, & LPJ Kegiatan masuk bukti `quality_assurance` |

---

## 3. Rekayasa Hemat Memori & CPU (*Ultra-Lean Runtime*)

1. **Allocator & Zero-Copy Streaming di Rust:**
   - Menggunakan global allocator **`mimalloc`** untuk meminimalkan fragmentasi memori dan menurunkan pemakaian RSS RAM di bawah beban konkurensi tinggi.
   - Impor/ekspor Excel ribuan baris dan pembuatan bundel PDF diproses secara **streaming per baris/halaman** (`tokio_stream` / *chunked writer*) sehingga memori tetap datar (`O(1)` per request) tanpa pernah memuat seluruh dataset ke RAM.
2. **Infrastruktur Adaptif Bertingkat (`lite` vs `scale`):**
   - **L1 In-Memory Cache (`Moka` TinyLFU):** Selalu aktif di dalam memori proses Rust untuk menyimpan status modul, izin RBAC, dan kamus istilah rumpun tanpa biaya jaringan.
   - **Profil `lite` (Server Kecil / Self-Hosted Hemat):** Menggabungkan `Moka` + PostgreSQL `LISTEN/NOTIFY` (invalidasi cache) + antrean kerja PostgreSQL `FOR UPDATE SKIP LOCKED` + penyimpanan disk lokal terenkripsi. Seluruh aplikasi berjalan nyaman tanpa perlu menyalakan container Redis maupun MinIO terpisah (**konsumsi RAM backend < 150-300 MB**).
   - **Profil `scale` (Cloud SaaS / Kampus & Yayasan Besar):** Mengaktifkan driver L2 **Redis** (sinkronisasi multi-node & antrean terdistribusi) serta **S3 / Cloudflare R2 / MinIO** tanpa mengubah satu baris pun kode modul bisnis.

---

## 4. Rekayasa Optimasi Database PostgreSQL

1. **Wajib *Keyset / Cursor Pagination* (`UUIDv7`):** Seluruh daftar besar menggunakan perbandingan indeks terurut `WHERE (id < $cursor) ORDER BY id DESC LIMIT $limit` yang berjalan konstan `O(log N)`, menggantikan `OFFSET` besar yang membebani CPU database.
2. **Nol Query `N+1`:** Dilarang mengeksekusi query SQL di dalam perulangan `for`. Penyisipan/pembaruan massal (seperti presensi 1 kelas atau generate tagihan 1.000 siswa) wajib menggunakan operasi himpunan tunggal berbasis `UNNEST($1::uuid[], $2::bigint[])` atau CTE.
3. **Partisi Tabel Otomatis (*Declarative Partitioning*):** Tabel bervolume tinggi (`edu_attendance_records`, `pos_orders`, `fin_journal_lines`, `core_audit_logs`) dipartisi berdasarkan rentang waktu (`PARTITION BY RANGE (created_at)` per bulan/semester) agar indeks tetap muat di RAM PostgreSQL.
4. **Partial & Covering Indexes + *Materialized Views*:** Indeks difokuskan pada baris aktif (`WHERE deleted_at IS NULL`) dengan klausa `INCLUDE (...)` untuk *Index-Only Scan*; laporan agregasi berat (Neraca Saldo `Accounting` dan tabel `LKPS` Akreditasi) menggunakan *Materialized Views* yang di-refresh secara `CONCURRENTLY`.

---

## 5. Arsitektur *Clean & Reusable Code* (Nol Duplikasi)

### 5.1 Shared Engines di Backend (`crates/postren-shared`)
Satu implementasi teruji dipakai ulang oleh seluruh 30 modul:
- **`SequenceNumberEngine`:** Penomoran otomatis berformat dinamis (dipakai Surat, SK, Faktur, Struk POS, Jurnal, Sertifikat, PISN, Nomor Pendaftaran).
- **`DocumentPdfQrEngine`:** Mesin pembangkit PDF, QR verifikasi, tanda tangan visual, dan tata letak kartu CR80 (dipakai Rapor, KHS, Slip Gaji, Surat `Sign`, E-Sertifikat, dan ID Card Studio).
- **`TabularStreamEngine`:** Pembaca/penulis streaming CSV & XLSX tervalidasi skema (dipakai impor Siswa/GTK, Soal CBT, Stok Opname, Ekspor Dapodik/EMIS/Neo Feeder/ARKAS).
- **`ApprovalBridge` & `AuditRecorder`:** Trait standar untuk menyambungkan modul mana pun ke mesin persetujuan `Approvals` dan pencatat audit `core_audit_logs`.

### 5.2 Shared Packages di Monorepo Frontend (`frontend/packages/*`)
- **`@postren/api-client`:** SDK HTTP & tipe TypeScript yang di-generate otomatis dari spesifikasi OpenAPI `utoipa` Rust (1 sumber kebenaran untuk SvelteKit Web & Expo Mobile).
- **`@postren/schemas`:** Skema validasi **Zod v4** bersama untuk formulir Web dan Mobile.
- **`@postren/i18n-terms`:** Mesin kamus istilah dinamis 4 rumpun lembaga (*Siswa / Santri / Peserta / Mahasiswa*).
- **`@postren/ui`:** Komponen antarmuka *reusable* berkinerja tinggi (Tabel *Virtualized* untuk ribuan baris tanpa lag DOM, *Form Builder*, *Approval Timeline*, *PDF/QR Viewer*).
