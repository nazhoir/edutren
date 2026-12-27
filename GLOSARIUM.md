# Glosarium Edutren

Daftar istilah yang dipakai di dokumen, source code, database, dan API Edutren. Definisi di sini adalah rujukan tunggal; jika sebuah istilah dipakai berbeda di kode, dokumentasi ini yang diperbaiki atau kodenya yang diselaraskan.

Aturan penambahan: tambahkan istilah baru saat muncul di kode/dokumen, satu baris definisi, tanpa menghapus istilah lama yang masih relevan.

## 1. Produk & Organisasi

| Istilah | Definisi |
|---|---|
| **Edutren** | Nama produk: platform ERP modular + manajemen lembaga pendidikan. |
| **Apps Manager** | Layar/registry tempat pengguna mengaktifkan modul yang dibutuhkan (ala Odoo, on/off). |
| **Yayasan** | Badan penyelenggara yang menaungi beberapa lembaga. |
| **Lembaga** | Unit pendidikan (sekolah, pesantren, kursus, kampus) di bawah yayasan atau berdiri sendiri. |
| **Tenant** | Baris organisasi pemilik data yang dipakai RLS. Tidak ada tabel `core_tenants` (nama itu hanya muncul di nama berkas migrasi lama); tenancy aktual disimpan di `core_foundations` dan `core_institutions` dengan kolom `scope_type`/`scope_id`. |
| **Context Switcher** | Mekanisme memilih konteks aktif (yayasan/lembaga, peran) setelah login. |
| **`STANDALONE`** | Mode lembaga mandiri tanpa yayasan; satu-satunya lembaga di instalasinya. |
| **`MANAGED`** | Mode lembaga di bawah Yayasan pada instalasi Yayasan. Seluruh datanya terikat ke Yayasan (K-67). Hanya ada dua mode: `STANDALONE` dan `MANAGED`. |
| **Ruang kerja / instalasi** | Satu instalasi Edutren melayani satu ruang kerja: satu Yayasan (dengan lembaga di bawahnya tanpa batas) atau satu lembaga mandiri (K-67). Dalam kode, "ruang kerja aktif" juga berarti konteks Yayasan/lembaga yang sedang dipilih pengguna. |
| **Ekspor/impor arsip lembaga** | Cara lembaga keluar dari instalasi Yayasan: Yayasan mengekspor arsip lembaga, lembaga mengimpornya ke instalasi mandiri baru (K-67 butir 5, F2.03–F2.04). |
| **Rumpun** | Kelompok jenis pendidikan: Formal, Kepesantrenan & Diniyah, Non-Formal/Kursus, Perguruan Tinggi & Ma'had Aly. |
| **Modul** | Unit fitur yang bisa diaktifkan/dinonaktifkan; di backend berupa **63 kode modul** (`ModuleCode`: 5 Inti + 58 Plugin) dalam **38 crate `mod-*`** (ditambah 4 manifest `platform` internal: `files`, `notifications`, `payments_gateway`, `webhooks` sehingga total **67** entri di `module_manifests.json`). Sepuluh crate melayani lebih dari satu modul (`mod-academic`, `mod-boarding`, `mod-cbt`, `mod-integrations`, `mod-invoicing`, `mod-qa`, `mod-services`, `mod-students`, `mod-wallet`, `mod-website`). Semua modul gratis (K-67). |
| **Copot vs nonaktifkan** | *Copot* menghapus modul dari ruang kerja dan hanya boleh bila modul belum punya data; *nonaktifkan* menyembunyikan menu dan menolak akses tetapi menyimpan data (K-67 butir 8). |
| **Zero-Overhead** | Prinsip modul nonaktif tidak memuat route, tabel, maupun memori tambahan. |
| **Aplikasi mobile resmi** | Aplikasi Edutren dari toko aplikasi, gratis untuk semua instalasi, tanpa header merek (D-08). |
| **White-Label / Custom Branding** | Aplikasi mobile dengan nama, logo, warna, dan bundle id milik yayasan/lembaga; dijual sebagai layanan tambahan aplikasi mobile (UI kustom, publikasi di akun Play Store lembaga). |
| **Merek aplikasi** | Nama, warna, logo, dan ikon lembaga yang diatur di dashboard Edutren dan diterima instalasi lewat lisensi (K-74). Tampil di aplikasi resmi, halaman masuk web, dan PWA. |
| **Gerbang merek** | Pemeriksaan di ekstraktor `AuthContext` bahwa header `x-tenant-brand-id`/`x-brand-app-id` aplikasi white-label cocok dengan `core_mobile_brand_configs.brand_slug` (baris `store_app`) ruang kerja aktif; gagal → `403 BRAND_TENANT_MISMATCH`. |
| **Token lisensi** | Token gratis PASETO `v4.public` (Ed25519) dari dashboard Edutren, wajib saat membuat Yayasan/lembaga mandiri, diaktifkan untuk satu instalasi dan melapor harian (K-46, K-47). |
| **Dashboard Edutren** | Aplikasi `dash.edutren.com` (repo `edutren-website`) tempat pendaftar membuat token lisensi; API-nya di `api.edutren.com`. |
| **Brand Tenant Slug** | Kunci identitas merek (`BRAND_TENANT_SLUG`) untuk memilih konfigurasi branding mobile. |
| **`core_mobile_brand_configs`** | Tabel konfigurasi branding aplikasi mobile (nama tampilan, warna primer, aset ikon/splash, package/bundle id, versi terbaru Android/iOS). |
| **E-Card** | Kartu identitas digital yang dirender di aplikasi mobile. |
| **ID Card Studio** | Modul `mod-id-cards`: editor kartu 2 sisi (CR80/kustom), cetak massal, siklus RFID/QR. |

## 2. Domain Pendidikan

| Istilah | Definisi |
|---|---|
| **GTK** | Guru dan Tenaga Kependidikan. |
| **Buku Induk** | Basis data induk siswa/GTK beserta atribut identitas (termasuk NIK). |
| **NIK** | Nomor Induk Kependudukan, identitas 16 digit. |
| **PPDB / PSB / PMB** | Penerimaan Peserta Didik Baru / Peserta Didik Baru / Peserta Mahasiswa Baru. |
| **PPDB Hibrida** | PPDB tersentral yayasan (bundling + pilihan cadangan) atau terpisah per lembaga. |
| **Rombel** | Rombongan belajar (kelas). Di kode: `edu_study_groups`. |
| **Periode Akademik** | Rentang tahun ajaran/semester (`edu_academic_periods`); hanya satu yang `is_active` per workspace dan menjadi acuan rombel serta rapor. |
| **Tingkat (Grade Level)** | Level/kelas tanpa rombel: VII, VIII, Level A1, Semester 1 (`edu_grade_levels`, berurutan lewat `sequence`). |
| **Peminatan (Specialization)** | Jurusan/program khusus seperti RPL, Tahfidz, Bilingual (`edu_specializations`, kode unik per workspace). |
| **Rombel Induk (`PRIMARY_HOMEROOM`)** | Rombel utama siswa pada satu periode. Maksimal satu per siswa per periode, ditegakkan `uq_edu_study_group_primary`. |
| **Moving Class (`ELECTIVE_MOVING_CLASS`)** | Rombel lintas kelas untuk mapel pilihan; siswa boleh mengikuti banyak moving class dalam periode yang sama. |
| **`primary_period_id`** | Kolom `edu_study_group_memberships` yang hanya diisi untuk rombel induk; dipakai partial unique index untuk invarian satu rombel induk per periode. |
| **Kurikulum (`cur_curricula`)** | Satu kerangka kurikulum milik workspace, mis. "Kurikulum Merdeka 2026" atau "KMI Gontor". Nama unik per workspace. |
| **`framework_type`** | Jenis kerangka kurikulum: `MERDEKA`, `PAUD`, `K13`, `PESANTREN_KMI`, `PESANTREN_SALAF`, `SKKNI_COURSE`, `OBE_HIGHER_ED`, `CUSTOM`. |
| **`grading_scale_config`** | JSONB pengaturan skala penilaian per kurikulum (mis. ambang ketuntasan); harus objek JSON, default `{}`. |
| **`curriculum_id` (rombel)** | Penautan rombel ke kurikulum yang dipakainya; `NULL` berarti rombel belum ditautkan dan tidak boleh ditebak oleh modul penilaian. |
| **Kurikulum Merdeka / P5** | Kerangka kurikulum nasional beserta Proyek Penguatan Profil Pelajar Pancasila. |
| **K13** | Kurikulum 2013. |
| **OBE / SKS** | Outcome-Based Education dan Satuan Kredit Semester (perguruan tinggi). |
| **Jadwal Pelajaran (`edu_schedules`)** | Slot mapel per rombel per hari. Jam disimpan sebagai menit (`starts_minute`/`ends_minute`) agar bisa diindeks, dan bentrok guru/rombel ditolak `EXCLUDE` range. |
| **Anti-Bentrok Jadwal (`EXCLUDE int4range`)** | Constraint `ex_edu_schedule_teacher` dan `ex_edu_schedule_group`: dua slot pada hari yang sama tidak boleh beririsan jam, termasuk bersinggungan sebagian. |
| **Jadwal Pengganti (`edu_schedule_substitutions`)** | Penetapan guru pengganti untuk satu jadwal pada satu tanggal; unik per jadwal+tanggal. |
| **Komponen Penilaian (`grd_components`)** | Butir nilai dalam satu mapel/rombel (mis. "UH 1") dengan bobot, KKTP, dan kebijakan remedial (`HIGHEST`/`CAPPED_KKM`/`AVERAGE`). |
| **Log Remedial (`grd_remedial_logs`)** | Jejak audit setiap perubahan nilai siswa: nilai lama, nilai baru, dan catatan. Ditulis otomatis dalam transaksi yang sama saat nilai diperbarui. |
| **Format Rapor** | Enam format resmi: `ACADEMIC`, `P5_PROJECT`, `PESANTREN_TAHFIDZ`, `PAUD_NARRATIVE`, `COURSE_PROGRESS`, `HIGHER_ED_KHS`. |
| **Dispensasi Rapor (`rpt_dispensations`)** | Pengecualian resmi pada satu rapor (alasan + `valid_until`), maksimal satu per rapor. |
| **Modul Ajar (`cur_teaching_modules`)** | Dokumen ajar guru dengan alur `DRAFT → SUBMITTED → APPROVED → PUBLISHED`; publikasi menyalin isi ke `lms_lessons` pada course dengan mapel yang sama. |
| **Course LMS (`lms_courses`)** | Ruang kelas digital satu rombel + satu mapel; menampung pengumuman, materi, tugas, dan kuis. |
| **Sesi Ujian (`cbt_exam_sessions`)** | Pelaksanaan satu ujian untuk satu rombel; status `SCHEDULED`/`OPEN`/`CLOSED` menjadi gerbang siswa memulai percobaan. |
| **Anti-Curang CBT (`cbt_anti_cheat_events`)** | Catatan kejadian mencurigakan (mis. pindah tab) pada satu percobaan siswa sebagai bahan berita acara. |
| **Rapor / Multi-Rapor** | Laporan hasil belajar; "multi" karena beberapa format kurikulum dapat hidup bersamaan. |
| **Dispensasi** | Pengecualian aturan (mis. kenaikan kelas/rapor) yang dicatat resmi. |
| **BK** | Bimbingan Konseling (`mod-counseling`). |
| **LMS / E-Learning** | Learning Management System untuk materi, tugas, dan remedial. |
| **CBT** | Computer Based Test (`mod-cbt`): bank soal, anti-curang, mode lokal. |
| **SEB** | Safe Exam Browser, pembatas lingkungan ujian. |
| **e-Perpus** | Perpustakaan digital (`mod-library`): ISBN/DDC, sirkulasi, bebas pustaka. |
| **SPMI / SPME** | Sistem Penjaminan Mutu Internal / Eksternal. |
| **AMI** | Audit Mutu Internal; satu siklus punya status `PLANNED`/`RUNNING`/`CLOSED` (`qa_ami_cycles`). |
| **Temuan AMI (`KTS`/`OB`)** | Ketidaksesuaian (KTS) atau observasi (OB) hasil audit, ditutup lewat PTK. |
| **PTK** | Permintaan Tindakan Koreksi atas temuan AMI; diverifikasi auditor tepat sekali. |
| **RTM** | Rapat Tinjauan Manajemen; notulen dan daftar hadir disimpan per siklus. |
| **LKPS** | Laporan Kinerja Program Studi (auto-populasi untuk SPME). |
| **BKD** | Beban Kinerja Dosen per periode; satu baris per dosen+periode (`lppm_bkd_summaries`) dan membawa `sister_payload` untuk ekspor. |
| **PDDIKTI** | Pangkalan data pendidikan tinggi nasional. |
| **Neo Feeder** | API pelaporan PDDIKTI. |
| **EMIS Pendis** | Sistem informasi Kementerian Agama untuk madrasah/pesantren. |
| **OAI-PMH / Dublin Core** | Protokol dan format metadata untuk repository institusi. |
| **Embargo Repository** | Penundaan akses berkas karya ilmiah sampai `embargo_until`; berkas berembargo wajib bertanggal. |
| **Ingest Tugas Akhir** | Penyalinan metadata `pt_theses` menjadi item repository; unik per tugas akhir (`uq_repo_thesis`). |
| **OJS / DOI** | Open Journal Systems dan Digital Object Identifier untuk portal jurnal. |
| **PKL / DU-DI** | Praktik Kerja Lapangan dan Dunia Usaha/Dunia Industri. |
| **BKK** | Bursa Kerja Khusus. |
| **SKPI** | Surat Keterangan Pendamping Ijazah. |
| **KRS / KHS / BAP** | Kartu Rencana Studi / Kartu Hasil Studi / Berita Acara Perkuliahan. |
| **Fakultas / Prodi / Peminatan (PT)** | Struktur akademik perguruan tinggi pada tabel `pt_faculties`, `pt_study_programs`, `pt_concentrations`; terpisah dari tabel `edu_*` rumpun sekolah. |
| **MBKM / RPL** | Merdeka Belajar Kampus Merdeka dan Rekognisi Pembelajaran Lampau; konversi SKS wajib berbukti sebelum `APPROVED`. |
| **Yudisium** | Penetapan kelulusan mahasiswa; mensyaratkan tugas akhir berstatus `GRADUATED` dan menulis `skpi` JSONB. |
| **KKN** | Kuliah Kerja Nyata: batch, posko desa, dan log harian berkoordinat (lintang -90..90, bujur -180..180). |
| **Telaah Samar Ganda (Double-Blind)** | Peninjau jurnal tidak melihat identitas penulis; paket review menyembunyikan `author`. |
| **Pre-flight Job Feeder** | Pemeriksaan baris sebelum push ke Neo Feeder: baris tanpa `local_uuid` atau tanpa pemetaan menggagalkan job (`FAILED`). |
| **OSIS / BEM / OPPM** | Organisasi siswa/mahasiswa/pesantren. |
| **E-Vote** | Pemilihan elektronik anonim (`mod-evote`, K-49). |
| **Ma'had Aly** | Pendidikan tinggi keagamaan Islam setara perguruan tinggi. |
| **Boarding / Tahfidz / Kitab** | Asrama, hafalan Al-Qur'an, dan kajian kitab (`mod-boarding`). |

## 3. Keuangan & Operasional

| Istilah | Definisi |
|---|---|
| **Wallet** | Dompet cashless (`mod-wallet`): multi-kantong, tabungan ber-target, bayar/auto-debit tagihan. |
| **Tabungan / Simpanan Pendidikan** | Saldo milik siswa/wali yang bersifat titipan (bukan pendapatan lembaga). |
| **Liabilitas Dana Titipan** | Pos akuntansi untuk saldo wallet/tabungan yang wajib dikembalikan. |
| **POS** | Point of Sale (`mod-pos`): kasir tunai, QRIS, wallet kartu/sidik jari. |
| **RFID** | Kartu/kunci akses fisik untuk wallet dan presensi. |
| **QRIS** | Standar pembayaran QR nasional. |
| **VA** | Virtual Account untuk transfer tagihan. |
| **Single Invoice** | Satu tagihan untuk banyak komponen biaya. |
| **Split Ledger** | Pemisahan jurnal per komponen biaya pada satu invoice. |
| **Auto-Debit** | Pemotongan saldo wallet otomatis untuk tagihan jatuh tempo. |
| **ISAK 35** | Standar akuntansi entitas berorientasi nonlaba. |
| **SAK EP** | Standar Akuntansi Keuangan Entitas Privat. |
| **RAPBS / RKAS** | Rencana Anggaran Pendapatan dan Belanja Sekolah / Rencana Kegiatan dan Anggaran Sekolah. |
| **SPJ BOS / ARKAS / ERKAM** | Surat Pertanggungjawaban Bantuan Operasional Sekolah beserta aplikasi pelaporannya. |
| **Stok Opname** | Penghitungan fisik stok untuk rekonsiliasi (`mod-inventory`). |
| **Multi-Gudang** | Satu entitas stok yang tersebar di beberapa lokasi. |

## 4. Governance & Identitas

| Istilah | Definisi |
|---|---|
| **Approvals** | Mesin persetujuan dinamis lintas modul (`mod-approvals`). |
| **`REVISION_REQUESTED`** | Status approval saat penyetuju meminta perbaikan; langkah kembali ke awal dan pemohon dapat mengirim ulang. |
| **Resubmit** | Aksi pemohon mengirim ulang approval yang diminta revisi (`POST /api/v1/approvals/{id}/resubmit`). |
| **Sign** | Tanda tangan online (`mod-sign`): PDF + segel SHA-256 + QR verifikasi. |
| **Segel SHA-256** | Hash dokumen yang disimpan agar pemalsuan dapat dideteksi. |
| **Letters** | Pembuat surat, SK, dan perizinan (`mod-letters`). |

## 5. Teknis Backend

| Istilah | Definisi |
|---|---|
| **Cargo Workspace** | Repo Rust dengan banyak crate di `backend/`. |
| **`edutren-core`** | Crate inti: auth, konteks, registry modul, migrasi, middleware, DTO bersama. |
| **`edutren-shared`** | Shared engines: penomoran dokumen, PDF/QR, streaming tabular, bridge approval, audit. |
| **`mod-*`** | Crate modul opsional di `backend/crates/modules/`. |
| **`ModuleRegistry`** | Daftar modul yang aktif per tenant. |
| **`module_guard`** | Middleware per-router (`edutren-core/src/middleware.rs`) yang menolak akses bila modul tidak aktif di ruang kerja (`MODULE_NOT_ENABLED`). Gerbang merek dan validasi Host berjalan lebih awal di ekstraktor `AuthContext`. |
| **`load_brand_slug`** | Fungsi yang memuat `brand_slug` ruang kerja (cache Moka 60 detik, `AppState.brand_slugs`) dengan pewarisan dari Yayasan untuk lembaga `MANAGED`. |
| **Router Publik (`/api/v1/public`)** | Router modul yang digabung di luar `module_guard` agar harvester/website bisa diakses tanpa login; tetap menyaring status `LIVE`/`PUBLISHED`. |
| **Token Bridge Terenkripsi** | Token konektor PDDIKTI/EMIS disimpan AES-256-GCM (kunci turunan `JWT_ACCESS_SECRET`, nonce UUIDv7, hex) dan tidak pernah dikembalikan API. |
| **Snapshot LKPS (`qa_lkps_snapshots`)** | Angka LKPS hasil hitung modul sumber beserta `source_modules`; di-upsert per akreditasi+tabel. |
| **k6 Load Test** | Skrip `infra/loadtest/k6-smoke.js` untuk beban baca health + kanal publik dengan ambang `p(95) < 500 ms` dan error `< 1%`. |
| **RLS** | Row-Level Security PostgreSQL; isolasi data per tenant. |
| **`AppError`** | Tipe galat terpusat dengan kode, referensi aturan, dan pesan. |
| **Idempotency Key** | Header `Idempotency-Key` agar retry request tidak menggandakan efek. |
| **Utoipa / OpenAPI** | Generator spesifikasi OpenAPI dari anotasi Rust. |
| **sqlx Migration** | File SQL bernomor di `backend/migrations` yang dijalankan saat startup. |
| **Outbox** | Tabel antrean event untuk pengiriman andal (mis. webhook/notifikasi). |
| **Keyset Pagination** | Paginasi berbasis kursor (UUIDv7) sebagai pengganti `OFFSET`. |
| **Prefix Tabel Domain** | Daftar aktual di GUIDELINE §6.5: `core_` (inti, skema `public`), lalu di skema `m_<modul>`: `mod_`, `hr_` (kepegawaian), `edu_`, `cur_`, `grd_`, `rpt_`, `lms_`, `cbt_`, `bk_`, `saf_`, `ind_`, `lib_`, `pt_`, `pddikti_`, `repo_`, `jrn_`, `qa_`, `lppm_`, `cms_`. `gov_`, `fin_`, `inv_`, `pos_` tidak dipakai. |
| **Partial Unique Index** | Index unik dengan klausa `WHERE`, dipakai menegakkan invarian bersyarat (mis. satu periode aktif per workspace, satu rombel induk per siswa per periode). |
| **UUIDv7** | UUID berurutan waktu, dipakai sebagai primary key. |
| **Moka** | Cache L1 in-process. |
| **mimalloc** | Allocator yang dipakai untuk efisiensi memori. |
| **Penempatan (placement)** | Baris `core_module_placements` yang menentukan runner layanan modul: `EMBEDDED`, `PROCESS`, `CONTAINER`, atau `REMOTE` (K-31). |
| **Sidecar modul** | Layanan modul yang berjalan sebagai proses terpisah dari gateway (runner `PROCESS`, biner `edutren-mod-*` dari `crates/module-host`). |
| **Node modul** | Server lain yang menjalankan layanan modul untuk gateway (runner `REMOTE` dengan `base_url`, K-67 butir 10, F3.07). |
| **Paket `.pmod`** | Paket modul bertanda tangan Ed25519 yang dipasang/dicopot superadmin tanpa restart (K-26). |
| **Tingkat kepercayaan** | `trust_tier` 0/1/2 di manifest modul yang menentukan runner dan akses data yang diizinkan (K-43). |
| **`edutren-agent`** | Agen root (soket Unix, 7 operasi tetap) yang memasang berkas dan unit modul atas permintaan gateway. |
| **Layanan perangkat** | Proses pendamping di `backend/services/` untuk perangkat atau jaringan lokal: `pos-hardware-bridge` (berjalan), `cbt-lan-node`, `neofeeder-bridge` (kerangka). |

## 6. Teknis Frontend

| Istilah | Definisi |
|---|---|
| **Workspace** | Kumpulan paket Bun di `frontend/` (`apps/web`, `packages/*`). |
| **Catalog** | Fitur Bun workspaces untuk menetapkan versi bersama (`zod`, `typescript`, `varlock`). |
| **Turbo Task** | Perintah pipeline (`build`, `check-types`, `dev`) yang dijalankan lintas paket. |
| **Biome** | Formatter + linter pengganti ESLint/Prettier. |
| **Varlock Codegen** | Generator tipe env dari `.env` (dijalankan saat `postinstall`). |
| **Svelte 5 Runes** | Model reaktivitas Svelte 5 (`$state`, `$derived`, `$props`). |
| **Expo SDK** | Rilis tahunan Expo yang mengunci versi React Native, React, dan modul `expo-*`. |
| **Metro** | Bundler React Native. |
| **EAS** | Expo Application Services untuk build native dan OTA update. |
| **`app.config.ts`** | Konfigurasi Expo dinamis yang menyuntikkan identitas merek (nama, slug, package/bundle id, ikon, warna) dari env `BRAND_*` saat build white-label. |
| **Profil `whitelabel`** | Profil build EAS (`eas.json`) untuk aplikasi custom branding dengan `channel` sendiri. |
| **Pabrik Mobile White-Label** | Workflow `whitelabel-mobile-factory.yml`: build Android+iOS sekali jalan dari input slug/nama/warna, tanpa cabang kode terpisah. |
| **OTA Update** | Pembaruan bundel JavaScript tanpa rilis ulang ke store. |
| **`edutren-docs`** | Repositori terpisah untuk situs dokumentasi (TanStack Start + Fumadocs), output statis di `.output/public`. |
| **Standalone App** | Paket yang dipasang terpisah dari workspace (saat ini `apps/mobile`, punya `bun.lock` sendiri). |

## 7. Proses & Dokumentasi

| Istilah | Definisi |
|---|---|
| **Fase (F0–F7)** | Tahap rencana menuju rilis 1.0 di `docs/implementation-plan/00-MASTER-PLAN.md`, masing-masing dengan kriteria keluar. |
| **Tugas (`F<fase>.<nomor>`)** | Satu pekerjaan rencana di `TASKS.md`, mis. `F2.01`; punya prioritas, ukuran, dependensi, dan kriteria selesai. |
| **Task File** | Catatan satu pekerjaan di `docs/` bernama `<UNIX_DETIK>_<NAMA_UPPER_SNAKE>.md`, menautkan tugas F yang dikerjakan. |
| **Kriteria selesai** | Syarat terukur di blok tugas `TASKS.md` yang harus terbukti agar tugas boleh `DONE`. |
| **Status tugas** | `TODO`, `IN_PROGRESS`, `SEBAGIAN`, `BLOCKED`, `DONE`; hanya dicatat di `PROGRESS.md`. |
| **Prioritas tugas** | `P0` pemblokir rilis, `P1` wajib untuk 1.0, `P2` sebaiknya ada di 1.0, `P3` setelah 1.0. |
| **Ukuran tugas** | `S` ≤ 1 sesi, `M` 2–3 sesi, `L` 4–6 sesi, `XL` > 6 sesi (dipecah sebelum dikerjakan). |
| **Transport Feeder** | Pengiriman baris job PDDIKTI/EMIS ke endpoint feeder lewat HTTP dengan token bridge terdekripsi; hasilnya dicatat terpisah dari pre-flight (`PENDING`, `SENT`, `FAILED`, jumlah percobaan, pesan galat). |
| **Dispatch Job** | Aksi eksplisit `POST /pddikti/jobs/{id}/dispatch` untuk menjalankan transport feeder; dipilih dibanding loop latar belakang agar hasil dapat diuji dan diaudit. |
| **Pemasang biner** | `edutren-server install` (`bins/edutren-server/src/installer.rs`): menulis berkas env, unit systemd, dan konfigurasi PostgreSQL di Ubuntu/Debian (D-10, F6.01). |
| **Compose self-hosted** | `infra/compose/docker-compose.selfhosted.yml` dengan image dari `infra/docker/Dockerfile.backend` dan `infra/docker/Dockerfile.web`: jalur pemasangan Docker resmi (K-67, F6.02). |
| **Proksi API Web** | Rute SvelteKit `/api/[...path]` yang meneruskan permintaan ke `PUBLIC_API_BASE_URL_INTERNAL`, sehingga browser memakai origin yang sama tanpa CORS. |
| **Dynamic Feature Delivery** | Fitur Android (Play Feature Delivery) untuk mengunduh modul native saat instalasi/atas permintaan; tidak tersedia di Expo managed workflow. |
