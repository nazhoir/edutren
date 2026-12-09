# 07 — Inventaris Endpoint Modul (dihasilkan dari kode)

Tabel ini dihasilkan otomatis dengan membaca fungsi `router()` pada setiap crate `mod-*` dan menelusuri badan handler beserta fungsi pembantu lokal satu tingkat. Prefix berasal dari `bins/postren-server/src/main.rs`. Endpoint inti (`auth`, `org`, `apps`, `domains`, `module_artifacts`) tidak termasuk di sini.

**Cara membaca kolom**

- **Guard**: `ROLE` = handler (atau helper lokalnya) memanggil `require_roles`/`require_superadmin`; `STEP` = peran divalidasi terhadap langkah approval (`role_matches_step`); `-` = tidak ditemukan pemeriksaan peran.
- **Scope**: handler memakai `active_module_scope()`/`scope_id`. `tidak` berarti tidak ada pemeriksaan tenant yang terlihat pada handler dan helper lokalnya.
- **Tulis**: metode bukan GET, atau badan memuat `INSERT/UPDATE/DELETE`.
- **Audit**: handler (atau helper lokal) memanggil `AuditRecorder`.
- Heuristik ini membaca teks kode. Guard yang dipanggil dari modul lain (misalnya `mod_invoicing::record_payment`) atau dari middleware tidak terdeteksi. Gunakan tabel ini sebagai **daftar periksa**, bukan bukti akhir.

## Ringkasan

| Metrik | Jumlah |
|---|---:|
| Pasangan endpoint-method modul | 309 |
| Memakai `AuthContext` | 303 |
| Publik (tanpa `AuthContext`) | 6 |
| Endpoint tulis | 184 |
| Endpoint tulis dengan guard peran | 183 |
| Endpoint tulis **tanpa** guard peran | 1 |
| Endpoint tulis yang mencatat audit | 9 |
| Endpoint terautentikasi tanpa pemeriksaan scope | 0 |

Endpoint terautentikasi tanpa pemeriksaan scope: tidak ada.

## Rekap per prefix

| Prefix | Total | Tulis | Tulis ber-guard | Tulis beraudit |
|---|---:|---:|---:|---:|
| `/academic` | 25 | 14 | 14 | 0 |
| `/accounting` | 9 | 5 | 5 | 0 |
| `/appraisals` | 6 | 3 | 3 | 0 |
| `/approvals` | 7 | 5 | 5 | 3 |
| `/assets` | 6 | 4 | 4 | 0 |
| `/attendance` | 3 | 2 | 2 | 0 |
| `/blog` | 5 | 3 | 3 | 0 |
| `/boarding` | 12 | 7 | 7 | 0 |
| `/cbt` | 14 | 9 | 9 | 0 |
| `/counseling` | 11 | 6 | 6 | 0 |
| `/elearning` | 11 | 6 | 6 | 0 |
| `/employees` | 4 | 2 | 2 | 0 |
| `/expenses` | 3 | 2 | 2 | 1 |
| `/higher_ed` | 25 | 14 | 14 | 0 |
| `/id_cards` | 4 | 3 | 3 | 0 |
| `/industry` | 9 | 5 | 5 | 0 |
| `/inventory` | 7 | 4 | 4 | 0 |
| `/invoicing` | 6 | 4 | 4 | 2 |
| `/journal` | 11 | 6 | 6 | 0 |
| `/letters` | 3 | 2 | 2 | 0 |
| `/library` | 10 | 6 | 6 | 0 |
| `/lppm` | 10 | 6 | 6 | 0 |
| `/payroll` | 6 | 3 | 3 | 0 |
| `/pddikti` | 9 | 5 | 5 | 0 |
| `/portal/invoicing` | 1 | 0 | 0 | 0 |
| `/pos` | 2 | 1 | 1 | 0 |
| `/public` | 3 | 0 | 0 | 0 |
| `/public/repository` | 1 | 0 | 0 | 0 |
| `/public/sign` | 2 | 1 | 0 | 0 |
| `/qa` | 17 | 11 | 11 | 0 |
| `/recruitment` | 4 | 3 | 3 | 0 |
| `/repository` | 7 | 4 | 4 | 0 |
| `/sign` | 4 | 2 | 2 | 2 |
| `/student_affairs` | 14 | 8 | 8 | 0 |
| `/students` | 3 | 2 | 2 | 0 |
| `/teaching_modules` | 5 | 4 | 4 | 0 |
| `/time_off` | 7 | 4 | 4 | 1 |
| `/wallet` | 14 | 12 | 12 | 0 |
| `/website` | 9 | 6 | 6 | 0 |

## Daftar lengkap

### `/academic`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/academic/curricula` | `list_curricula` | - | ya | - | - |
| POST | `/academic/curricula` | `create_curriculum` | ROLE | ya | ya | - |
| GET | `/academic/grade-components` | `list_components` | - | ya | - | - |
| POST | `/academic/grade-components` | `create_component` | ROLE | ya | ya | - |
| GET | `/academic/grade-components/{id}/scores` | `list_scores` | - | ya | - | - |
| POST | `/academic/grade-components/{id}/scores` | `upsert_score` | ROLE | ya | ya | - |
| GET | `/academic/grade-levels` | `list_grade_levels` | - | ya | - | - |
| POST | `/academic/grade-levels` | `create_grade_level` | ROLE | ya | ya | - |
| GET | `/academic/periods` | `list_periods` | - | ya | - | - |
| POST | `/academic/periods` | `create_period` | ROLE | ya | ya | - |
| POST | `/academic/periods/{id}/activate` | `activate_period` | ROLE | ya | ya | - |
| GET | `/academic/report-cards` | `list_report_cards` | - | ya | - | - |
| POST | `/academic/report-cards` | `create_report_card` | ROLE | ya | ya | - |
| POST | `/academic/report-cards/{id}/dispensations` | `grant_dispensation` | ROLE | ya | ya | - |
| GET | `/academic/report-templates` | `list_report_templates` | - | ya | - | - |
| POST | `/academic/report-templates` | `create_report_template` | ROLE | ya | ya | - |
| GET | `/academic/schedules` | `list_schedules` | - | ya | - | - |
| POST | `/academic/schedules` | `create_schedule` | ROLE | ya | ya | - |
| POST | `/academic/schedules/{id}/substitutions` | `create_substitution` | ROLE | ya | ya | - |
| GET | `/academic/specializations` | `list_specializations` | - | ya | - | - |
| POST | `/academic/specializations` | `create_specialization` | ROLE | ya | ya | - |
| GET | `/academic/study-groups` | `list_study_groups` | - | ya | - | - |
| POST | `/academic/study-groups` | `create_study_group` | ROLE | ya | ya | - |
| GET | `/academic/study-groups/{id}/members` | `list_members` | - | ya | - | - |
| POST | `/academic/study-groups/{id}/members` | `join_group` | ROLE | ya | ya | - |

### `/accounting`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/accounting/` | `list_accounts` | - | ya | - | - |
| POST | `/accounting/` | `create_account` | ROLE | ya | ya | - |
| GET | `/accounting/accounts` | `list_accounts` | - | ya | - | - |
| POST | `/accounting/accounts` | `create_account` | ROLE | ya | ya | - |
| GET | `/accounting/budgets` | `list_budgets` | - | ya | - | - |
| POST | `/accounting/budgets` | `create_budget` | ROLE | ya | ya | - |
| GET | `/accounting/journals` | `list_journals` | - | ya | - | - |
| POST | `/accounting/journals` | `create_journal` | ROLE | ya | ya | - |
| POST | `/accounting/journals/{id}/reverse` | `reverse_journal` | ROLE | ya | ya | - |

### `/appraisals`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/appraisals/` | `list_appraisals` | - | ya | - | - |
| POST | `/appraisals/` | `create_appraisal` | ROLE | ya | ya | - |
| GET | `/appraisals/cycles` | `list_cycles` | - | ya | - | - |
| POST | `/appraisals/cycles` | `create_cycle` | ROLE | ya | ya | - |
| GET | `/appraisals/records` | `list_appraisals` | - | ya | - | - |
| POST | `/appraisals/records` | `create_appraisal` | ROLE | ya | ya | - |

### `/approvals`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/approvals/` | `list` | - | ya | - | - |
| POST | `/approvals/` | `create` | ROLE | ya | ya | - |
| GET | `/approvals/categories` | `list_categories` | - | ya | - | - |
| POST | `/approvals/categories` | `create_category` | ROLE | ya | ya | - |
| POST | `/approvals/{id}/cancel` | `cancel` | ROLE | ya | ya | ya |
| POST | `/approvals/{id}/decide` | `decide` | STEP | ya | ya | ya |
| POST | `/approvals/{id}/resubmit` | `resubmit` | ROLE | ya | ya | ya |

### `/assets`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/assets/` | `list` | - | ya | - | - |
| POST | `/assets/` | `create_asset` | ROLE | ya | ya | - |
| POST | `/assets/loans/{id}/return` | `return_loan` | ROLE | ya | ya | - |
| GET | `/assets/{id}/depreciation` | `depreciation` | - | ya | - | - |
| POST | `/assets/{id}/loans` | `create_loan` | ROLE | ya | ya | - |
| POST | `/assets/{id}/tickets` | `create_ticket` | ROLE | ya | ya | - |

### `/attendance`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/attendance/` | `list` | - | ya | - | - |
| POST | `/attendance/` | `create` | ROLE | ya | ya | - |
| POST | `/attendance/fingerprint` | `fingerprint` | ROLE | ya | ya | - |

### `/blog`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/blog/categories` | `list_categories` | - | ya | - | - |
| POST | `/blog/categories` | `create_category` | ROLE | ya | ya | - |
| GET | `/blog/posts` | `list_posts` | - | ya | - | - |
| POST | `/blog/posts` | `create_post` | ROLE | ya | ya | - |
| POST | `/blog/posts/{id}/status` | `set_post_status` | ROLE | ya | ya | - |

### `/boarding`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/boarding/dormitories` | `list_dormitories` | - | ya | - | - |
| POST | `/boarding/dormitories` | `create_dormitory` | ROLE | ya | ya | - |
| GET | `/boarding/health-visits` | `list_health` | - | ya | - | - |
| POST | `/boarding/health-visits` | `create_health` | ROLE | ya | ya | - |
| GET | `/boarding/leave-permits` | `list_permits` | - | ya | - | - |
| POST | `/boarding/leave-permits` | `create_permit` | ROLE | ya | ya | - |
| POST | `/boarding/leave-permits/{id}/status` | `set_permit_status` | ROLE | ya | ya | - |
| GET | `/boarding/placements` | `list_placements` | - | ya | - | - |
| POST | `/boarding/placements` | `create_placement` | ROLE | ya | ya | - |
| POST | `/boarding/placements/{id}/checkout` | `checkout` | ROLE | ya | ya | - |
| GET | `/boarding/tahfidz` | `list_tahfidz` | - | ya | - | - |
| POST | `/boarding/tahfidz` | `create_tahfidz` | ROLE | ya | ya | - |

### `/cbt`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| POST | `/cbt/attempts/{id}/anti-cheat` | `log_anti_cheat` | ROLE | ya | ya | - |
| POST | `/cbt/attempts/{id}/submit` | `submit_attempt` | ROLE | ya | ya | - |
| GET | `/cbt/banks` | `list_banks` | - | ya | - | - |
| POST | `/cbt/banks` | `create_bank` | ROLE | ya | ya | - |
| GET | `/cbt/banks/{id}/questions` | `list_questions` | - | ya | - | - |
| POST | `/cbt/banks/{id}/questions` | `create_question` | ROLE | ya | ya | - |
| GET | `/cbt/exams` | `list_exams` | - | ya | - | - |
| POST | `/cbt/exams` | `create_exam` | ROLE | ya | ya | - |
| GET | `/cbt/exams/{id}/sessions` | `list_sessions` | - | ya | - | - |
| POST | `/cbt/exams/{id}/sessions` | `create_session` | ROLE | ya | ya | - |
| GET | `/cbt/sessions/{id}/attempts` | `list_attempts` | - | ya | - | - |
| POST | `/cbt/sessions/{id}/attempts` | `start_attempt` | ROLE | ya | ya | - |
| POST | `/cbt/sessions/{id}/proctor-report` | `proctor_report` | ROLE | ya | ya | - |
| POST | `/cbt/sessions/{id}/status` | `set_session_status` | ROLE | ya | ya | - |

### `/counseling`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/counseling/cases` | `list_cases` | - | ya | - | - |
| POST | `/counseling/cases` | `create_case` | ROLE | ya | ya | - |
| GET | `/counseling/home-visits` | `list_home_visits` | - | ya | - | - |
| POST | `/counseling/home-visits` | `create_home_visit` | ROLE | ya | ya | - |
| GET | `/counseling/interests` | `list_interests` | - | ya | - | - |
| POST | `/counseling/interests` | `create_interest` | ROLE | ya | ya | - |
| GET | `/counseling/sessions` | `list_sessions` | - | ya | - | - |
| POST | `/counseling/sessions` | `create_session` | ROLE | ya | ya | - |
| POST | `/counseling/sessions/{id}/status` | `set_session_status` | ROLE | ya | ya | - |
| GET | `/counseling/summons` | `list_summons` | - | ya | - | - |
| POST | `/counseling/summons` | `create_summons` | ROLE | ya | ya | - |

### `/elearning`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/elearning/courses` | `list_courses` | - | ya | - | - |
| POST | `/elearning/courses` | `create_course` | ROLE | ya | ya | - |
| GET | `/elearning/courses/{id}/announcements` | `list_announcements` | - | ya | - | - |
| POST | `/elearning/courses/{id}/announcements` | `create_announcement` | ROLE | ya | ya | - |
| GET | `/elearning/courses/{id}/assignments` | `list_assignments` | - | ya | - | - |
| POST | `/elearning/courses/{id}/assignments` | `create_assignment` | ROLE | ya | ya | - |
| POST | `/elearning/courses/{id}/enroll` | `enroll` | ROLE | ya | ya | - |
| GET | `/elearning/courses/{id}/lessons` | `list_lessons` | - | ya | - | - |
| POST | `/elearning/courses/{id}/lessons` | `create_lesson` | ROLE | ya | ya | - |
| GET | `/elearning/courses/{id}/quizzes` | `list_quizzes` | - | ya | - | - |
| POST | `/elearning/courses/{id}/quizzes` | `create_quiz` | ROLE | ya | ya | - |

### `/employees`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/employees/` | `list` | - | ya | - | - |
| POST | `/employees/` | `create` | ROLE | ya | ya | - |
| GET | `/employees/{id}/educations` | `list_educations` | - | ya | - | - |
| POST | `/employees/{id}/sk` | `create_sk` | ROLE | ya | ya | - |

### `/expenses`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/expenses/` | `list` | - | ya | - | - |
| POST | `/expenses/` | `create_claim` | ROLE | ya | ya | - |
| POST | `/expenses/{id}/pay` | `pay` | ROLE | ya | ya | ya |

### `/higher_ed`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/higher_ed/bap` | `list_bap` | - | ya | - | - |
| POST | `/higher_ed/bap` | `create_bap` | ROLE | ya | ya | - |
| GET | `/higher_ed/concentrations` | `list_concentrations` | - | ya | - | - |
| POST | `/higher_ed/concentrations` | `create_concentration` | ROLE | ya | ya | - |
| GET | `/higher_ed/faculties` | `list_faculties` | - | ya | - | - |
| POST | `/higher_ed/faculties` | `create_faculty` | ROLE | ya | ya | - |
| GET | `/higher_ed/kkn/batches` | `list_batches` | - | ya | - | - |
| POST | `/higher_ed/kkn/batches` | `create_batch` | ROLE | ya | ya | - |
| GET | `/higher_ed/kkn/groups` | `list_groups` | - | ya | - | - |
| POST | `/higher_ed/kkn/groups` | `create_group` | ROLE | ya | ya | - |
| GET | `/higher_ed/kkn/logs` | `list_kkn_logs` | - | ya | - | - |
| POST | `/higher_ed/kkn/logs` | `create_kkn_log` | ROLE | ya | ya | - |
| GET | `/higher_ed/krs` | `list_krs` | - | ya | - | - |
| POST | `/higher_ed/krs` | `create_krs` | ROLE | ya | ya | - |
| POST | `/higher_ed/krs/{id}/status` | `set_krs_status` | ROLE | ya | ya | - |
| GET | `/higher_ed/mbkm` | `list_mbkm` | - | ya | - | - |
| POST | `/higher_ed/mbkm` | `create_mbkm` | ROLE | ya | ya | - |
| POST | `/higher_ed/mbkm/{id}/status` | `set_mbkm_status` | ROLE | ya | ya | - |
| GET | `/higher_ed/study-programs` | `list_programs` | - | ya | - | - |
| POST | `/higher_ed/study-programs` | `create_program` | ROLE | ya | ya | - |
| GET | `/higher_ed/theses` | `list_theses` | - | ya | - | - |
| POST | `/higher_ed/theses` | `create_thesis` | ROLE | ya | ya | - |
| POST | `/higher_ed/theses/{id}/stage` | `set_thesis_stage` | ROLE | ya | ya | - |
| GET | `/higher_ed/yudisium` | `list_yudisium` | - | ya | - | - |
| POST | `/higher_ed/yudisium` | `create_yudisium` | ROLE | ya | ya | - |

### `/id_cards`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/id_cards/` | `list` | - | ya | - | - |
| POST | `/id_cards/` | `issue` | ROLE | ya | ya | - |
| POST | `/id_cards/templates` | `create_template` | ROLE | ya | ya | - |
| POST | `/id_cards/{id}/revoke` | `revoke` | ROLE | ya | ya | - |

### `/industry`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/industry/bkk-jobs` | `list_jobs` | - | ya | - | - |
| POST | `/industry/bkk-jobs` | `create_job` | ROLE | ya | ya | - |
| POST | `/industry/journals/{id}/validate` | `validate_journal` | ROLE | ya | ya | - |
| GET | `/industry/partners` | `list_partners` | - | ya | - | - |
| POST | `/industry/partners` | `create_partner` | ROLE | ya | ya | - |
| GET | `/industry/placements` | `list_placements` | - | ya | - | - |
| POST | `/industry/placements` | `create_placement` | ROLE | ya | ya | - |
| GET | `/industry/placements/{id}/journals` | `list_journals` | - | ya | - | - |
| POST | `/industry/placements/{id}/journals` | `create_journal` | ROLE | ya | ya | - |

### `/inventory`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/inventory/` | `list_items` | - | ya | - | - |
| POST | `/inventory/` | `create_item` | ROLE | ya | ya | - |
| GET | `/inventory/items` | `list_items` | - | ya | - | - |
| POST | `/inventory/items` | `create_item` | ROLE | ya | ya | - |
| POST | `/inventory/items/{id}/adjust` | `adjust` | ROLE | ya | ya | - |
| GET | `/inventory/warehouses` | `list_warehouses` | - | ya | - | - |
| POST | `/inventory/warehouses` | `create_warehouse` | ROLE | ya | ya | - |

### `/invoicing`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/invoicing/` | `list` | - | ya | - | - |
| POST | `/invoicing/` | `create` | ROLE | ya | ya | ya |
| POST | `/invoicing/{id}/credit-notes` | `credit_note` | ROLE | ya | ya | - |
| GET | `/invoicing/{id}/ledger` | `ledger` | - | ya | - | - |
| POST | `/invoicing/{id}/pay` | `pay` | ROLE | ya | ya | ya |
| POST | `/invoicing/{id}/void` | `void_invoice` | ROLE | ya | ya | - |

### `/journal`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/journal/journals` | `list_journals` | - | ya | - | - |
| POST | `/journal/journals` | `create_journal` | ROLE | ya | ya | - |
| GET | `/journal/journals/{id}/issues` | `list_issues` | - | ya | - | - |
| POST | `/journal/journals/{id}/issues` | `create_issue` | ROLE | ya | ya | - |
| GET | `/journal/submissions` | `list_submissions` | - | ya | - | - |
| POST | `/journal/submissions` | `create_submission` | ROLE | ya | ya | - |
| GET | `/journal/submissions/{id}/review-package` | `review_package` | - | ya | - | - |
| GET | `/journal/submissions/{id}/reviews` | `list_reviews` | - | ya | - | - |
| POST | `/journal/submissions/{id}/reviews` | `create_review` | ROLE | ya | ya | - |
| POST | `/journal/submissions/{id}/reviews/{review_id}/complete` | `complete_review` | ROLE | ya | ya | - |
| POST | `/journal/submissions/{id}/status` | `set_submission_status` | ROLE | ya | ya | - |

### `/letters`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/letters/` | `list` | - | ya | - | - |
| POST | `/letters/` | `create` | ROLE | ya | ya | - |
| POST | `/letters/{id}/sign` | `sign_letter` | ROLE | ya | ya | - |

### `/library`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/library/books` | `list_books` | - | ya | - | - |
| POST | `/library/books` | `create_book` | ROLE | ya | ya | - |
| GET | `/library/books/{id}/copies` | `list_copies` | - | ya | - | - |
| POST | `/library/books/{id}/copies` | `create_copy` | ROLE | ya | ya | - |
| GET | `/library/circulations` | `list_circulations` | - | ya | - | - |
| POST | `/library/circulations` | `borrow` | ROLE | ya | ya | - |
| POST | `/library/circulations/{id}/return` | `return_copy` | ROLE | ya | ya | - |
| GET | `/library/ebooks` | `list_ebooks` | - | ya | - | - |
| POST | `/library/ebooks` | `create_ebook` | ROLE | ya | ya | - |
| POST | `/library/ebooks/{id}/read` | `log_read` | ROLE | ya | ya | - |

### `/lppm`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/lppm/activities` | `list_activities` | - | ya | - | - |
| POST | `/lppm/activities` | `create_activity` | ROLE | ya | ya | - |
| POST | `/lppm/activities/{id}/status` | `set_activity_status` | ROLE | ya | ya | - |
| GET | `/lppm/bkd` | `list_bkd` | - | ya | - | - |
| POST | `/lppm/bkd` | `upsert_bkd` | ROLE | ya | ya | - |
| GET | `/lppm/grants` | `list_grants` | - | ya | - | - |
| POST | `/lppm/grants` | `create_grant` | ROLE | ya | ya | - |
| POST | `/lppm/grants/{id}/status` | `set_grant_status` | ROLE | ya | ya | - |
| GET | `/lppm/outputs` | `list_outputs` | - | ya | - | - |
| POST | `/lppm/outputs` | `create_output` | ROLE | ya | ya | - |

### `/payroll`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/payroll/` | `list_runs` | - | ya | - | - |
| POST | `/payroll/` | `create_run` | ROLE | ya | ya | - |
| GET | `/payroll/runs` | `list_runs` | - | ya | - | - |
| POST | `/payroll/runs` | `create_run` | ROLE | ya | ya | - |
| GET | `/payroll/runs/{id}/payslips` | `list_payslips` | - | ya | - | - |
| POST | `/payroll/runs/{id}/payslips` | `create_payslip` | ROLE | ya | ya | - |

### `/pddikti`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/pddikti/configs` | `list_configs` | - | ya | - | - |
| POST | `/pddikti/configs` | `create_config` | ROLE | ya | ya | - |
| GET | `/pddikti/jobs` | `list_jobs` | - | ya | - | - |
| POST | `/pddikti/jobs` | `create_job` | ROLE | ya | ya | - |
| POST | `/pddikti/jobs/csv` | `create_job_csv` | ROLE | ya | ya | - |
| GET | `/pddikti/jobs/{id}` | `get_job` | - | ya | - | - |
| POST | `/pddikti/jobs/{id}/dispatch` | `dispatch_job` | ROLE | ya | ya | - |
| GET | `/pddikti/mappings` | `list_mappings` | - | ya | - | - |
| POST | `/pddikti/mappings` | `create_mapping` | ROLE | ya | ya | - |

### `/portal/invoicing`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/invoicing/` | `portal_list` | ROLE | ya | - | - |

### `/pos`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/pos/` | `list` | - | ya | - | - |
| POST | `/pos/` | `create_sale` | ROLE | ya | ya | - |

### `/public`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/public/websites/{slug}` | `public_website` | - | publik | - | - |
| GET | `/public/websites/{slug}/posts` | `public_posts` | - | publik | - | - |
| GET | `/public/websites/{slug}/posts/{post_slug}` | `public_post` | - | publik | - | - |

### `/public/repository`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/public/repository/repository/oai` | `oai` | - | publik | - | - |

### `/public/sign`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/public/sign/verify/{id}` | `public_verify` | - | publik | - | - |
| POST | `/public/sign/verify/{id}/check-file` | `public_check_file` | - | publik | ya | - |

### `/qa`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/qa/accreditations` | `list_accreditations` | - | ya | - | - |
| POST | `/qa/accreditations` | `create_accreditation` | ROLE | ya | ya | - |
| POST | `/qa/accreditations/{id}/lkps/{table_code}/generate` | `generate_lkps` | ROLE | ya | ya | - |
| POST | `/qa/accreditations/{id}/status` | `set_accreditation_status` | ROLE | ya | ya | - |
| GET | `/qa/cycles` | `list_cycles` | - | ya | - | - |
| POST | `/qa/cycles` | `create_cycle` | ROLE | ya | ya | - |
| POST | `/qa/cycles/{id}/status` | `set_cycle_status` | ROLE | ya | ya | - |
| GET | `/qa/findings` | `list_findings` | - | ya | - | - |
| POST | `/qa/findings` | `create_finding` | ROLE | ya | ya | - |
| GET | `/qa/findings/{id}/ptk` | `list_ptk` | - | ya | - | - |
| POST | `/qa/findings/{id}/ptk` | `create_ptk` | ROLE | ya | ya | - |
| POST | `/qa/findings/{id}/status` | `set_finding_status` | ROLE | ya | ya | - |
| POST | `/qa/ptk/{id}/verify` | `verify_ptk` | ROLE | ya | ya | - |
| GET | `/qa/rtm` | `list_rtm` | - | ya | - | - |
| POST | `/qa/rtm` | `create_rtm` | ROLE | ya | ya | - |
| GET | `/qa/standards` | `list_standards` | - | ya | - | - |
| POST | `/qa/standards` | `create_standard` | ROLE | ya | ya | - |

### `/recruitment`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/recruitment/` | `list` | - | ya | - | - |
| POST | `/recruitment/` | `create` | ROLE | ya | ya | - |
| POST | `/recruitment/{id}/convert` | `convert` | ROLE | ya | ya | - |
| POST | `/recruitment/{id}/stage` | `move_stage` | ROLE | ya | ya | - |

### `/repository`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/repository/items` | `list_items` | - | ya | - | - |
| POST | `/repository/items` | `create_item` | ROLE | ya | ya | - |
| POST | `/repository/items/from-thesis/{thesis_id}` | `ingest_thesis` | ROLE | ya | ya | - |
| GET | `/repository/items/{id}` | `get_item` | - | ya | - | - |
| GET | `/repository/items/{id}/files` | `list_files` | - | ya | - | - |
| POST | `/repository/items/{id}/files` | `create_file` | ROLE | ya | ya | - |
| POST | `/repository/items/{id}/status` | `set_item_status` | ROLE | ya | ya | - |

### `/sign`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/sign/` | `list` | - | ya | - | - |
| POST | `/sign/` | `create` | ROLE | ya | ya | ya |
| GET | `/sign/{id}/pdf` | `pdf` | - | ya | - | - |
| POST | `/sign/{id}/revoke` | `revoke` | ROLE | ya | ya | ya |

### `/student_affairs`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/student_affairs/discipline-points` | `list_points` | - | ya | - | - |
| POST | `/student_affairs/discipline-points` | `create_points` | ROLE | ya | ya | - |
| GET | `/student_affairs/evote/elections` | `list_elections` | - | ya | - | - |
| POST | `/student_affairs/evote/elections` | `create_election` | ROLE | ya | ya | - |
| POST | `/student_affairs/evote/elections/{id}/ballots` | `cast_ballot` | ROLE | ya | ya | - |
| GET | `/student_affairs/evote/elections/{id}/results` | `results` | - | ya | - | - |
| POST | `/student_affairs/evote/elections/{id}/status` | `set_election_status` | ROLE | ya | ya | - |
| POST | `/student_affairs/evote/elections/{id}/voters` | `add_voter` | ROLE | ya | ya | - |
| GET | `/student_affairs/extracurriculars` | `list_extracurriculars` | - | ya | - | - |
| POST | `/student_affairs/extracurriculars` | `create_extracurricular` | ROLE | ya | ya | - |
| GET | `/student_affairs/orgs` | `list_orgs` | - | ya | - | - |
| POST | `/student_affairs/orgs` | `create_org` | ROLE | ya | ya | - |
| GET | `/student_affairs/warning-letters` | `list_letters` | - | ya | - | - |
| POST | `/student_affairs/warning-letters` | `create_letter` | ROLE | ya | ya | - |

### `/students`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/students/` | `list` | - | ya | - | - |
| POST | `/students/` | `create` | ROLE | ya | ya | - |
| POST | `/students/import` | `import_students` | ROLE | ya | ya | - |

### `/teaching_modules`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/teaching_modules/` | `list` | - | ya | - | - |
| POST | `/teaching_modules/` | `create` | ROLE | ya | ya | - |
| POST | `/teaching_modules/{id}/approve` | `approve` | ROLE | ya | ya | - |
| POST | `/teaching_modules/{id}/publish` | `publish` | ROLE | ya | ya | - |
| POST | `/teaching_modules/{id}/submit` | `submit` | ROLE | ya | ya | - |

### `/time_off`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/time_off/` | `list_requests` | - | ya | - | - |
| POST | `/time_off/` | `create_request` | ROLE | ya | ya | - |
| GET | `/time_off/balances` | `list_balances` | - | ya | - | - |
| POST | `/time_off/balances` | `create_balance` | ROLE | ya | ya | - |
| GET | `/time_off/requests` | `list_requests` | - | ya | - | - |
| POST | `/time_off/requests` | `create_request` | ROLE | ya | ya | - |
| POST | `/time_off/requests/{id}/decide` | `decide` | ROLE | ya | ya | ya |

### `/wallet`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/wallet/` | `list` | - | ya | - | - |
| POST | `/wallet/` | `create` | ROLE | ya | ya | - |
| POST | `/wallet/{id}/auto-debit` | `auto_debit` | ROLE | ya | ya | - |
| POST | `/wallet/{id}/debit` | `debit` | ROLE | ya | ya | - |
| POST | `/wallet/{id}/internal-transfer` | `internal_transfer` | ROLE | ya | ya | - |
| PATCH | `/wallet/{id}/limit` | `set_limit` | ROLE | ya | ya | - |
| POST | `/wallet/{id}/mandates` | `create_mandate` | ROLE | ya | ya | - |
| POST | `/wallet/{id}/mandates/{mandate_id}/revoke` | `revoke_mandate` | ROLE | ya | ya | - |
| POST | `/wallet/{id}/pin` | `enroll_pin` | ROLE | ya | ya | - |
| POST | `/wallet/{id}/savings` | `create_savings` | ROLE | ya | ya | - |
| GET | `/wallet/{id}/savings/withdrawals` | `list_withdrawals` | - | ya | - | - |
| POST | `/wallet/{id}/savings/{savings_id}/save` | `save` | ROLE | ya | ya | - |
| POST | `/wallet/{id}/savings/{savings_id}/withdraw` | `withdraw_savings` | ROLE | ya | ya | - |
| POST | `/wallet/{id}/topup` | `topup` | ROLE | ya | ya | - |

### `/website`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/website/pages/{id}/blocks` | `list_blocks` | - | ya | - | - |
| POST | `/website/pages/{id}/blocks` | `create_block` | ROLE | ya | ya | - |
| POST | `/website/pages/{id}/status` | `set_page_status` | ROLE | ya | ya | - |
| GET | `/website/websites` | `list_websites` | - | ya | - | - |
| POST | `/website/websites` | `create_website` | ROLE | ya | ya | - |
| POST | `/website/websites/{id}/domain` | `set_domain` | ROLE | ya | ya | - |
| GET | `/website/websites/{id}/pages` | `list_pages` | - | ya | - | - |
| POST | `/website/websites/{id}/pages` | `create_page` | ROLE | ya | ya | - |
| POST | `/website/websites/{id}/status` | `set_website_status` | ROLE | ya | ya | - |

