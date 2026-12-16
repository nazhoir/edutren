# 03 — Database & Data Flow

Sumber: 36 file migrasi di `backend/migrations/` (urut `20261202000001` → `20261209000240`), 146 nama tabel termasuk partisi default, dan RLS diaktifkan pada 129 tabel (sebagian lewat loop `DO` pada `20261206000040_rls_modules.sql`). Nama tabel di bawah diambil dari `CREATE TABLE` dan dikelompokkan berdasarkan prefiks dan modul pemilik. Kolom detail (tipe, FK, index) belum diinventarisasi satu per satu; **Perlu Klarifikasi** untuk relasi yang hanya diketahui dari nama.

---

## 1. Kelompok Tabel & Pemilik

| Kelompok | Prefiks | Pemilik | Tabel utama [AKTUAL] |
|---|---|---|---|
| Core identitas & org | `core_` | edutren-core | `core_foundations`, `core_institutions`, `core_foundation_institution_links`, `core_persons`, `core_users`, `core_context_memberships`, `core_refresh_tokens`, `core_activation_tokens`, `core_workspace_modules`, `core_workspace_entitlements`, `core_workspace_domains`, `core_module_placements`, `core_mobile_brand_configs`, `core_sequences`, `core_idempotency_keys`, `core_integration_outbox`, `core_audit_logs` (+ `_default`) |
| Modul umum | `mod_` | mod-* | Lihat §2 |
| Pendidikan | `edu_` | mod-academic, mod-boarding | `edu_academic_periods`, `edu_grade_levels`, `edu_specializations`, `edu_study_groups`, `edu_study_group_memberships`, `edu_schedules`, `edu_schedule_substitutions`, `edu_dormitories`, `edu_dorm_placements`, `edu_tahfidz_logs`, `edu_leave_permits`, `edu_health_visits` |
| Kurikulum & penilaian | `cur_`, `grd_`, `rpt_` | mod-academic, mod-teaching-modules | `cur_curricula`, `cur_teaching_modules`, `grd_components`, `grd_scores`, `grd_remedial_logs`, `rpt_templates`, `rpt_cards`, `rpt_dispensations` |
| LMS | `lms_` | mod-elearning | `lms_courses`, `lms_lessons`, `lms_assignments`, `lms_quizzes`, `lms_enrollments`, `lms_class_announcements` |
| CBT | `cbt_` | mod-cbt | `cbt_question_banks`, `cbt_questions`, `cbt_exams`, `cbt_exam_sessions`, `cbt_student_attempts`, `cbt_anti_cheat_events`, `cbt_proctor_reports` |
| BK | `bk_` | mod-counseling | `bk_cases`, `bk_sessions`, `bk_home_visits`, `bk_interest_assessments`, `bk_parent_summons` |
| Kesiswaan | `saf_` | mod-student-affairs | `saf_discipline_points`, `saf_warning_letters`, `saf_extracurriculars`, `saf_student_orgs`, `saf_evote_elections`, `saf_evote_ballots`, `saf_evote_voter_roll` |
| Industri | `ind_` | mod-industry | `ind_partners_dudi`, `ind_pkl_placements`, `ind_pkl_daily_journals`, `ind_bkk_jobs` |
| Perpustakaan | `lib_` | mod-library | `lib_catalog_books`, `lib_book_copies`, `lib_circulations`, `lib_ebooks`, `lib_ebook_read_logs` |
| Perguruan tinggi | `pt_` | mod-higher-ed | `pt_faculties`, `pt_study_programs`, `pt_concentrations`, `pt_krs_entries`, `pt_bap_logs`, `pt_theses`, `pt_kkn_batches`, `pt_kkn_groups`, `pt_kkn_daily_logs`, `pt_mbkm_rpl_conversions`, `pt_yudisium_graduations` |
| PDDIKTI | `pddikti_` | mod-pddikti | `pddikti_sync_configs`, `pddikti_sync_jobs`, `pddikti_entity_mappings` |
| Repository | `repo_` | mod-repository | `repo_items`, `repo_item_files` |
| Jurnal | `jrn_` | mod-journal | `jrn_journals`, `jrn_submissions`, `jrn_peer_reviews`, `jrn_issues` |
| Penjaminan mutu | `qa_` | mod-qa | `qa_spmi_standards`, `qa_ami_cycles`, `qa_ami_findings`, `qa_ptk_actions`, `qa_rtm_minutes`, `qa_spme_accreditations`, `qa_lkps_snapshots` |
| LPPM | `lppm_` | mod-qa | `lppm_grants`, `lppm_outputs_hki`, `lppm_bkd_summaries`, `lppm_campus_activities` |
| Website | `cms_` | mod-website | `cms_websites`, `cms_pages`, `cms_page_blocks`, `cms_blog_categories`, `cms_blog_posts` |

Catatan: `core_tenants` disebut di `GLOSARIUM.md` dan nama file migrasi `20261202000001_core_tenants.sql`, tetapi **tidak ada `CREATE TABLE core_tenants`** pada hasil pemindaian. Tenancy aktual dilakukan oleh `core_foundations`/`core_institutions` dan kolom `scope_type`/`scope_id` [AKTUAL]. Ini inkonsistensi dokumentasi (lihat M-05 di gap).

---

## 2. Tabel Modul Umum (`mod_*`) per Modul

| Modul | Tabel | Pola |
|---|---|---|
| approvals | `mod_approval_categories`, `mod_approval_requests`, `mod_approval_steps` | master kategori + transaksi request + detail step |
| sign | `mod_sign_documents` | transaksi (dokumen bersegel) |
| letters | `mod_letters` | transaksi |
| employees | `mod_employees`, `mod_employee_educations` | master (pegawai) + detail (pendidikan) |
| recruitment | `mod_applicants` | transaksi |
| time_off | `mod_leave_requests`, `mod_time_off_balances`, `mod_substitute_triggers` | transaksi + saldo + pemicu |
| payroll | `mod_payroll_runs`, `mod_payslips` | header periode + detail slip |
| appraisals | `mod_appraisal_cycles`, `mod_appraisals` | header siklus + transaksi |
| students | `mod_students` | master |
| attendance | `mod_attendance` | transaksi |
| invoicing | `mod_invoices`, `mod_invoice_ledgers` | transaksi + ledger |
| accounting | `mod_accounts`, `mod_journals`, `mod_journal_lines`, `mod_budgets` | master akun + jurnal header/detail + anggaran |
| expenses | `mod_expense_claims` | transaksi |
| wallet | `mod_wallets`, `mod_wallet_transactions`, `mod_savings`, `mod_savings_withdrawals` | master dompet + ledger + tabungan |
| pos | `mod_pos_sales`, `mod_pos_sale_items` | header + detail |
| inventory | `mod_inventory_warehouses`, `mod_inventory_items`, `mod_inventory_stock` | master gudang & barang + saldo stok |
| assets | `mod_assets`, `mod_asset_loans`, `mod_asset_tickets` | master + transaksi |
| id_cards | `mod_id_card_templates`, `mod_id_cards` | master template + kartu |

Tabel `mod_*` memakai pola yang sama: `id` (UUID, UUIDv7 menurut GUIDELINE §3.5), `scope_type`, `scope_id`, dan kolom uang `*_minor BIGINT`.

---

## 3. Primary Key, Foreign Key, dan Partial Unique Index

| Aspek | Keterangan [AKTUAL / REKOMENDASI] |
|---|---|
| Primary key | UUID (UUIDv7 untuk paginasi keyset, GUIDELINE §3.5). Verifikasi generator UUID per tabel: **Perlu Klarifikasi** |
| Foreign key | Tidak diverifikasi satu per satu. Lintas modul sebaiknya memakai UUID tanpa FK keras, sesuai batas modul (GUIDELINE §3.1) [R] |
| Partial unique index | `uq_edu_study_group_primary` (satu rombel induk per siswa per periode) [AKTUAL: GLOSARIUM] |
| Invarian periode aktif | Satu `is_active` per workspace untuk `edu_academic_periods` [AKTUAL: GLOSARIUM]; mekanisme dua langkah (GUIDELINE §4.6) |
| Sequence dokumen | `core_sequences` dipakai `SequenceNumberEngine` (nomor surat, faktur) [AKTUAL: `edutren-shared/src/sequence.rs`] |

---

## 4. Tenancy & RLS

- Setiap tabel modul memiliki `scope_type` ∈ {`FOUNDATION`, `INSTITUTION`} dan `scope_id`.
- Kebijakan RLS pada tabel modul: `USING (edutren_scope_allowed(scope_type, scope_id))` [AKTUAL: `20261206000040_rls_modules.sql:45`]. Migrasi itu memakai `EXECUTE format(...)` dalam loop untuk seluruh tabel modul.
- `begin_tenant_tx` (`edutren-core/src/db.rs`) menyetel konteks sesi sebelum query [AKTUAL: dipanggil di `mod-accounting`].
- Pertanyaan terbuka: apakah `edutren_scope_allowed` menerima hanya scope aktif, atau seluruh scope yang dimiliki pengguna? **Perlu Klarifikasi** (fungsi tidak dibaca pada analisis ini).
- Batas per unit kerja (misalnya guru hanya melihat rombelnya sendiri): **Missing**. Tenancy hanya sampai level scope lembaga.

---

## 5. Data Master vs Transaksi

| Jenis | Contoh | Catatan |
|---|---|---|
| Master (referensi) | `mod_accounts`, `mod_students`, `mod_employees`, `mod_inventory_items`, `mod_assets`, `edu_academic_periods`, `edu_grade_levels`, `edu_specializations`, `cur_curricula`, `pt_study_programs`, `core_workspace_modules` | Diubah jarang; perubahan perlu audit |
| Transaksi | `mod_invoices`, `mod_wallet_transactions`, `mod_pos_sales`, `mod_attendance`, `mod_leave_requests`, `mod_expense_claims`, `mod_approval_requests`, `cbt_student_attempts` | Volume tinggi; keyset pagination |
| Ledger (append-only) | `mod_invoice_ledgers`, `mod_wallet_transactions`, `mod_journal_lines`, `core_audit_logs` | Tidak boleh diubah; koreksi dengan entri baru [R] |
| Snapshot | `qa_lkps_snapshots`, `rpt_cards` | Dibekukan pada waktu tertentu |
| Staging/outbox | `core_integration_outbox`, `pddikti_sync_jobs` | Perlu worker dan retensi [Missing: worker] |

---

## 6. Status & Lifecycle Data

Status dari CHECK constraint [AKTUAL]: approval `PENDING/APPROVED/REJECTED/REVISION_REQUESTED`; tagihan `UNPAID/PARTIAL/PAID`; klaim `PENDING/APPROVED/REJECTED/PAID`; cuti `PENDING/APPROVED/REJECTED`; pelamar `APPLIED/SCREENING/INTERVIEW/OFFER/HIRED/REJECTED`; dompet `ACTIVE/FROZEN`; kartu `ACTIVE/REVOKED/EXPIRED`; dokumen sign `SEALED/REVOKED`; jurnal `POSTED/REVERSED`; payroll `DRAFT/POSTED`; aset `IN_USE/DAMAGED/DISPOSED`; tiket aset `OPEN/IN_PROGRESS/CLOSED`; outbox `PENDING/PROCESSED/FAILED`.

Lifecycle yang direkomendasikan per entitas utama:

```
Approval request : PENDING ──approve (langkah terakhir)──► APPROVED
                  │ └─approve (langkah berikut)──► PENDING (current_step+1)
                  ├─reject──► REJECTED                    (final)
                  └─REVISE──► REVISION_REQUESTED ──resubmit (pemohon)──► PENDING (langkah 1)
                  [CANCELLED: tidak ada di CHECK; rekomendasi T-034]
Invoice          : UNPAID ──bayar sebagian──► PARTIAL ──bayar sisa──► PAID
                  [VOID/CREDITED: tidak ada; rekomendasi T-043]
Leave            : PENDING ──► APPROVED | REJECTED         (keputusan di modul time_off)
Expense claim    : PENDING ──► PAID | REJECTED             (APPROVED ada di CHECK tetapi tidak pernah ditulis; lihat C-03)
Sign document    : SEALED ──► REVOKED (isi tak berubah, trigger BR-GOV-02; revisi = dokumen baru)
Payroll run      : DRAFT ──► POSTED                        (belum ada endpoint posting; T-090)
Wallet           : ACTIVE ◄──► FROZEN
CBT attempt      : IN_PROGRESS ──► SUBMITTED ──► GRADED    (skor dari klien; lihat C-05)
E-Vote           : DRAFT ──► OPEN ──► CLOSED ──► PUBLISHED
```

Status modul akademik/PT (dari CHECK constraint): sesi CBT `SCHEDULED/OPEN/CLOSED`; kasus BK `OPEN/MONITORING/CLOSED`; sesi BK `REQUESTED/SCHEDULED/DONE/CANCELLED`; PKL `PLANNED/ACTIVE/COMPLETED`; izin asrama `REQUESTED/APPROVED/REJECTED/RETURNED`; eksemplar buku `AVAILABLE/LOANED/LOST/DAMAGED`; modul ajar `DRAFT/SUBMITTED/APPROVED/PUBLISHED`; KRS `DRAFT/SUBMITTED/APPROVED/REJECTED`; tesis `PROPOSAL/SEMINAR/DEFENSE/REVISION/GRADUATED`; naskah jurnal `SUBMITTED/UNDER_REVIEW/ACCEPTED/REJECTED/PUBLISHED`; item repository `DRAFT/PUBLISHED/WITHDRAWN`; job PDDIKTI `QUEUED/RUNNING/SUCCESS/FAILED`; website `DRAFT/LIVE`, halaman `DRAFT/PUBLISHED`, artikel `DRAFT/PUBLISHED/ARCHIVED`.

---

## 7. Data yang Dibagikan Antar-Modul

| Data | Sumber | Pemakai | Mekanisme | Catatan |
|---|---|---|---|---|
| Identitas orang (NIK, nama, tanggal lahir) | `core_persons` [AKTUAL: tabel ada], `mod_students`, `mod_employees`, `mod_applicants` | semua modul | **Duplikasi** (lihat DM-01) | Belum ada satu referensi identitas |
| Pegawai | `mod_employees` | approvals, time_off, payroll, expenses, appraisals | UUID `employee_id` | Form memakai UUID manual (ketik) — rawan salah |
| Siswa | `mod_students` | invoicing, attendance, academic, cbt, library | UUID `student_id` | Form tagihan meminta UUID; tidak ada picker |
| Dompet | `mod_wallets` | pos, invoicing (auto-debit), id_cards | UUID dan `card_uid` | Kartu dan sidik jari |
| Persetujuan | `mod_approval_requests` | employees, letters, invoicing, expenses, time_off | `ApprovalBridge` + outbox | Outbox tanpa konsumen (C-03) |
| Dokumen tertanda tangan | `mod_sign_documents` | letters, cbt (berita acara), student_affairs (SP) | `sign_document_id` | |
| Nomor dokumen | `core_sequences` | letters, invoicing | `SequenceNumberEngine` | |
| Stok | `mod_inventory_stock` | pos | Potong stok (**Perlu Klarifikasi** apakah ada) | |
| Jurnal | `mod_journals` | expenses, invoicing, pos, payroll | Dugaan manual/event | **Perlu Klarifikasi** |
| Rombel & periode | `edu_study_groups`, `edu_academic_periods` | attendance, cbt, lms, rapor | UUID | Sumber kebenaran periode aktif |

---

## 8. Potensi Duplikasi Data (DM)

| ID | Temuan | Dampak | Rekomendasi |
|---|---|---|---|
| DM-01 (diturunkan) | Identitas orang: `core_persons` sudah terhubung lewat kolom `person_id` pada `mod_employees`, `mod_students`, `mod_applicants` dan fungsi `edutren_ensure_person()` (migrasi `20261207000010`, `20261209000190`). Yang tersisa: salinan nik/nama/tgl lahir di tiap `mod_*`, `person_id` masih nullable, dan pencarian berdasarkan scope aktif (institusi) sehingga NIK yang sama pada dua institusi satu yayasan dapat menjadi dua profil | Perbedaan data antar-modul; NIK bisa tidak konsisten; wali/siswa/GTK ganda | Satu sumber identitas di `core_persons` dengan referensi `person_id`; modul hanya menyimpan atribut modul-spesifik |
| DM-02 | Kelas siswa disimpan sebagai teks bebas (`mod_students.grade` diisi dari input teks) sementara ada `edu_grade_levels` dan `edu_study_groups` | Penulisan "VII-A" vs "7A" tidak seragam; laporan dan rapor tidak akurat | Ganti dengan FK ke `edu_study_groups`/`edu_grade_levels` |
| DM-03 | Status approval dan status sumber (`mod_expense_claims.status`, `approval_id`, `mod_leave_requests.status`) disimpan terpisah | Dua status bisa tidak sinkron (klaim APPROVED tetapi request masih PENDING) | Status sumber diturunkan dari approval atau diperbarui di transaksi yang sama, dengan invarian yang diuji |
| DM-04 | Dua tabel jurnal: `mod_journals` (accounting) dan `jrn_journals` (jurnal ilmiah PT) | Nama mirip, rawan salah pakai dan salah query | Ganti nama fisik (misal `acc_journals`) atau dokumentasikan secara eksplisit |
| DM-05 | Rumpun sekolah dan PT memakai prefiks berbeda (`edu_*` untuk periode/rombel, `pt_*` untuk fakultas/prodi/KRS), sementara `mod-higher-ed` dan `mod-academic` sama-sama digerbang `ModuleCode::Academic` (lihat SYSTEM_ANALYSIS §19 no. 2). Belum jelas tabel periode mana yang dipakai KRS dan BAP | Ambiguitas sumber periode akademik untuk PT | Tetapkan satu sumber periode akademik per workspace; dokumentasikan relasi `pt_krs_entries` ke periode |
| DM-06 | Saldo dompet (`mod_wallets`) dapat diturunkan dari `mod_wallet_transactions`; keduanya disimpan | Potensi selisih saldo | Pastikan update saldo dan ledger dalam satu transaksi dengan kunci baris; tambahkan pemeriksaan rekonsiliasi |
| DM-07 | Kolom `fine_amount NUMERIC(12,2)` (tepat), tetapi DTO Rust `f64` dan `::float8` pada SELECT (`mod-library/src/lib.rs:67,325,331,418`) | Pembulatan hanya di batas API | Representasi integer minor atau desimal di DTO (lihat M-16, T-100) |

---

## 9. ERD (Ringkas, Relasi Utama)

Diagram berikut menampilkan relasi inti. Relasi antar-modul lewat UUID tanpa FK keras (keputusan batas modul [R]). Relasi yang tidak dapat dipastikan ditandai `??`.

```mermaid
erDiagram
    core_foundations ||--o{ core_institutions : "menaungi (MANAGED)"
    core_foundation_institution_links }o--|| core_foundations : "yayasan"
    core_foundation_institution_links }o--|| core_institutions : "lembaga"
    core_persons ||--o{ core_context_memberships : "memiliki peran"
    core_users ||--o{ core_context_memberships : "menjadi anggota"
    core_users ||--o{ core_refresh_tokens : "sesi"
    core_institutions ||--o{ core_workspace_modules : "modul aktif (scope)"
    core_institutions ||--o{ core_workspace_domains : "domain"
    core_persons ||--o| mod_students : "identitas siswa ??"
    core_persons ||--o| mod_employees : "identitas pegawai ??"
    mod_students ||--o{ mod_invoices : "tagihan"
    mod_invoices ||--o{ mod_invoice_ledgers : "pembayaran"
    mod_students ||--o| mod_wallets : "dompet"
    mod_wallets ||--o{ mod_wallet_transactions : "ledger"
    mod_pos_sales ||--o{ mod_pos_sale_items : "item"
    mod_inventory_items ||--o{ mod_inventory_stock : "stok per gudang"
    mod_inventory_warehouses ||--o{ mod_inventory_stock : "lokasi"
    mod_employees ||--o{ mod_expense_claims : "klaim"
    mod_expense_claims }o--o| mod_approval_requests : "approval_id"
    mod_approval_requests ||--o{ mod_approval_steps : "tahap"
    mod_approval_categories ||--o{ mod_approval_requests : "kategori"
    mod_employees ||--o{ mod_leave_requests : "cuti"
    mod_employees ||--o{ mod_time_off_balances : "saldo"
    mod_letters }o--o| mod_sign_documents : "sign_document_id"
    edu_academic_periods ||--o{ edu_study_groups : "rombel"
    edu_study_groups ||--o{ edu_study_group_memberships : "anggota"
    edu_study_group_memberships }o--|| mod_students : "siswa ??"
    mod_students ||--o{ mod_attendance : "presensi ??"
```

---

## 10. Data Flow Antar-Proses

```
[Klien] ──JWT + scope──► [AuthContext] ──► [module_guard] ──► [Handler]
                                                              │
                         ┌────────────────────────────────────┤
                         ▼                                    ▼
                 [Tabel modul mod_*]              [ApprovalBridge]──► [core_integration_outbox]
                         │                                    │                 │
                         │                                    ▼                 ▼
                 [AuditRecorder]──► [core_audit_logs]   [mod_approval_*]   [worker ?? MISSING]
                         │
                 [SequenceNumberEngine]──► [core_sequences]
                 [DocumentPdfQrEngine]──► [mod_sign_documents] (PDF, SHA-256, QR)
                 [TabularStreamEngine]──► [mod_students] (impor Excel)
                 [pddikti client]──► [Neo Feeder API] ──► [pddikti_sync_jobs]
```

Ringkasan jalur tulis (keuangan): request → idempotency → guard → handler → transaksi (ledger + saldo) → audit → (jurnal, bila ada) → respons. Jalur baca: request → guard → SQL (RLS) → `ApiResponse`.

---

## 11. Rekomendasi Perubahan Struktur

| ID | Perubahan | Alasan | Prioritas |
|---|---|---|---|
| DB-01 | Ganti `f64` denda ke `BIGINT` sen | Integritas uang (DM-07) | High |
| DB-02 | Satukan identitas di `core_persons` | DM-01 | High |
| DB-03 | Ganti `mod_students.grade` teks ke FK | DM-02 | High |
| DB-04 | Invarian status approval vs sumber (trigger atau transaksi tunggal) | DM-03 | High |
| DB-05 | Tabel `core_notifications` dan `core_scheduled_jobs` | Notifikasi dan jadwal Missing | High |
| DB-06 | Pastikan `core_integration_outbox` punya `status`, `attempts`, `next_attempt_at`, `locked_at` untuk worker | C-03 | Critical |
| DB-07 | Partisi `core_audit_logs` yang sudah ada dipantau (partisi default menampung data yang belum punya partisi bulanan) | Risiko data masuk ke default partition | Medium |
| DB-08 | Ganti nama `mod_journals` atau tambah prefiks | DM-04 | Low |
| DB-09 | Tambah index keyset `(scope_type, scope_id, id)` pada tabel transaksi besar | Paginasi keyset (GUIDELINE §3.5) | Medium |
| DB-10 | Uji RLS: pengguna scope A tidak bisa membaca scope B (test integrasi) | Verifikasi isolasi | Critical |
