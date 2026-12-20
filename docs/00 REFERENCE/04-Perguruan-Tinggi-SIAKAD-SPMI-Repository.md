# Perguruan Tinggi: SIAKAD, PDDIKTI, Repository, SPMI, dan LPPM

Dokumen ini adalah rujukan kebutuhan pemilik untuk rumpun Perguruan Tinggi dan Ma'had Aly. Setiap bagian menyatakan:
- **Kondisi kode [AKTUAL]**: tabel, rute, dan modul yang ada di kode dan migrasi (diverifikasi 2026-12-19).
- **Celah [TARGET]**: yang belum ada, dengan tugas F-ID yang menutupnya.

Semua fitur rumpun ini dikemas sebagai modul. Modul PT hanya aktif pada lembaga rumpun PT (K-67 dan
`manifest.json` per modul). Modul ini dikerjakan di F4.09 (perguruan tinggi), kecuali disebut lain.

---

## 1. Struktur Organisasi Kampus

### 1.1 Kondisi kode [AKTUAL]
- **Fakultas** di `pt_faculties`; **program studi** di `pt_study_programs`; **konsentrasi** di `pt_concentrations`.
- **Mata kuliah** di `pt_courses`; **penawaran kelas** di `pt_class_offerings`.
- **Semester mahasiswa** di `pt_student_semesters` (dibaca lewat port `mod-higher-ed`, bukan langsung dari `mod-academic`).
- Rute: `/faculties`, `/study-programs`, `/concentrations`, `/courses`, `/class-offerings`, `/student-semesters`.

### 1.2 Celah
- **Hierarki jurusan dan Pascasarjana** di atas fakultas, serta pembatasan akses bertingkat (dekan melihat seluruh
  prodi di fakultasnya, kaprodi hanya prodinya): belum diverifikasi. Target F4.09.
- **Kode prodi PDDIKTI/Kemenag dan status akreditasi aktif per prodi**: kolom belum diverifikasi di `pt_study_programs`.
  Target F4.09.

---

## 2. SIAKAD

### 2.1 Siklus perkuliahan
Tabel yang ada:
- **KRS**: `pt_krs_entries` dan `pt_krs_items` (rute `/krs`, `/krs/{id}/status`).
- **Nilai**: `pt_grades` (rute `/grades`).
- **BAP (berita acara perkuliahan)**: `pt_bap_logs` (rute `/bap`).
- **Cuti akademik**: `pt_academic_leaves`.
- **Yudisium dan wisuda**: `pt_yudisium_graduations`, `pt_ceremonies` (rute `/yudisium`, `/ceremonies`).
- **MBKM dan RPL**: `pt_mbkm_rpl_conversions` (rute `/mbkm`, `/mbkm/{id}/status`).
- **Tugas akhir**: `pt_theses` dengan tahap `/theses/{id}/stage`.
- **Tracer study**: `pt_tracer_studies`.

### 2.2 Celah
- **Validasi UKT atau SPP sebelum KRS** (dengan dispensasi): belum terhubung ke `invoicing` secara terverifikasi.
  Target F4.09 dan F4.07.
- **Batas SKS berdasarkan IPS semester lalu dan deteksi bentrok jadwal KRS**: belum diverifikasi. Target F4.09.
- **Persetujuan KRS oleh dosen PA**: belum diverifikasi. Target F4.09.
- **Absensi wajah AI, QR, atau GPS untuk kuliah**: tidak ada di kode. Lihat catatan absensi di `03-Kurikulum-Penilaian-BK-Rapor.md` §5.4.
- **KHS (IPS dan IPK) dan transkrip cetak**: belum diverifikasi sebagai keluaran dokumen. Target F4.09.
- **Syarat yudisium (bebas pustaka, bebas tunggakan, unggah naskah)**: belum terhubung ke `library`, `invoicing`, dan
  `repository` secara otomatis. Target F4.09.
- **Penomoran ijazah nasional (PISN) dan SKPI otomatis dari kesiswaan**: belum ada. Target F4.09.

### 2.3 Bimbingan TA dan kemiripan
- **Pembimbing, seminar proposal, kartu bimbingan, sidang, dan nilai dewan penguji**: tabel `pt_theses` dengan tahap.
  Kartu bimbingan digital per bab dan cek kemiripan (*similarity*): belum diverifikasi.
- **Unggah naskah final otomatis ke repository setelah yudisium**: fungsi `from-thesis` ada di
  `/repository/items/from-thesis/{thesis_id}`; pemicu otomatis saat yudisium belum diverifikasi. Target F4.09.

### 2.4 KKN
- **Batch, kelompok, dan logbook harian**: `pt_kkn_batches`, `pt_kkn_groups`, `pt_kkn_daily_logs` (rute
  `/kkn/batches`, `/kkn/groups`, `/kkn/logs`).
- **Penetapan DPL, lokasi posko, dan penilaian akhir oleh mitra desa**: belum diverifikasi. Target F4.09.
- **Koordinat GPS dan foto pada logbook**: belum diverifikasi di skema. Target F1.06 (berkas) dan F4.09.

---

## 3. Konektor Neo Feeder PDDIKTI (`pddikti_connector`)

### 3.1 Kondisi kode [AKTUAL]
- **Konfigurasi** terenkripsi AES-256-GCM (`pddikti_sync_configs`); token tidak disimpan dalam bentuk teks biasa.
  Endpoint wajib `https://` (validasi di `create_config`).
- **Pemetaan entitas** ke entitas Feeder di `pddikti_entity_mappings`.
- **Pekerjaan sinkronisasi** di `pddikti_sync_jobs`, dengan dispatch lewat `POST /jobs/{id}/dispatch`. Pengiriman
  memakai HTTPS (`push_rows` dengan `reqwest`).
- **Pra-validasi baris** (`preflight_rows`): baris kosong ditandai.
- **Impor CSV** dengan validasi kolom (`/jobs/csv`, `parse_csv`).

### 3.2 Celah
- **Tarik data dua arah (pull)** dari Feeder dan impor tabel referensi nasional (wilayah, agama, PT asal):
  belum ada. Kode hanya mendorong. Target F4.09.
- **Pra-validasi lengkap sesuai aturan PDDIKTI** (NIK, NIDN, prodi, SKS, kelengkapan wajib) dengan daftar baris bermasalah:
  baru pemeriksaan baris kosong. Target F4.09.
- **Sinkronisasi KRS, nilai, AKM, kelulusan, dan penugasan dosen**: entitas dapat dipetakan, tetapi pemeriksaan
  rinci per entitas belum diverifikasi. Target F4.09.
- **Agen jembatan lokal (Local Bridge)** untuk Feeder di jaringan kampus: tidak ada di kode. Keputusan arsitektur
  diperlukan. Belum dijadwalkan.
- **Jalur cadangan impor dan ekspor Excel**: impor CSV ada; templat resmi dan ekspor belum diverifikasi. Target F4.09.

---

## 4. Repository dan Jurnal

### 4.1 Repository institusi
- **Item dan berkas**: `repo_items` dan `repo_item_files` (rute `/repository/items`, `/repository/items/{id}/files`,
  `/repository/items/{id}/status`).
- **OAI-PMH**: `/repository/oai` (publik di `/api/v1/public/repository/oai`) mendukung **Identify** dan
  **ListRecords** dengan format `oai_dc` (Dublin Core). Metadata Highwire Press dan pendaftaran ke GARUDA, Google
  Scholar, BASE, dan Indonesia OneSearch belum diverifikasi.
- **Akses per bagian dokumen** (bab 1 publik, bab 2–5 terbatas, embargo): belum ada. Target F4.09.

### 4.2 Portal jurnal ilmiah (modul `journal`)

#### Kondisi kode [AKTUAL]
- **Jurnal** di `jrn_journals` (ISSN, eISSN, prefiks DOI, URL OJS) dan **terbitan** di `jrn_issues`
  (rute `/journals`, `/journals/{id}/issues`).
- **Naskah** di `jrn_submissions` dengan status dan opsi `double_blind` (rute `/submissions`,
  `/submissions/{id}/status`). Status `PUBLISHED` tercatat di jalur ini.
- **Ulasan sejawat** di `jrn_peer_reviews` (rute `/submissions/{id}/reviews`, `/reviews/{review_id}/complete`) dan
  paket ulasan (`/submissions/{id}/review-package`).

#### Celah
- **XML deposit DOI Crossref**: kode menyimpan prefiks DOI, tetapi generasi XML dan pendaftaran belum ada.
  Target F4.09.
- **Copyediting, tata letak, dan alur revisi penulis**: belum diverifikasi sebagai tahap terpisah. Target F4.09.
- **Pengiriman metadata ke OAI-PMH dari jurnal**: belum terhubung ke `repository`. Target F4.09.
- **Konektor OJS eksternal** (sinkronisasi metadata ke profil LPPM dan LKPS): `ojs_url` disimpan; sinkronisasi belum ada.
  Target F4.09.

---

## 5. Penjaminan Mutu (SPMI dan SPME)

### 5.1 Kondisi kode [AKTUAL] (modul `quality_assurance`)
- **Standar mutu**: `qa_spmi_standards` (rute `/standards`).
- **Siklus AMI**: `qa_ami_cycles` (rute `/cycles`, `/cycles/{id}/status`).
- **Temuan audit** (KTS dan OB): `qa_ami_findings` (rute `/findings`, `/findings/{id}/status`).
- **Permintaan tindakan koreksi (PTK)**: `qa_ptk_actions` (rute `/findings/{id}/ptk`, `/ptk/{id}/verify`).
- **Rapat tinjauan manajemen (RTM)**: `qa_rtm_minutes` (rute `/rtm`).
- **Akreditasi dan LKPS**: `qa_spme_accreditations`, `qa_lkps_snapshots` (rute `/accreditations`,
  `/accreditations/{id}/lkps/{table_code}/generate`).

### 5.2 Celah
- **Dokumen kebijakan dan formulir mutu bertanda tangan** (`sign`): belum terhubung. Target F4.08.
- **Penugasan auditor lintas unit dan analisis akar masalah**: belum diverifikasi di skema. Target F4.09.
- **Auto-populasi LKPS dari SIAKAD, kepegawaian, repository, dan keuangan**: generasi snapshot ada; pengambilan data
  dari setiap modul belum diverifikasi. Target F4.09.
- **Kalkulator skor akreditasi dan gudang bukti fisik**: belum ada. Target F4.09.

---

## 6. LPPM dan BKD

### 6.1 Kondisi kode [AKTUAL]
- **Hibah penelitian**: `lppm_grants` (rute `/grants`, `/grants/{id}/status`).
- **Kegiatan kampus** (penelitian, PkM, dan kegiatan lain): `lppm_campus_activities` (rute `/activities`).
- **Luaran** termasuk HKI dan paten: `lppm_outputs_hki` (rute `/outputs`).
- **Rekap BKD**: `lppm_bkd_summaries` (rute `/bkd`).

### 6.2 Celah
- **Kontrak penelitian bertanda tangan dan pencairan termin lewat `accounting`**: belum terhubung. Target F4.08 dan F4.07.
- **Agregasi otomatis beban kerja dosen dari SIAKAD, PA, KKN, dan kepegawaian menjadi draf BKD**: rekap ada; agregasi
  otomatis belum diverifikasi. Target F4.09.
- **Impor atau sinkronisasi ke SISTER**: tidak ada di kode. Target baru (belum dijadwalkan).
- **Laporan kegiatan Ormawa dengan persetujuan dan LPJ yang tertaut ke SPMI**: belum terhubung. Target F4.08 dan F4.09.

---

## 7. Tugas Penutup

| Celah | Tugas |
|---|---|
| Struktur kampus, KRS, UKT, syarat yudisium, PISN, SKPI | F4.09 (dan F4.07 untuk keuangan) |
| Pull PDDIKTI, validasi lengkap, impor referensi, Local Bridge | F4.09 (Local Bridge: keputusan pemilik) |
| Repository: metadata penuh, akses per bagian, pemicu dari TA | F4.09 |
| Portal jurnal: DOI Crossref, copyediting, OJS | F4.09 (DOI Crossref: keputusan pemilik soal layanan eksternal) |
| SPMI: tanda tangan, auditor lintas unit, LKPS otomatis | F4.08, F4.09 |
| BKD dan SISTER | F4.09 (SISTER: keputusan pemilik) |
| Berkas dan koordinat logbook KKN | F1.06, F4.09 |
