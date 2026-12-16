# Dokumentasi Sistem & Produk Edutren

Selamat datang di pusat dokumentasi rekayasa **Edutren** (Platform ERP Modular & Manajemen Lembaga Pendidikan Terpadu).

Edutren menggabungkan fleksibilitas **ERP Modular bergaya Odoo** (pilih dan aktifkan modul sesuai kebutuhan) dengan fitur mendalam untuk **Yayasan Pendidikan** (multi-unit) maupun **Lembaga Pendidikan Mandiri** (tanpa yayasan) lintas empat rumpun pendidikan: **Formal**, **Kepesantrenan & Diniyah**, **Non-Formal/Kursus**, serta **Perguruan Tinggi & Ma'had Aly**.

---

## Ringkasan Ekosistem Modul & Kebijakan Antarmuka

### 1. Katalog 34 Modul Murni Pilih-Sesuai-Kebutuhan (Ala Odoo)
- **Finance:** `Accounting` (ISAK 35, SAK EP, **RAPBS/RKAS**, & toggle **SPJ BOS** ARKAS/ERKAM), `Invoicing`, `Expenses`, `Wallet` (**Dompet Cashless Kartu RFID/QR & Biometrik Sidik Jari, Tabungan/Simpanan Pendidikan, & Bayar/Auto-Debit Tagihan**).
- **Operations & Facilities:** `Point of Sale (POS)` (Tunai, QRIS, Kartu & Sidik Jari via `Wallet`), `Inventory`, `Assets`.
- **Human Resources (SDM/GTK):** `Employees`, `Recruitment`, `Time Off`, `Payroll`, `Appraisals`.
- **Governance & Identity:** `Approvals`, `Sign` (**Murni Tanda Tangan Online / E-Sign PDF SHA-256**), `Letters` (Pembuat Surat & Perizinan), `ID Card Studio` (**Terpisah**, editor visual 2 sisi CR80/kustom, cetak massal, *E-Card*, terintegrasi ke `Students`, `Employees`, `Wallet`, `e-Perpus`, `CBT`, `Sign`).
- **Web, LMS, CBT, & Library:** `Website`, `Blog`, `LMS / E-Learning`, `CBT` (Bank Soal, Anti-Curang SEB, Mode Lokal LAN, Berita Acara), `e-Perpus`.
- **Education, Kesiswaan, Industri, BK, & Pesantren:** `Students` (**Buku Induk NIK + PPDB/PSB/PMB Hibrida**), `Attendance` (termasuk Absensi Wajah AI *Group Photo*), `Academic / SIAKAD` (Adaptif 4 Rumpun: Multi-Level/Peminatan/Rombel/Fakultas/Prodi, Multi-Kurikulum, Jadwal/Guru Pengganti, Penilaian, Multi-Rapor, KRS/KHS/BAP/Yudisium/SKPI, Bimbingan TA, & KKN/MBKM), `Teaching Modules` (**Modul Ajar 1-Klik + AI Generator**), `Counseling (BK)`, `Kesiswaan` (Poin, SP, Ekskul, OSIS/BEM, E-Vote), `Industri / DU-DI`, `Boarding & Pesantren`.
- **Ekstensi Khusus Perguruan Tinggi:** `Konektor Neo Feeder & EMIS Pendis`, `Repository` (OAI-PMH/Dublin Core), `Journal` (Portal Jurnal OJS-style/DOI), `Penjaminan Mutu SPMI/SPME`, `LPPM & Pelaporan Kegiatan`.

### 2. Kebijakan Platform Antarmuka Pengguna (UI) & Lisensi
- **Desktop Web Browser (`SvelteKit 5`):** **GRATIS** (mendukung skema *One-App-Free* di Cloud dan gratis di Self-Hosted Community; biaya langganan di Cloud hanya berlaku jika memasang kombinasi multi-modul ERP).
- **Mobile Android & iOS (`React Native / Expo`):** **BERBAYAR** (langganan add-on akses aplikasi mobile native resmi *Edutren Mobile*).
- **Custom Branding Mobile App (White-Label Android & iOS):** **BIAYA TAMBAHAN** (aplikasi mobile eksklusif dengan nama, logo, warna tema, dan publikasi Play Store / App Store atas nama Yayasan atau Lembaga sendiri).

### 3. Fleksibilitas Yayasan & Lembaga
Mendukung mode **Mandiri (`STANDALONE`)**, **Terkelola Yayasan (`MANAGED`)**, serta **Afiliasi / Penghubung (`AFFILIATED`)** dengan mekanisme gabung dan lepas dua arah tanpa kehilangan histori data.

---

## Mulai di Sini (Pengembang & AI Agent)

- [`AGENTS.md`](../AGENTS.md) : pintu masuk sesi kerja — konteks, aturan keras, urutan baca.
- [implementation-plan/](./implementation-plan/README.md) : rencana perbaikan M0–M11 (46 paket kerja), struktur target, standar teknis + templat, protokol kerja agent, [PROGRESS](./implementation-plan/PROGRESS.md), [DECISIONS](./implementation-plan/DECISIONS.md).
- [modules/](./modules/README.md) : **spesifikasi fungsional & UI 34 modul** (fitur, entitas & relasi, halaman, form & input, tombol, operasi massal, matriks CRUD, alur status, aturan, hak akses, gap) dengan status terhadap kode, ditambah [standar UI & CRUD bersama](./modules/00-standar-ui-crud.md). Lampiran tiap modul dibangkitkan dari kode.
- [system-analysis/](./system-analysis/SYSTEM_ANALYSIS.md) : hasil audit kode 2026-12-09 (katalog modul, alur bisnis, model data, peran & API, gap, kepatuhan aturan bisnis, inventaris endpoint, rancangan platform modul, manifest, modularitas DB, runtime Linux) dan [TASKS.md](./system-analysis/TASKS.md). Spesifikasi manifest ada di [specs/](./system-analysis/specs/README.md).

> **Catatan keakuratan:** dokumen di bawah (01–07, 00 REFERENCE) menggambarkan **rancangan produk**, bukan kondisi kode. Beberapa bagian tertinggal dari kode (mis. "19 modul" → aktual 34; prefiks tabel `hr_/fin_/gov_` → aktual `mod_`, `edu_`, dll.; "Transactional Domain Hooks" belum diimplementasikan). Bila bertentangan, ikuti kode, lalu `GUIDELINE.md` dan `docs/system-analysis/`.

## Peta Navigasi Dokumentasi

### 00 - Referensi Alur Domain (`00 REFERENCE`)
- [01-Alur Tambah GTK.md](./00%20REFERENCE/01-Alur%20Tambah%20GTK.md) : Atribut wajib GTK, validasi ijazah, variasi SK per mode lembaga, dan integrasi dengan modul `Employees`, `Recruitment`, `Approvals`, serta `Sign`.
- [02. Alur Tambah Siswa.md](./00%20REFERENCE/02.%20Alur%20Tambah%20Siswa.md) : **PPDB Hibrida** (Tersentral Yayasan dengan bundling & Pilihan 1/2 cadangan vs Terpisah per Lembaga), tes seleksi `E-Learning`, dan atribut 4 rumpun.
- [03-Kurikulum-Penilaian-BK-Rapor.md](./00%20REFERENCE/03-Kurikulum-Penilaian-BK-Rapor.md) : Cetak biru **Mesin Multi-Kurikulum Adaptif** (Merdeka/P5, PAUD, K13, Pesantren, Kursus SKKNI/CEFR, PT OBE/SKS, Kustom), **Penilaian & Remedial *E-Learning***, **Bimbingan Konseling (BK)**, **Multi-Rapor + Dispensasi**, Modul Ajar 1-klik, CBT Lokal LAN, Absensi Wajah AI, e-Perpus, Aset, Industri, & Kesiswaan/E-Vote.
- [04-Perguruan-Tinggi-SIAKAD-SPMI-Repository.md](./00%20REFERENCE/04-Perguruan-Tinggi-SIAKAD-SPMI-Repository.md) : Cetak biru **Rumpun Perguruan Tinggi & Ma'had Aly** (Multi-Fakultas/Jurusan/Prodi, SIAKAD, Bimbingan TA, KKN/MBKM, Konektor Neo Feeder PDDIKTI & EMIS Pendis, Website Repository OAI-PMH & Portal Jurnal OJS-style, Penjaminan Mutu SPMI/SPME Auto-Populasi LKPS, serta LPPM, BKD, & Pelaporan Kegiatan).
- [05-Katalog-30-Modul-dan-Rekayasa-Performa.md](./00%20REFERENCE/05-Katalog-30-Modul-dan-Rekayasa-Performa.md) : Daftar induk **34 Modul Independen (On/Off Zero-Overhead)**, arsitektur Cargo Workspace Multi-Crate, efisiensi RAM/CPU (`mimalloc` + L1 `Moka` + profil `lite`/`scale`), optimasi PostgreSQL (`UUIDv7` Keyset, Partisi, `UNNEST` tanpa N+1), serta fondasi *Shared Reusable Engines*.
- [06-Wallet-Cashless-dan-ID-Card-Studio.md](./00%20REFERENCE/06-Wallet-Cashless-dan-ID-Card-Studio.md) : Cetak biru modul independen **`wallet`** (Multi-Kantong Dompet Cashless vs Tabungan Ber-Target, Otorisasi Kartu RFID/QR & Biometrik Sidik Jari via `pos-hardware-bridge`, Bayar/Auto-Debit Tagihan, & Jurnal Liabilitas Dana Titipan) serta **`id_cards`** (Kartu Multi-Fungsi + Kartu Khusus Per Fungsi, Editor 2 Sisi, & *E-Card*).

### 01 - Bisnis (`01-business`)
- [brd.md](./01-business/brd.md) : *Business Requirements Document*, katalog modul ala Odoo (versi rancangan), mode tata kelola Yayasan-Lembaga, dan skema komersial Web Gratis vs Mobile Berbayar & *Custom Branding*.
- [business-process.md](./01-business/business-process.md) : Alur lintas modul (`Recruitment` -> `Employees` -> `Approvals` -> `Sign` -> `Payroll`, `Inventory` <-> `POS` <-> `Accounting`, `Website`/`E-Learning`, dan *Single Invoice*).
- [business-rules.md](./01-business/business-rules.md) : Aturan bisnis mengikat (`BR-ORG`, `BR-MOD`, `BR-IDN`, `BR-HR`, `BR-GOV`, `BR-ACA`, `BR-FIN`, `BR-OPS`).

### 02 - Produk (`02-product`)
- [prd.md](./02-product/prd.md) : Spesifikasi *Apps Manager*, rincian modul (versi rancangan), graf dependensi modul, bundel 4 rumpun lembaga, dan perbandingan saluran UI Web vs Mobile.
- [user-personas.md](./02-product/user-personas.md) : Sembilan persona pengguna lintas Yayasan, SDM, Akuntansi, Koperasi/Gudang, Asrama, Kursus Mandiri, Humas, Pengajar, dan Wali.
- [user-stories.md](./02-product/user-stories.md) : *User Stories* dan kriteria penerimaan untuk sistem modular, lisensi mobile/white-label, HR, Governance, Finance/POS/Inventory, CMS/LMS, dan Pendidikan.
- [roadmap.md](./02-product/roadmap.md) : Peta jalan pengembangan Fase 1 hingga Fase 4 (termasuk peluncuran Expo Mobile & pabrik otomasi *Custom Branding*).

### 03 - Kebutuhan Sistem (`03-requirements`)
- [functional-requirements.md](./03-requirements/functional-requirements.md) : Kebutuhan fungsional berkode (`FR-CORE`, `FR-MOD`, `FR-FIN`, `FR-OPS`, `FR-HR`, `FR-GOV`, `FR-WEB`, `FR-EDU`).
- [non-functional-requirements.md](./03-requirements/non-functional-requirements.md) : Standar keamanan gating modul & mobile, segel SHA-256 `Sign`, presisi atomik dompet/stok, SSR SEO `Website`, dan arsitektur tunggal *white-label* Expo.
- [srs.md](./03-requirements/srs.md) : Spesifikasi perangkat lunak induk, diagram ekosistem Web + Mobile, matriks RBAC lintas modul, *state machine*, dan matriks ketertelusuran.

### 04 - Arsitektur Teknis (`04-architecture`)
- [system-architecture.md](./04-architecture/system-architecture.md) : Arsitektur *Module Registry & Transactional Domain Hooks* di Rust, struktur monorepo (`apps/web` SvelteKit + `apps/mobile` Expo), dan *ClientEntitlementGuard*.
- [database-design.md](./04-architecture/database-design.md) : ERD dan spesifikasi tabel PostgreSQL 17 untuk seluruh kelompok modul (`core_`, `hr_`, `gov_`, `fin_`, `inv_`, `pos_`, `cms_`, `lms_`, `edu_`).
- [api-design.md](./04-architecture/api-design.md) : Kontrak REST API (`/api/v1`), header `X-Client-Platform` & `X-Brand-App-Id`, kode galat lisensi/modul, dan katalog endpoint per modul (versi rancangan).

### 05 - Pengembangan (`05-development`)
- [setup-guide.md](./05-development/setup-guide.md) : Panduan instalasi lokal untuk Rust API, SvelteKit Web, dan React Native / Expo (termasuk simulasi lokal `BRAND_TENANT_SLUG`).
- [coding-standards.md](./05-development/coding-standards.md) : Aturan isolasi kode antar-modul opsional, Svelte 5 Runes, dan larangan nilai merek statis pada komponen Expo agar siap *white-label*.
- [git-workflow.md](./05-development/git-workflow.md) : Konvensi komit seluruh modul, aturan migrasi non-destruktif, serta strategi rilis OTA EAS Update vs binary toko aplikasi.

### 06 - Pengujian (`06-testing`)
- [test-plan.md](./06-testing/test-plan.md) : Strategi pengujian matriks kombinasi modul, konkurensi database, Playwright (Web), dan Maestro (Expo Mobile).
- [test-cases.md](./06-testing/test-cases.md) : Skenario kasus uji (`TC-MOD`, `TC-HR`, `TC-GOV`, `TC-OPS`, `TC-FIN`, `TC-WEB`, `TC-EDU`).

### 07 - Deployment & Infrastruktur (`07-deployment`)
- [infrastructure.md](./07-deployment/infrastructure.md) : Topologi Cloud SaaS, pemisahan bucket privat vs publik CDN, layanan Push FCM/APNs, dan spesifikasi server Self-Hosted.
- [deployment-guide.md](./07-deployment/deployment-guide.md) : Panduan deployment Docker, routing domain kustom modul `Website`, serta rilis *Edutren Mobile* & *Custom Branding* via EAS.
- [ci-cd-pipeline.md](./07-deployment/ci-cd-pipeline.md) : Empat workflow GitHub Actions termasuk pabrik kompilasi otomatis `whitelabel-mobile-factory.yml`.

### Task (`docs/UNIXTIME_NAMA_TUGAS.md`)
- [1796811624_WP11_IZIN_DAN_KONTEKS_PORTAL.md](./1796811624_WP11_IZIN_DAN_KONTEKS_PORTAL.md) : Model `Permission` + `require_permission`, `RouteAudience` staff/portal pada `module_guard`, tabel role→izin diuji identik dengan dokumen, harness 12 kasus peran.
- [1796810080_WP05_HUTANG_FK_DAN_LINT_DB.md](./1796810080_WP05_HUTANG_FK_DAN_LINT_DB.md) : Daftar hutang modularitas DB dibekukan (45 FK, 21 SQL lintas modul) + lint DB di CI (`db_lint.py`).
- [1796810079_WP04_DOKUMENTASI_DAN_MANIFEST.md](./1796810079_WP04_DOKUMENTASI_DAN_MANIFEST.md) : Sinkronisasi GLOSARIUM/BRD/PRD/SRS/dokumen arsitektur ke 34 kode modul; lokasi tetap dan kebijakan versi skema manifest v1.
- [1796809735_WP03_SWAGGER_HEADER_BATAS_BODY.md](./1796809735_WP03_SWAGGER_HEADER_BATAS_BODY.md) : Swagger hanya non-produksi, batas body 2 MiB, timeout 60 dtk, header keamanan gateway dan web.
- [1796809734_WP02_BASELINE_DAN_CI.md](./1796809734_WP02_BASELINE_DAN_CI.md) : Baseline build/test (133 test lulus, 36 migrasi), CI audit/analisis/smoke, gerbang guard endpoint tulis.
- [1796808022_WP01_GITIGNORE_RAHASIA_ARTEFAK.md](./1796808022_WP01_GITIGNORE_RAHASIA_ARTEFAK.md) : `.gitignore` root, gitleaks, rotasi rahasia, pemindahan artefak, dan inisialisasi git.
- [1796794066_FASE6_PEMASANG_OFFLINE_WEB_DAN_MODUL.md](./1796794066_FASE6_PEMASANG_OFFLINE_WEB_DAN_MODUL.md) : Pemasang satu perintah + bundel offline (image API+web), layanan web dalam Compose dengan proksi `/api/v1`, modul lepas-pasang tanpa akses server, dan bundel mobile 2,51 MB.
- [1796787836_FASE6_SPLASH_MEREK_DAN_OTA.md](./1796787836_FASE6_SPLASH_MEREK_DAN_OTA.md) : Splash merek dengan aset bawaan dan OTA per merek via `runtimeVersion` + channel `brand-<slug>`.
- [1796787589_FASE5_6_SSR_PUBLIK_DAN_UI_OPERASIONAL.md](./1796787589_FASE5_6_SSR_PUBLIK_DAN_UI_OPERASIONAL.md) : SSR situs publik SvelteKit (`/situs/{slug}`), layar operasional web/mobile untuk cutoff payroll, jurnal balik, dan dispatch feeder.
- [1796787209_FASE5_6_TRANSPORT_FEEDER_GERBANG_RILIS.md](./1796787209_FASE5_6_TRANSPORT_FEEDER_GERBANG_RILIS.md) : Transport feeder PDDIKTI dengan retry, build/run image backend (169 MB, healthy), uji beban k6 penuh, dan waiver rilis.
- [1796782893_PENUTUPAN_GAP_FASE1_3.md](./1796782893_PENUTUPAN_GAP_FASE1_3.md) : `person_id` lintas employees/students/applicants, cuti ke presensi `LEAVE`, `cutoff_date` payroll, versi/token/validitas kartu, dan jurnal balik.
- [1796781803_FASE6_RILIS_PRODUKSI.md](./1796781803_FASE6_RILIS_PRODUKSI.md) : Konfigurasi Expo dinamis multi-merek, workflow pabrik white-label, bundel Docker self-hosted/SaaS, gate RAM 350 MB, dan skrip beban k6.
- [1796781802_FASE5_PT_WEBSITE_PDDIKTI_REPOSITORY_JURNAL_SPMI_LPPM.md](./1796781802_FASE5_PT_WEBSITE_PDDIKTI_REPOSITORY_JURNAL_SPMI_LPPM.md) : Website/blog + kanal publik, konektor PDDIKTI terenkripsi, repository OAI-PMH, jurnal double-blind, SPMI/LKPS, LPPM/BKD, dan SIAKAD PT.
- [1796781801_FASE4_BK_KESISWAAN_INDUSTRI_PERPUSTAKAAN_ASRAMA.md](./1796781801_FASE4_BK_KESISWAAN_INDUSTRI_PERPUSTAKAAN_ASRAMA.md) : BK, kesiswaan & E-Vote, industri/DU-DI, e-Perpus, boarding/pesantren, plus sidecar CBT LAN dan face recognition.
- [1796779819_FASE4_JADWAL_NILAI_LMS_CBT.md](./1796779819_FASE4_JADWAL_NILAI_LMS_CBT.md) : Jadwal anti-bentrok (`EXCLUDE int4range`), komponen nilai + log remedial, rapor + dispensasi, LMS kelas harian, modul ajar `DRAFT→PUBLISHED`, dan CBT `ONLINE`/`LAN_SYNC`.
- [1796753592_FASE4_MESIN_KURIKULUM.md](./1796753592_FASE4_MESIN_KURIKULUM.md) : `cur_curricula` multi-framework + `grading_scale_config` JSONB, penautan `curriculum_id` pada rombel, endpoint `/academic/curricula`.
- [1796752404_FASE4_STRUKTUR_INTI_MOD_ACADEMIC.md](./1796752404_FASE4_STRUKTUR_INTI_MOD_ACADEMIC.md) : Fase 4 dimulai — `mod-academic` (periode, tingkat, peminatan, rombel, keanggotaan), invarian database, migrasi, dan bukti smoke test HTTP.
- [1796751847_PERBAIKAN_GAP_BACKEND.md](./1796751847_PERBAIKAN_GAP_BACKEND.md) : Idempotensi selektif, siklus `REVISION_REQUESTED` + resubmit, endpoint branding mobile, perbaikan masking IP, dan migrasi pendukung.
- [1796751846_UPGRADE_DEPENDENSI_FRONTEND.md](./1796751846_UPGRADE_DEPENDENSI_FRONTEND.md) : Upgrade dependency `frontend/` ke versi terbaru yang kompatibel, penyesuaian Vite/Turbo/Expo, dan bukti gate.

### Dokumentasi Root
- [DESIGN.md](../DESIGN.md) : arah visual + arsitektur sistem dan riwayat keputusan desain.
- [GLOSARIUM.md](../GLOSARIUM.md) : daftar istilah produk, domain, database, API, dan proses.
- [GUIDELINE.md](../GUIDELINE.md) : standar coding, migrasi, API, keamanan, dependency, gate pengujian, dan aturan dokumentasi.
