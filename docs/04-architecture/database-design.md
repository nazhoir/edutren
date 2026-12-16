# Desain Database (Database Design) - Edutren

Dokumen ini merinci rancangan skema **PostgreSQL 17** untuk mendukung sistem modular bergaya Odoo (34 kode modul), relasi Yayasan-Lembaga fleksibel, serta pengaturan lisensi antarmuka Mobile & *Custom Branding*.

> **Catatan aktualisasi (2026-12-09):** skema aktual terverifikasi ada di [`docs/system-analysis/03-data-model.md`](../system-analysis/03-data-model.md) dan `backend/migrations/` (36 migrasi): tenancy memakai `core_foundations`/`core_institutions` + `scope_type`/`scope_id` (tidak ada tabel `core_tenants`), prefiks tabel nyata `mod_`, `core_`, `edu_`, `cur_`, `pt_`, `wallet_`, dll. — bukan `hr_`/`gov_`/`fin_`/`inv_`/`pos_`/`cms_`/`lms_`. Uang memakai `BIGINT` minor/rupiah utuh, bukan `f64`.

---

## 1. Konvensi Skema Global

1. **Primary Key:** Seluruh tabel utama menggunakan `UUID` (**UUIDv7** berurutan waktu).
2. **Nominal Uang & Kuantitas:** Mata uang menggunakan `BIGINT` (Rupiah utuh tanpa *float*); kuantitas barang `Inventory` menggunakan `NUMERIC(18, 4)` agar mendukung satuan pecahan (misal `2.5000` kg beras dapur asrama).
3. **Penamaan Tabel per Modul:** Tabel diberi awalan domain/modul yang jelas (`core_`, `hr_`, `fin_`, `inv_`, `pos_`, `gov_`, `cms_`, `lms_`, `edu_`) di dalam satu skema `public` yang dilindungi kebijakan **Row-Level Security (RLS)** sehingga transaksi lintas modul (seperti `POS` -> `Inventory` -> `Accounting`) dapat berjalan dalam 1 transaksi `ACID` tanpa overhead lintas database.

---

## 2. Diagram Relasi Inti & Jembatan Lintas Modul

```mermaid
erDiagram
    FOUNDATIONS ||--o{ INSTITUTIONS : "menaungi (opsional)"
    INSTITUTIONS ||--o{ WORKSPACE_MODULES : "memasang modul"
    FOUNDATIONS ||--o| MOBILE_BRAND_CONFIGS : "white-label app"
    INSTITUTIONS ||--o| MOBILE_BRAND_CONFIGS : "white-label app"

    PERSONS ||--o{ HR_EMPLOYEES_ASSIGNMENTS : "pegawai / GTK"
    PERSONS ||--o{ EDU_STUDENT_ENROLLMENTS : "siswa / santri / mhs"
    HR_JOB_APPLICANTS ||--o| PERSONS : "diterima rekrutmen"

    HR_EMPLOYEES_ASSIGNMENTS ||--o{ HR_LEAVE_REQUESTS : "Time Off"
    HR_EMPLOYEES_ASSIGNMENTS ||--o{ HR_APPRAISALS : "Appraisals"
    HR_EMPLOYEES_ASSIGNMENTS ||--o{ FIN_EXPENSE_CLAIMS : "Expenses"
    HR_EMPLOYEES_ASSIGNMENTS ||--o{ HR_PAYSLIPS : "Payroll"

    GOV_APPROVAL_REQUESTS ||--o{ GOV_SIGN_DOCUMENTS : "lanjut E-Sign"
    INV_PRODUCTS ||--o{ INV_STOCK_QUANTS : "stok per gudang"
    POS_ORDERS ||--|{ POS_ORDER_LINES : "item kasir"
    INV_PRODUCTS ||--o{ POS_ORDER_LINES : "potong stok"
    FIN_JOURNAL_ENTRIES ||--|{ FIN_JOURNAL_LINES : "buku besar Accounting"
```

---

## 3. Spesifikasi Tabel per Kelompok Modul

### 3.1 Core Platform, Sistem Modular, & Lisensi Mobile (`core_*`)

- **`core_users` & `core_context_memberships`:** Menyimpan kredensial *Single Account* dan daftar keanggotaan peran pengguna untuk *Context Switcher*.
- **`core_foundations` & `core_institutions`:** Profil Yayasan dan Lembaga (`governance_mode`: `'STANDALONE' | 'MANAGED' | 'AFFILIATED'`, `category`: `'FORMAL' | 'PESANTREN' | 'NON_FORMAL' | 'HIGHER_ED'`).
- **`core_foundation_institution_links`:** Riwayat undangan gabung/lepas dua arah dan matriks izin `sharing_policy` mode `AFFILIATED`.
- **`core_persons`:** Profil Induk tunggal berbasis NIK (biodata pribadi, alamat, orang tua/pasangan) yang dirujuk bersama oleh `Employees`, `Students`, dan `Recruitment`.
- **`core_workspace_modules` (Status Modul Terpasang ala Odoo):**
  - `id`, `foundation_id NULL`, `institution_id NULL`, `module_code` (`VARCHAR(40)` - misal `'accounting'`, `'pos'`, `'inventory'`, `'payroll'`, `'sign'`, `'elearning'`), `is_enabled` (`BOOLEAN`), `installed_at`, `installed_by`.
- **`core_workspace_entitlements` (Lisensi Modul Cloud & UI Mobile):**
  - `id`, `foundation_id NULL`, `institution_id NULL`, `plan_type` (`'ONE_APP_FREE' | 'CLOUD_MODULAR' | 'SELF_HOSTED_CE' | 'ENTERPRISE'`), `max_paid_modules` (`SMALLINT`), `mobile_app_enabled` (`BOOLEAN DEFAULT FALSE` - mengontrol akses berbayar Android/iOS), `custom_branding_enabled` (`BOOLEAN DEFAULT FALSE`), `valid_until` (`TIMESTAMPTZ`).
- **`core_mobile_brand_configs` (Konfigurasi *Custom Branding Mobile App*):**
  - `id`, `foundation_id NULL`, `institution_id NULL`, `brand_slug` (`VARCHAR(50) UNIQUE`), `app_display_name` (`VARCHAR(60)`), `android_package_name` (`VARCHAR(120)`), `ios_bundle_id` (`VARCHAR(120)`), `primary_color_hex`, `icon_asset_key`, `splash_asset_key`, `latest_android_version`, `latest_ios_version`.
- **`core_push_devices`:** Token *push notification* perangkat Android/iOS (`user_id`, `platform`, `expo_or_fcm_token`, `brand_slug`).

---

### 3.2 HR Suite: *Employees*, *Recruitment*, *Time Off*, *Payroll*, & *Appraisals* (`hr_*`)

- **`hr_person_educations` (`Employees`):** Jenjang (`SD`..`S3`), tahun masuk (wajib kuliah), tahun lulus, nomor ijazah (SLTA+), dan `diploma_file_key` (wajib SD & SLTA+).
- **`hr_staff_assignments` & `hr_decrees` (`Employees`):** Penugasan GTK/pegawai, fungsi/jabatan, jenis aktivitas (`PEMBELAJARAN`/`KEPENDIDIKAN`), rincian tugas utama, nomor & file SK, serta status persetujuan (`PENDING_APPROVAL`/`ACTIVE`).
- **`hr_job_openings` & `hr_job_applicants` (`Recruitment`):** Lowongan kerja per unit/jabatan, tahapan kanban (`NEW`, `SCREENING`, `MICROTEACHING`, `INTERVIEW`, `OFFER`, `HIRED`, `REJECTED`), CV/berkas pelamar, skor pewawancara, dan tautan `converted_person_id`.
- **`hr_leave_types`, `hr_leave_allocations`, & `hr_leave_requests` (`Time Off`):** Konfigurasi cuti berkuota/tanpa kuota, saldo jatah hari per tahun per pegawai, rentang tanggal cuti, lampiran surat dokter, dan status persetujuan.
- **`hr_salary_structures`, `hr_payroll_runs`, & `hr_payslips` (`Payroll`):** Rumus komponen pendapatan/potongan, rekap jam mengajar dari `Attendance`, tautan klaim `Expenses` yang digabung, rincian penerimaan pegawai, serta tabel `hr_payslip_employer_costs` untuk mencatat iuran BPJS/pajak yang ditanggung lembaga.
- **`hr_appraisal_cycles`, `hr_appraisal_templates`, & `hr_appraisal_reviews` (`Appraisals`):** Periode penilaian, indikator KPI/supervisi akademik, isian mandiri pegawai, evaluasi penilai, dan skor akhir.

---

### 3.3 Governance Suite: *Approvals* & *Sign* (`gov_*`)

- **`gov_approval_categories`:** Definisi jenis permohonan (`code`, `name`, `required_fields_schema JSONB`, `min_amount_threshold BIGINT`, urutan *approver*).
- **`gov_approval_requests` & `gov_approval_steps`:** Data pengajuan (`requester_id`, `category_id`, `reference_entity_type` misal `'STAFF_ASSIGNMENT'` atau `'EXPENSE_CLAIM'`, `reference_entity_id`, `payload JSONB`, `status`) dan daftar langkah persetujuan per pejabat.
- **`gov_sign_documents`:** Berkas PDF asli (`source_file_key`), berkas PDF tersegel final (`sealed_file_key`), `sha256_digest`, `verification_code` untuk QR publik, dan `status` (`SENT`, `PARTIALLY_SIGNED`, `COMPLETED_SEALED`, `DECLINED`).
- **`gov_sign_signers` & `gov_sign_fields`:** Daftar pihak penanda tangan (urutan, email/user_id, waktu tanda tangan, alamat IP, *user-agent*) serta koordinat halaman (`page_num`, `x_pct`, `y_pct`, `field_type`: tanda tangan/paraf/tanggal).

---

### 3.4 Finance & Operations Suite: *Invoicing*, *Expenses*, *Accounting*, *Inventory*, & *POS*

- **`fin_invoices`, `fin_payment_checkouts`, & `fin_payment_allocations` (`Invoicing`):** Faktur/tagihan berulang atau tunggal, keranjang **Single Invoice** lintas unit Yayasan, dan tabel pemecah alokasi pelunasan piutang (*Split Ledger*).
- **`wal_accounts` (`account_type`: `'SPENDING_WALLET' | 'SAVINGS_ACCOUNT'`, `person_id`, `balance BIGINT CHECK (balance >= 0)`, `daily_spend_limit BIGINT`, `savings_goal_name NULL`, `savings_goal_amount NULL`), `wal_biometric_templates` (`person_id`, `finger_index`, `iso_template_encrypted BYTEA` AES-256-GCM), `wal_internal_transfers` (pindah saldo antar-kantong Dompet <-> Tabungan), `wal_transactions` (`auth_method`: `'RFID_CARD' | 'QR_CARD' | 'FINGERPRINT' | 'PORTAL_PIN' | 'AUTO_DEBIT'`, `tx_type`: `'TOPUP' | 'DEPOSIT_SAVINGS' | 'WITHDRAW_SAVINGS' | 'INTERNAL_TRANSFER' | 'POS_PURCHASE' | 'INVOICE_PAYMENT' | 'LIBRARY_FINE' | 'REVERSAL'`), & `wal_auto_debit_mandates` (`wallet_account_id`, `invoice_category`, `is_active`) (`Wallet`).**
- **`fin_expense_claims` & `fin_expense_lines` (`Expenses`):** Pengajuan klaim pengeluaran oleh pegawai, `receipt_file_key`, `receipt_sha256` (pendeteksi nota duplikat), metode pencairan (`DIRECT_CASH` atau `NEXT_PAYSLIP`), dan referensi jurnal.
- **`fin_chart_of_accounts`, `fin_budgets` (RAPBS/RKAS per sumber dana `SPP` / `BOS_REGULER` / `BOS_KINERJA` / `BOP` / `DONASI`), `fin_bos_component_codes`, `fin_bos_spj_bundles` (BKU, buku pembantu pajak, & lampiran kuitansi bertanda tangan `Sign`), `fin_bank_statements`, `fin_journal_entries`, & `fin_journal_lines` (`Accounting`).**
- **`inv_products`, `inv_warehouses`, `inv_locations`, `inv_stock_quants`, & `inv_stock_moves` (`Inventory`).**
- **`ast_assets` (aset tetap ber-QR, nilai perolehan, jadwal penyusutan ke `Accounting`), `ast_maintenance_tickets` (tiket kerusakan dengan foto & status teknisi), & `ast_loans` (peminjaman aset & ruang dengan constraint anti-bentrok waktu) (`Assets`).**
- **`pos_terminals`, `pos_sessions`, `pos_orders`, & `pos_order_lines` (`Point of Sale`).**

---

### 3.5 Web, LMS, CBT, & e-Perpus (`cms_*`, `lms_*`, `cbt_*`, `lib_*`)

- **`cms_websites`, `cms_pages`, `cms_page_blocks`, `cms_blog_categories`, & `cms_blog_posts` (`Website` & `Blog`).**
- **`lms_courses`, `lms_class_announcements`, `lms_lessons`, `lms_assignments`, `lms_quizzes`, & `lms_enrollments` (`LMS / E-Learning`).**
- **`cbt_question_banks` (mendukung `shared_with_foundation`), `cbt_questions` (PG, PG Kompleks, Menjodohkan, Isian, Esai, Media), `cbt_exams`, `cbt_exam_sessions` (token ruang & mode `ONLINE` / `LAN_SYNC`), `cbt_student_attempts`, `cbt_anti_cheat_events` (log pindah tab/SEB), & `cbt_proctor_reports` (Berita Acara Pelaksanaan Ujian bertanda tangan `Sign`) (`CBT`).**
- **`lib_catalog_books` (ISBN, DDC, pengarang), `lib_book_copies` (barcode eksemplar), `lib_circulations` (pinjam/kembali/denda), & `lib_ebooks` (PDF/EPUB & log baca) (`e-Perpus`).**

---

### 3.6 Education, PPDB Hibrida, Kurikulum, Penilaian, BK, Rapor, & Pesantren (`adm_*`, `cur_*`, `grd_*`, `bk_*`, `rpt_*`, `ext_*`, `edu_*`)

- **PPDB Hibrida (`adm_*`):**
  - `adm_waves`: `id`, `scope` (`'FOUNDATION_CENTRALIZED' | 'INSTITUTION_STANDALONE'`), `foundation_id NULL`, `institution_id NULL`, `allow_backup_choices`, `allow_unit_bundling`, `cbt_elearning_quiz_id NULL`, `registration_fee BIGINT`.
  - `adm_applications` & `adm_application_choices`: Menyimpan pendaftaran kandidat beserta daftar pilihan (`choice_order`: `1`, `2`, atau `BUNDLE`), jalur seleksi (`ZONASI`, `PRESTASI`, `AFIRMASI`, `REGULER`, `TAHFIDZ`), status seleksi per pilihan, dan tautan hasil ujian CBT `E-Learning`.
- **Mesin Kurikulum Multi-Kurikulum (`cur_*`):**
  - `cur_curricula`: `id`, `institution_id`, `framework_type` (`'MERDEKA' | 'PAUD' | 'K13' | 'PESANTREN_KMI' | 'PESANTREN_SALAF' | 'SKKNI_COURSE' | 'OBE_HIGHER_ED' | 'CUSTOM'`), `name`, `grading_scale_config JSONB`. Diikat per `edu_study_groups.curriculum_id` sehingga 1 lembaga dapat menjalankan multi-kurikulum bersamaan.
  - `cur_competency_nodes`: Pohon kompetensi rekursif (`id`, `curriculum_id`, `parent_id NULL`, `node_type`: Fase/Elemen/CP/TP/KI/KD/Fan/Kitab/Unit-SKKNI/CPL/CPMK, `code`, `description`) dan `cur_p5_projects` untuk proyek kokurikuler P5/P5RA.
- **Mesin Penilaian & Remedial *E-Learning* (`grd_*`):**
  - `grd_components`: Komponen penilaian per mapel/program (`weight_pct`, `kktp_or_kkm`, `remedial_policy`: `'HIGHEST' | 'CAPPED_KKM' | 'AVERAGE'`, `linked_elearning_quiz_id NULL`, `linked_remedial_quiz_id NULL`).
  - `grd_scores` & `grd_remedial_logs`: Menyimpan skor kuantitatif/huruf/rubrik kualitatif, narasi deskripsi TP, riwayat skor asli sebelum remedial, serta status penugasan & sinkronisasi remedial otomatis di `E-Learning`.
- **Bimbingan Konseling / BK (`bk_*`):**
  - `bk_sessions` & `bk_cases`: Sesi booking/rujukan konseling, `trigger_source` (`'BOOKING' | 'ATTENDANCE_ALERT' | 'DISCIPLINE_ALERT' | 'GRADE_DROP'`), catatan konseling kolaboratif (terbuka bagi Guru BK, Kepala Lembaga, & Wali Kelas/Musyrif/Dosen PA), bendera `share_with_guardian` (`BOOLEAN DEFAULT FALSE`), serta `bk_interest_assessments`, `bk_home_visits`, dan `bk_parent_summons` (SP1-SP3 & Panggilan Orang Tua).
- **Mesin Rapor Multi-Format & Dispensasi (`rpt_*`):**
  - `rpt_templates`: Definisi layout PDF kustom per format rapor (`ACADEMIC`, `P5_PROJECT`, `PESANTREN_TAHFIDZ`, `PAUD_NARRATIVE`, `COURSE_PROGRESS`, `HIGHER_ED_KHS`).
  - `rpt_cards`, `rpt_access_policies`, & `rpt_dispensations`: Rapor diterbitkan per peserta (tautan ke `gov_sign_documents` untuk segel QR/SHA-256), pengaturan syarat akses rapor digital lembaga, dan catatan dispensasi pembukaan akses manual oleh Kepala Lembaga/Bendahara.
- **Modul Ajar, Penjadwalan + Guru Pengganti, & Absensi Wajah AI (`cur_*`, `edu_*`):**
  - `cur_teaching_modules` (**Modul Ajar** satu mapel: bundel CP/ATP/Prota/Promes/RPP/LKPD/Rubrik, status persetujuan, & tombol 1-klik terbit ke `lms_lessons`), `edu_schedule_substitutions` (penugasan **Guru Pengganti** & pengalihan jam honor ke `Payroll`), serta `edu_face_embeddings` (ekstensi **`pgvector` `vector(512)`** menyimpan vektor wajah peserta untuk pencocokan *group photo* per jam pelajaran).
- **Kesiswaan (OSIS & E-Vote) & Hubungan Industri / DU-DI (`saf_*` & `ind_*`):**
  - `saf_discipline_points`, `saf_warning_letters` (SP1-SP3), `saf_extracurriculars`, `saf_student_orgs` (OSIS/OPPM/BEM & proker), serta `saf_evote_elections`, `saf_evote_voter_roll` (`has_voted` per siswa), dan `saf_evote_ballots` (tabel kotak suara anonim tanpa kolom `student_enrollment_id` sesuai `BR-VOTE-01`).
  - `ind_partners_dudi` (mitra DU/DI & MoU `Sign`), `ind_pkl_placements`, `ind_pkl_daily_journals` (foto, koordinat GPS, & token validasi pembimbing industri), dan `ind_bkk_jobs` (Bursa Kerja Khusus SMK/Alumni).
- **Multi-Level, Multi-Peminatan, Multi-Rombel, & *Moving Class* (`edu_*`):**
  - `edu_grade_levels` (tingkat/kelas/marhalah/level kursus), `edu_specializations` (multi peminatan/jurusan/program khusus seperti RPL, Fase F, Tahfidz, Bilingual, Takhasus), `edu_study_groups` (`group_type`: `'PRIMARY_HOMEROOM' | 'ELECTIVE_MOVING_CLASS'`, terikat ke `grade_level_id`, `specialization_id`, `curriculum_id`, kuota maksimal, & wali kelas), serta `edu_study_group_memberships` (constraint unik 1 `PRIMARY_HOMEROOM` per peserta per periode + banyak `ELECTIVE_MOVING_CLASS`).
- **Universal ID Card Studio & Siklus Hidup Kartu (`card_*`):**
  - `card_templates` (desain kanvas 2 sisi `front_layout_json` & `back_layout_json`, dimensi mm CR80/kustom, `card_category`: `'STUDENT' | 'SANTRI' | 'KTM' | 'COURSE' | 'STAFF' | 'LIBRARY' | 'CBT_EXAM'`, tautan TTD `Sign`).
  - `card_issued_records` (`person_id`, `template_id`, `card_version`, `qr_token` unik, `rfid_card_id NULL`, `valid_until`, `status`: `'ACTIVE' | 'LOST' | 'REVOKED' | 'EXPIRED'`, di mana cetak ulang otomatis mengubah versi lama menjadi `'REVOKED'`).
- **Akademik Pelengkap & Penjadwalan Lintas Unit (`ext_*` & `edu_*`):**
  - `ext_achievements`, `ext_thesis_supervisions`, `edu_schedules` (constraint anti-bentrok lintas unit Yayasan), `edu_student_enrollments`, `edu_guardian_links`, `edu_attendance_sessions`, `edu_attendance_records`, `edu_rfid_cards`, `edu_academic_periods`, `edu_krs_headers`, `edu_certificates`, serta tabel kepesantrenan (`edu_dormitories`, `edu_dorm_placements`, `edu_tahfidz_logs`, `edu_leave_permits`, `edu_health_visits`, `edu_student_wallets`).

---

### 3.7 Perguruan Tinggi & Ma'had Aly (`pt_*`, `pddikti_*`, `repo_*`, `jrn_*`, `qa_*`, `lppm_*`)

- **Struktur Organisasi Multi-Level & SIAKAD (`pt_*`):**
  - `pt_faculties`, `pt_departments`, `pt_study_programs` (kode Prodi PDDIKTI/Kemenag, jenjang D3/D4/S1/Profesi/S2/S3/Ma'had Aly, Kaprodi, akreditasi), & `pt_concentrations`.
  - `pt_bap_logs` (Berita Acara Perkuliahan), `pt_mbkm_rpl_conversions` (konversi SKS MBKM/RPL), `pt_yudisium_graduations` (validasi syarat lulus, PISN Ijazah, & SKPI), serta `pt_kkn_batches`, `pt_kkn_groups` (posko desa & DPL), & `pt_kkn_daily_logs` (foto + koordinat GPS posko).
- **Konektor Neo Feeder PDDIKTI & EMIS Pendis (`pddikti_*`):**
  - `pddikti_sync_configs` (endpoint URL / bridge token terenkripsi), `pddikti_entity_mappings` (pemetaan `local_uuid <-> pddikti_uuid` mencegah duplikasi saat push ulang), dan `pddikti_sync_jobs` (hasil *Pre-Flight Validator*, antrean batch, & log error per baris).
- **Repository & Portal Jurnal Ilmiah (`repo_*` & `jrn_*`):**
  - `repo_items` (metadata standar **Dublin Core**, tipe Skripsi/Tesis/Disertasi/Risalah/KKN, tautan `thesis_id` auto-ingest) & `repo_item_files` (pengaturan embargo akses per bab).
  - `jrn_journals` (ISSN/e-ISSN, prefix DOI Crossref, opsi sinkronisasi OJS eksternal), `jrn_issues`, `jrn_submissions`, & `jrn_peer_reviews` (mendukung *double-blind review* terisolasi).
- **Penjaminan Mutu Digital SPMI & SPME (`qa_*`):**
  - `qa_spmi_standards` (dokumen Kebijakan/Manual/Standar PPEPP), `qa_ami_cycles`, `qa_ami_findings` (temuan KTS/OB & akar masalah), `qa_ptk_actions` (bukti tindakan koreksi & verifikasi penutupan auditor), dan `qa_rtm_minutes` (Rapat Tinjauan Manajemen).
  - `qa_spme_accreditations` (instrumen BAN-PT / LAMDIK / LAMEMBA / LAM-INFOKOM, LED) & `qa_lkps_snapshots` (hasil **Auto-Populasi Tabel LKPS** beserta jejak sumber modul & simulasi skor akreditasi).
- **LPPM, BKD, & Pelaporan Kegiatan (`lppm_*`):**
  - `lppm_grants` (proposal hibah penelitian & PkM dosen, review, kontrak `Sign`, monev), `lppm_outputs_hki` (publikasi/buku/paten/HKI), `lppm_bkd_summaries` (agregasi Tridharma & BKD siap SISTER), serta `lppm_campus_activities` (Proposal -> `Approvals` -> `Accounting` -> LPJ & foto tertaut ke bukti `qa_spmi_standards`).

---

## 4. Strategi Optimasi Database PostgreSQL Tingkat Lanjut

1. **Keyset / Cursor Pagination Berbasis `UUIDv7` (Tanpa `OFFSET`):**
   - Karena seluruh `id` bertipe `UUIDv7` (6 byte pertama adalah milidetik Unix terurut), paginasi cukup mengeksekusi `WHERE institution_id = $1 AND id < $2 ORDER BY id DESC LIMIT 25`. Waktu eksekusi tetap konstan `< 2 ms` baik pada halaman ke-1 maupun halaman ke-10.000.
2. **Nol `N+1` Queries (Wajib Operasi Himpunan `UNNEST` & `JSON_AGG`):**
   - Penyimpanan massal (presensi kelas, skor ujian, jurnal berbaris banyak, impor Excel) dieksekusi dalam 1 pernyataan SQL menggunakan `INSERT INTO ... SELECT * FROM UNNEST($1::uuid[], $2::smallint[], ...)`.
3. **Partisi Tabel Deklaratif (*Range Partitioning*):**
   - Tabel bervolume tinggi (`edu_attendance_records`, `pos_orders`, `fin_journal_lines`, `core_audit_logs`) menggunakan `PARTITION BY RANGE (created_at)` per bulan/semester. Partisi tahun ajaran lama tetap cepat diakses dan tidak membengkakkan indeks B-Tree periode aktif di RAM.
4. **Partial & Covering Indexes (`INCLUDE`) + *Materialized Views*:**
   - Seluruh indeks operasional menggunakan filter parsial `WHERE deleted_at IS NULL` (serta `WHERE status = 'UNPAID'` untuk tagihan aktif) dan klausa `INCLUDE (total_amount, due_date)` agar PostgreSQL melakukan *Index-Only Scan* tanpa membaca *heap* disk.
   - Laporan berat (`mv_accounting_trial_balance` dan `mv_spme_lkps_metrics`) menggunakan *Materialized Views* berindeks unik yang diperbarui di latar belakang melalui `REFRESH MATERIALIZED VIEW CONCURRENTLY`.
5. **Prepared Statement Cache & Connection Pooling:**
   - SQLx menyalakan *statement cache* per koneksi (menghapus biaya *parse/plan* CPU berulang di PostgreSQL), dipadukan dengan batas ukuran `PgPool` terukur dan **PgBouncer** (*transaction pooling*) pada instalasi skala besar.
