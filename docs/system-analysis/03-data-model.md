# 03 — Basis Data dan Aliran Data (revisi 2026-12-19)

Dokumen ini menggantikan revisi 2026-12-09. Isi tabel rinci merupakan snapshot basis data dev (`edutren_dev`,
migrasi sampai `20261210000093`) pada 2026-12-19; per 2026-12-21 terdapat **143 berkas migrasi** (terakhir
`20261221000117_storage_email_version_demo.sql`), **51 skema `m_*`**, dan **240 tabel modul** (`module_facts.json`).
Desain konvensi terkini ada di [`database-design.md`](../04-architecture/database-design.md).

---

## 1. Ringkasan

| Item | Nilai | Sumber |
|---|---|---|
| Migrasi inti (`backend/migrations/`) | sampai `20261210000093_k67_cleanup.sql` | direktori migrasi |
| Migrasi modul tercatat | 120 baris `_sqlx_migrations` | `_sqlx_migrations` |
| Tabel `public` (`core_*`) | 66 tabel dasar, plus `_sqlx_migrations` | `information_schema` |
| Skema modul `m_<modul>` | 36 | `pg_namespace` |
| Tabel modul | 211 | `information_schema` |
| Tabel modul dengan `FORCE` RLS | 211 dari 211 | `pg_class.relforcerowsecurity` |
| Tabel inti dengan `FORCE` RLS | 30 dari 66 | `pg_class.relforcerowsecurity` |
| Partisi | `core_audit_logs` (`relkind = p`) dengan partisi bulanan dan default | `pg_class` |

**Penamaan tabel tidak seragam.** Awalan seperti `cbt_`, `lms_`, `bk_`, `saf_`, `cur_`, dan `mod_` dipakai oleh
pengembang modul tanpa aturan tunggal. Banyak modul memakai `mod_` sebagai awalan utama, sementara modul lain
(mis. `edu_`, `pst_`, `ppdb_`, `stu_`) memakai awalan lain di skema yang sama. Dokumen lama yang mengelompokkan
tabel berdasarkan awalan tidak mencerminkan skema nyata dan sudah dihapus dari dokumen ini.

**Nama `core_tenants` tidak ada sebagai tabel.** Nama itu hanya muncul di nama berkas migrasi
`20261202000001_core_tenants.sql`. Tenancy memakai `core_foundations` dan `core_institutions` dengan `scope_type`
dan `scope_id`.

---

## 2. Tabel Inti (`public`)

66 tabel `core_*`. Pengelompokan dan daftar lengkap ada di
[`database-design.md`](../04-architecture/database-design.md) §4.

Tabel yang sudah dihapus oleh `20261210000093_k67_cleanup.sql` dan tidak boleh dibuat ulang:
`core_workspace_entitlements` dan `core_foundation_institution_links`.

---

## 3. Tabel Modul per Skema (`m_<modul>`)

Daftar ini dibangkitkan dari basis data dev pada 2026-12-19. Setiap tabel berada di skema modulnya, dan setiap
skema memiliki RLS `FORCE`.

| Skema | Jumlah | Tabel |
|---|---:|---|
| `m_academic` | 46 | `cur_curricula`, `edu_academic_periods`, `edu_academic_years`, `edu_calendar_events`, `edu_grade_levels`, `edu_promotion_batches`, `edu_promotion_items`, `edu_rooms`, `edu_schedule_substitutions`, `edu_schedules`, `edu_specializations`, `edu_study_group_memberships`, `edu_study_groups`, `edu_subjects`, `edu_teaching_assignments`, `edu_teaching_group_members`, `edu_time_slots`, `grd_components`, `grd_learning_objectives`, `grd_remedial_logs`, `grd_scores`, `pt_academic_leaves`, `pt_bap_logs`, `pt_ceremonies`, `pt_class_offerings`, `pt_concentrations`, `pt_courses`, `pt_faculties`, `pt_grades`, `pt_kkn_batches`, `pt_kkn_daily_logs`, `pt_kkn_groups`, `pt_krs_entries`, `pt_krs_items`, `pt_mbkm_rpl_conversions`, `pt_student_semesters`, `pt_study_programs`, `pt_theses`, `pt_tracer_studies`, `pt_yudisium_graduations`, `rpt_cards`, `rpt_cocurricular`, `rpt_dispensations`, `rpt_extracurricular_grades`, `rpt_report_periods`, `rpt_templates` |
| `m_accounting` | 6 | `mod_accounts`, `mod_budgets`, `mod_journal_account_mappings`, `mod_journal_lines`, `mod_journal_sources`, `mod_journals` |
| `m_appraisals` | 2 | `mod_appraisal_cycles`, `mod_appraisals` |
| `m_approvals` | 4 | `mod_approval_categories`, `mod_approval_policies`, `mod_approval_requests`, `mod_approval_steps` |
| `m_assets` | 4 | `mod_asset_depreciations`, `mod_asset_loans`, `mod_asset_tickets`, `mod_assets` |
| `m_attendance` | 1 | `mod_attendance` |
| `m_blog` | 2 | `cms_blog_categories`, `cms_blog_posts` |
| `m_boarding` | 14 | `edu_dorm_placements`, `edu_dormitories`, `edu_health_visits`, `edu_leave_permits`, `edu_tahfidz_logs`, `pst_halaqah_members`, `pst_halaqahs`, `pst_kitab_progress`, `pst_kitabs`, `pst_prayer_attendance`, `pst_room_inspections`, `pst_tahfidz_exams`, `pst_violations`, `pst_visits` |
| `m_cbt` | 8 | `cbt_anti_cheat_events`, `cbt_attempt_answers`, `cbt_exam_sessions`, `cbt_exams`, `cbt_proctor_reports`, `cbt_question_banks`, `cbt_questions`, `cbt_student_attempts` |
| `m_counseling` | 12 | `bk_anecdotal_notes`, `bk_behavior_contracts`, `bk_case_access`, `bk_cases`, `bk_classical_services`, `bk_home_visits`, `bk_interest_assessments`, `bk_parent_summons`, `bk_programs`, `bk_referrals`, `bk_requests`, `bk_sessions` |
| `m_courses` | 10 | `crs_assessments`, `crs_batches`, `crs_certificates`, `crs_competency_units`, `crs_enrollments`, `crs_placements`, `crs_programs`, `crs_ratings`, `crs_session_attendance`, `crs_sessions` |
| `m_elearning` | 7 | `lms_assignments`, `lms_class_announcements`, `lms_courses`, `lms_enrollments`, `lms_lessons`, `lms_quizzes`, `lms_submissions` |
| `m_employees` | 9 | `hr_employment_status_history`, `hr_employment_statuses`, `hr_functional_roles`, `hr_position_assignments`, `hr_positions`, `hr_sk_documents`, `hr_transfers`, `mod_employee_educations`, `mod_employees` |
| `m_evote` | 3 | `saf_evote_ballots`, `saf_evote_elections`, `saf_evote_voter_roll` |
| `m_expenses` | 1 | `mod_expense_claims` |
| `m_id_cards` | 2 | `mod_id_card_templates`, `mod_id_cards` |
| `m_industry` | 4 | `ind_bkk_jobs`, `ind_partners_dudi`, `ind_pkl_daily_journals`, `ind_pkl_placements` |
| `m_inventory` | 3 | `mod_inventory_items`, `mod_inventory_stock`, `mod_inventory_warehouses` |
| `m_invoicing` | 6 | `mod_invoice_adjustments`, `mod_invoice_allocations`, `mod_invoice_ledgers`, `mod_invoice_payment_charges`, `mod_invoice_payments`, `mod_invoices` |
| `m_journal` | 4 | `jrn_issues`, `jrn_journals`, `jrn_peer_reviews`, `jrn_submissions` |
| `m_letters` | 5 | `ltr_dispositions`, `ltr_incoming`, `ltr_requests`, `ltr_templates`, `mod_letters` |
| `m_library` | 5 | `lib_book_copies`, `lib_catalog_books`, `lib_circulations`, `lib_ebook_read_logs`, `lib_ebooks` |
| `m_lppm_activities` | 4 | `lppm_bkd_summaries`, `lppm_campus_activities`, `lppm_grants`, `lppm_outputs_hki` |
| `m_payroll` | 4 | `mod_payroll_rate_configs`, `mod_payroll_runs`, `mod_payroll_ter_brackets`, `mod_payslips` |
| `m_pddikti_connector` | 3 | `pddikti_entity_mappings`, `pddikti_sync_configs`, `pddikti_sync_jobs` |
| `m_pos` | 11 | `mod_pos_sale_items`, `mod_pos_sales`, `mod_pos_void_requests`, `pos_categories`, `pos_outlets`, `pos_products`, `pos_purchase_items`, `pos_purchases`, `pos_shifts`, `pos_stock_moves`, `pos_suppliers` |
| `m_quality_assurance` | 7 | `qa_ami_cycles`, `qa_ami_findings`, `qa_lkps_snapshots`, `qa_ptk_actions`, `qa_rtm_minutes`, `qa_spme_accreditations`, `qa_spmi_standards` |
| `m_recruitment` | 1 | `mod_applicants` |
| `m_repository` | 2 | `repo_item_files`, `repo_items` |
| `m_sign` | 1 | `mod_sign_documents` |
| `m_student_affairs` | 4 | `saf_discipline_points`, `saf_extracurriculars`, `saf_student_orgs`, `saf_warning_letters` |
| `m_students` | 4 | `mod_students`, `ppdb_applications`, `ppdb_waves`, `stu_transfers` |
| `m_teaching_modules` | 1 | `cur_teaching_modules` |
| `m_time_off` | 3 | `mod_leave_requests`, `mod_substitute_triggers`, `mod_time_off_balances` |
| `m_wallet` | 5 | `mod_savings`, `mod_savings_withdrawals`, `mod_wallet_mandates`, `mod_wallet_transactions`, `mod_wallets` |
| `m_website` | 3 | `cms_page_blocks`, `cms_pages`, `cms_websites` |

---

## 4. Hubungan Lintas Modul

- FK total: 373. Ke tabel inti: 91. Lintas modul (non-inti): 85 (`tools/analysis/fkscan.py`).
- Penghapusan 85 FK lintas modul ini adalah F3.01. Hingga itu, hubungan lintas modul tetap ada.
- Contoh yang tercatat: `m_teaching_modules` ke `m_academic` (`cur_teaching_modules.schedule_id`,
  `study_group_id`); `m_time_off` ke `m_approvals` (`mod_leave_requests.approval_id`); `m_time_off` ke
  `m_employees` (`employee_id` pada tiga tabel).

---

## 5. Kebijakan Akses Data

- Konteks tenant dibawa per koneksi dari token. Peran `edutren_app` tanpa `BYPASSRLS`.
- Peran `edutren` (URL dev dan uji) memiliki `BYPASSRLS`; uji tenant biasa tidak menegakkan RLS. Penegakan RLS
  diuji lewat `SET ROLE edutren_app` di `backend/tests/tenant/tests/cross_tenant.rs`.
- Hutang baca tanpa predikat scope: 112 temuan di `scope_debt.json` (F1.03).
- Empat tabel ber-scope belum memakai RLS (F1.04).

---

## 6. Aliran Data Utama

| Alur | Dari | Ke | Mekanisme |
|---|---|---|---|
| Persetujuan | `m_approvals.mod_approval_requests` | modul pemilik | outbox `core_integration_outbox`; konsumen keputusan belum diverifikasi (C-03 di 05) |
| Pembayaran tagihan | `m_invoicing.mod_invoice_payments` | `m_invoicing.mod_invoices` | `FOR UPDATE` dan `idempotency_key` |
| Penjualan POS | `m_pos.mod_pos_sales` | `m_wallet`, stok, jurnal | satu transaksi |
| Audit | modul apa pun | `core_audit_logs` | `AuditRecorder::record`, append-only |
| Jadwal dan job | `core_scheduled_jobs` | worker | `FOR UPDATE SKIP LOCKED` |

---

## 7. Yang Belum Ada

| Item | Tugas |
|---|---|
| Penyimpanan berkas privat (`file_key` tanpa penyimpanan) | F1.06 |
| Penghapusan FK lintas modul (85) | F3.01 |
| Partisi tabel transaksi selain audit, materialized view, PgBouncer | F6.06 |
| Constraint lama `AFFILIATED` di `core_institutions` dibersihkan lewat migrasi baru | belum ada tugas; migrasi `20261210000094_…` (lihat 06) |
| Kuantitas stok pecahan | keputusan pemilik |
