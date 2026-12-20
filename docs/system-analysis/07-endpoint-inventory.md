# 07 — Inventaris Endpoint Modul (dihasilkan dari kode)

Tabel ini dihasilkan otomatis dengan membaca fungsi `router()` pada setiap crate `mod-*` dan menelusuri badan handler beserta fungsi pembantu lokal satu tingkat. Prefix berasal dari `bins/edutren-server/src/main.rs`. Endpoint inti (`auth`, `org`, `apps`, `domains`, `module_artifacts`) tidak termasuk di sini.

**Cara membaca kolom**

- **Guard**: `ROLE` = handler (atau helper lokalnya) memanggil `require_roles`/`require_superadmin`; `STEP` = peran divalidasi terhadap langkah approval (`role_matches_step`); `-` = tidak ditemukan pemeriksaan peran.
- **Scope**: handler memakai `active_module_scope()`/`scope_id`. `tidak` berarti tidak ada pemeriksaan tenant yang terlihat pada handler dan helper lokalnya.
- **Tulis**: metode bukan GET, atau badan memuat `INSERT/UPDATE/DELETE`.
- **Audit**: handler (atau helper lokal) memanggil `AuditRecorder`.
- Heuristik ini membaca teks kode. Guard yang dipanggil dari modul lain (misalnya `mod_invoicing::record_payment`) atau dari middleware tidak terdeteksi. Gunakan tabel ini sebagai **daftar periksa**, bukan bukti akhir.

## Ringkasan

| Metrik | Jumlah |
|---|---:|
| Pasangan endpoint-method modul | 416 |
| Memakai `AuthContext` | 407 |
| Publik (tanpa `AuthContext`) | 9 |
| Endpoint tulis | 218 |
| Endpoint tulis dengan guard peran | 218 |
| Endpoint tulis **tanpa** guard peran | 0 |
| Endpoint tulis yang mencatat audit | 218 |
| Endpoint terautentikasi tanpa pemeriksaan scope | 4 |

Endpoint terautentikasi tanpa pemeriksaan scope: `POST /invoicing/{id}/gateway-charge`, `POST /invoicing/parent-invoices`, `POST /invoicing/parent-invoices/{id}/pay`, `POST /letters/`.

## Rekap per prefix

| Prefix | Total | Tulis | Tulis ber-guard | Tulis beraudit |
|---|---:|---:|---:|---:|
| `/academic` | 36 | 19 | 19 | 19 |
| `/accounting` | 11 | 6 | 6 | 6 |
| `/appraisals` | 6 | 3 | 3 | 3 |
| `/approvals` | 8 | 5 | 5 | 5 |
| `/assets` | 6 | 4 | 4 | 4 |
| `/attendance` | 3 | 2 | 2 | 2 |
| `/blog` | 5 | 3 | 3 | 3 |
| `/boarding` | 13 | 7 | 7 | 7 |
| `/cbt` | 13 | 6 | 6 | 6 |
| `/counseling` | 15 | 7 | 7 | 7 |
| `/courses` | 10 | 5 | 5 | 5 |
| `/elearning` | 11 | 6 | 6 | 6 |
| `/employees` | 22 | 11 | 11 | 11 |
| `/evote` | 5 | 3 | 3 | 3 |
| `/expenses` | 3 | 2 | 2 | 2 |
| `/higher_ed` | 27 | 14 | 14 | 14 |
| `/id_cards` | 5 | 3 | 3 | 3 |
| `/industry` | 9 | 5 | 5 | 5 |
| `/inventory` | 8 | 5 | 5 | 5 |
| `/invoicing` | 11 | 7 | 7 | 7 |
| `/journal` | 11 | 6 | 6 | 6 |
| `/letters` | 3 | 2 | 2 | 2 |
| `/library` | 10 | 6 | 6 | 6 |
| `/lppm` | 10 | 6 | 6 | 6 |
| `/payroll` | 12 | 7 | 7 | 7 |
| `/pddikti` | 9 | 5 | 5 | 5 |
| `/portal/academic` | 6 | 0 | 0 | 0 |
| `/portal/appraisals` | 1 | 0 | 0 | 0 |
| `/portal/attendance` | 1 | 0 | 0 | 0 |
| `/portal/boarding` | 5 | 0 | 0 | 0 |
| `/portal/cbt` | 5 | 3 | 3 | 3 |
| `/portal/counseling` | 4 | 1 | 1 | 1 |
| `/portal/courses` | 1 | 0 | 0 | 0 |
| `/portal/elearning` | 1 | 0 | 0 | 0 |
| `/portal/evote` | 2 | 1 | 1 | 1 |
| `/portal/expenses` | 1 | 0 | 0 | 0 |
| `/portal/id_cards` | 1 | 0 | 0 | 0 |
| `/portal/industry` | 1 | 0 | 0 | 0 |
| `/portal/invoicing` | 1 | 0 | 0 | 0 |
| `/portal/letters` | 1 | 0 | 0 | 0 |
| `/portal/library` | 1 | 0 | 0 | 0 |
| `/portal/payroll` | 1 | 0 | 0 | 0 |
| `/portal/student_affairs` | 1 | 0 | 0 | 0 |
| `/portal/time_off` | 1 | 0 | 0 | 0 |
| `/portal/wallet` | 1 | 0 | 0 | 0 |
| `/pos` | 3 | 2 | 2 | 2 |
| `/public` | 4 | 0 | 0 | 0 |
| `/public/repository` | 2 | 0 | 0 | 0 |
| `/public/sign` | 2 | 0 | 0 | 0 |
| `/qa` | 17 | 11 | 11 | 11 |
| `/recruitment` | 4 | 3 | 3 | 3 |
| `/repository` | 7 | 4 | 4 | 4 |
| `/sign` | 4 | 2 | 2 | 2 |
| `/student_affairs` | 8 | 4 | 4 | 4 |
| `/students` | 10 | 6 | 6 | 6 |
| `/teaching_modules` | 5 | 4 | 4 | 4 |
| `/time_off` | 7 | 4 | 4 | 4 |
| `/wallet` | 15 | 12 | 12 | 12 |
| `/website` | 9 | 6 | 6 | 6 |
| `?` | 1 | 0 | 0 | 0 |

## Daftar lengkap

### `/academic`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/academic/curricula` | `list_curricula` | ROLE | ya | - | ya |
| POST | `/academic/curricula` | `create_curriculum` | ROLE | ya | ya | ya |
| GET | `/academic/grade-components` | `list_components` | ROLE | ya | - | ya |
| POST | `/academic/grade-components` | `create_component` | ROLE | ya | ya | ya |
| GET | `/academic/grade-components/{id}/scores` | `list_scores` | ROLE | ya | - | ya |
| POST | `/academic/grade-components/{id}/scores` | `upsert_score` | ROLE | ya | ya | ya |
| GET | `/academic/grade-levels` | `list_grade_levels` | ROLE | ya | - | ya |
| POST | `/academic/grade-levels` | `create_grade_level` | ROLE | ya | ya | ya |
| GET | `/academic/periods` | `list_periods` | ROLE | ya | - | ya |
| POST | `/academic/periods` | `create_period` | ROLE | ya | ya | ya |
| POST | `/academic/periods/{id}/activate` | `activate_period` | ROLE | ya | ya | ya |
| GET | `/academic/report-cards` | `list_report_cards` | ROLE | ya | - | ya |
| POST | `/academic/report-cards` | `create_report_card` | ROLE | ya | ya | ya |
| POST | `/academic/report-cards/{id}/dispensations` | `grant_dispensation` | ROLE | ya | ya | ya |
| GET | `/academic/report-periods` | `list_report_periods` | ROLE | ya | - | ya |
| POST | `/academic/report-periods` | `create_report_period` | ROLE | ya | ya | ya |
| DELETE | `/academic/report-periods/{id}` | `delete_report_period` | ROLE | ya | ya | ya |
| GET | `/academic/report-periods/{id}` | `get_report_period` | ROLE | ya | - | ya |
| PATCH | `/academic/report-periods/{id}` | `update_report_period` | ROLE | ya | ya | ya |
| GET | `/academic/report-periods/{id}/pdf` | `report_period_pdf` | ROLE | ya | - | ya |
| GET | `/academic/report-templates` | `list_report_templates` | ROLE | ya | - | ya |
| POST | `/academic/report-templates` | `create_report_template` | ROLE | ya | ya | ya |
| GET | `/academic/schedules` | `list_schedules` | ROLE | ya | - | ya |
| POST | `/academic/schedules` | `create_schedule` | ROLE | ya | ya | ya |
| POST | `/academic/schedules/{id}/substitutions` | `create_substitution` | ROLE | ya | ya | ya |
| GET | `/academic/scores` | `list_all_scores` | ROLE | ya | - | ya |
| GET | `/academic/specializations` | `list_specializations` | ROLE | ya | - | ya |
| POST | `/academic/specializations` | `create_specialization` | ROLE | ya | ya | ya |
| GET | `/academic/study-groups` | `list_study_groups` | ROLE | ya | - | ya |
| POST | `/academic/study-groups` | `create_study_group` | ROLE | ya | ya | ya |
| GET | `/academic/study-groups/{id}/members` | `list_members` | ROLE | ya | - | ya |
| POST | `/academic/study-groups/{id}/members` | `join_group` | ROLE | ya | ya | ya |
| GET | `/academic/teaching-assignments` | `list_teaching_assignments` | ROLE | ya | - | ya |
| POST | `/academic/teaching-assignments` | `create_teaching_assignment` | ROLE | ya | ya | ya |
| GET | `/academic/teaching-assignments/{id}/members` | `list_teaching_group_members` | ROLE | ya | - | ya |
| PUT | `/academic/teaching-assignments/{id}/members` | `set_teaching_group_members` | ROLE | ya | ya | ya |

### `/accounting`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/accounting/` | `list_accounts` | ROLE | ya | - | ya |
| POST | `/accounting/` | `create_account` | ROLE | ya | ya | ya |
| GET | `/accounting/accounts` | `list_accounts` | ROLE | ya | - | ya |
| POST | `/accounting/accounts` | `create_account` | ROLE | ya | ya | ya |
| GET | `/accounting/budgets` | `list_budgets` | ROLE | ya | - | ya |
| POST | `/accounting/budgets` | `create_budget` | ROLE | ya | ya | ya |
| GET | `/accounting/journals` | `list_journals` | ROLE | ya | - | ya |
| POST | `/accounting/journals` | `create_journal` | ROLE | ya | ya | ya |
| POST | `/accounting/journals/{id}/reverse` | `reverse_journal` | ROLE | ya | ya | ya |
| GET | `/accounting/mappings` | `list_mappings` | ROLE | ya | - | ya |
| POST | `/accounting/mappings` | `upsert_mapping` | ROLE | ya | ya | ya |

### `/appraisals`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/appraisals/` | `list_appraisals` | ROLE | ya | - | ya |
| POST | `/appraisals/` | `create_appraisal` | ROLE | ya | ya | ya |
| GET | `/appraisals/cycles` | `list_cycles` | ROLE | ya | - | ya |
| POST | `/appraisals/cycles` | `create_cycle` | ROLE | ya | ya | ya |
| GET | `/appraisals/records` | `list_appraisals` | ROLE | ya | - | ya |
| POST | `/appraisals/records` | `create_appraisal` | ROLE | ya | ya | ya |

### `/approvals`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/approvals/` | `list` | ROLE | ya | - | ya |
| POST | `/approvals/` | `create` | ROLE | ya | ya | ya |
| GET | `/approvals/categories` | `list_categories` | ROLE | ya | - | ya |
| POST | `/approvals/categories` | `create_category` | ROLE | ya | ya | ya |
| GET | `/approvals/{id}` | `get_one` | ROLE | ya | - | ya |
| POST | `/approvals/{id}/cancel` | `cancel` | ROLE | ya | ya | ya |
| POST | `/approvals/{id}/decide` | `decide` | STEP | ya | ya | ya |
| POST | `/approvals/{id}/resubmit` | `resubmit` | ROLE | ya | ya | ya |

### `/assets`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/assets/` | `list` | ROLE | ya | - | ya |
| POST | `/assets/` | `create_asset` | ROLE | ya | ya | ya |
| POST | `/assets/loans/{id}/return` | `return_loan` | ROLE | ya | ya | ya |
| GET | `/assets/{id}/depreciation` | `depreciation` | ROLE | ya | - | ya |
| POST | `/assets/{id}/loans` | `create_loan` | ROLE | ya | ya | ya |
| POST | `/assets/{id}/tickets` | `create_ticket` | ROLE | ya | ya | ya |

### `/attendance`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/attendance/` | `list` | ROLE | ya | - | ya |
| POST | `/attendance/` | `create` | ROLE | ya | ya | ya |
| POST | `/attendance/fingerprint` | `fingerprint` | ROLE | ya | ya | ya |

### `/blog`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/blog/categories` | `list_categories` | ROLE | ya | - | ya |
| POST | `/blog/categories` | `create_category` | ROLE | ya | ya | ya |
| GET | `/blog/posts` | `list_posts` | ROLE | ya | - | ya |
| POST | `/blog/posts` | `create_post` | ROLE | ya | ya | ya |
| POST | `/blog/posts/{id}/status` | `set_post_status` | ROLE | ya | ya | ya |

### `/boarding`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/boarding/dormitories` | `list_dormitories` | ROLE | ya | - | ya |
| POST | `/boarding/dormitories` | `create_dormitory` | ROLE | ya | ya | ya |
| GET | `/boarding/health-visits` | `list_health` | ROLE | ya | - | ya |
| POST | `/boarding/health-visits` | `create_health` | ROLE | ya | ya | ya |
| GET | `/boarding/leave-permits` | `list_permits` | ROLE | ya | - | ya |
| POST | `/boarding/leave-permits` | `create_permit` | ROLE | ya | ya | ya |
| POST | `/boarding/leave-permits/{id}/status` | `set_permit_status` | ROLE | ya | ya | ya |
| GET | `/boarding/placements` | `list_placements` | ROLE | ya | - | ya |
| POST | `/boarding/placements` | `create_placement` | ROLE | ya | ya | ya |
| POST | `/boarding/placements/{id}/checkout` | `checkout` | ROLE | ya | ya | ya |
| GET | `/boarding/prayer` | `list_prayer` | ROLE | ya | - | ya |
| GET | `/boarding/tahfidz` | `list_tahfidz` | ROLE | ya | - | ya |
| POST | `/boarding/tahfidz` | `create_tahfidz` | ROLE | ya | ya | ya |

### `/cbt`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/cbt/attempts` | `list_all_attempts` | ROLE | ya | - | ya |
| GET | `/cbt/banks` | `list_banks` | ROLE | ya | - | ya |
| POST | `/cbt/banks` | `create_bank` | ROLE | ya | ya | ya |
| GET | `/cbt/banks/{id}/questions` | `list_questions` | ROLE | ya | - | ya |
| POST | `/cbt/banks/{id}/questions` | `create_question` | ROLE | ya | ya | ya |
| GET | `/cbt/exams` | `list_exams` | ROLE | ya | - | ya |
| POST | `/cbt/exams` | `create_exam` | ROLE | ya | ya | ya |
| GET | `/cbt/exams/{id}/sessions` | `list_sessions` | ROLE | ya | - | ya |
| POST | `/cbt/exams/{id}/sessions` | `create_session` | ROLE | ya | ya | ya |
| GET | `/cbt/sessions` | `list_all_sessions` | ROLE | ya | - | ya |
| GET | `/cbt/sessions/{id}/attempts` | `list_attempts` | ROLE | ya | - | ya |
| POST | `/cbt/sessions/{id}/proctor-report` | `proctor_report` | ROLE | ya | ya | ya |
| POST | `/cbt/sessions/{id}/status` | `set_session_status` | ROLE | ya | ya | ya |

### `/counseling`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/counseling/cases` | `list_cases` | ROLE | ya | - | ya |
| POST | `/counseling/cases` | `create_case` | ROLE | ya | ya | ya |
| GET | `/counseling/cases/homeroom` | `homeroom_cases` | ROLE | ya | - | ya |
| GET | `/counseling/cases/stats` | `case_stats` | ROLE | ya | - | ya |
| GET | `/counseling/cases/{id}` | `get_case` | ROLE | ya | - | ya |
| POST | `/counseling/cases/{id}/access` | `grant_case_access` | ROLE | ya | ya | ya |
| GET | `/counseling/home-visits` | `list_home_visits` | ROLE | ya | - | ya |
| POST | `/counseling/home-visits` | `create_home_visit` | ROLE | ya | ya | ya |
| GET | `/counseling/interests` | `list_interests` | ROLE | ya | - | ya |
| POST | `/counseling/interests` | `create_interest` | ROLE | ya | ya | ya |
| GET | `/counseling/sessions` | `list_sessions` | ROLE | ya | - | ya |
| POST | `/counseling/sessions` | `create_session` | ROLE | ya | ya | ya |
| POST | `/counseling/sessions/{id}/status` | `set_session_status` | ROLE | ya | ya | ya |
| GET | `/counseling/summons` | `list_summons` | ROLE | ya | - | ya |
| POST | `/counseling/summons` | `create_summons` | ROLE | ya | ya | ya |

### `/courses`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/courses/assessments` | `list_assessments` | ROLE | ya | - | ya |
| POST | `/courses/assessments` | `record_assessment` | ROLE | ya | ya | ya |
| GET | `/courses/batches` | `list_batches` | ROLE | ya | - | ya |
| POST | `/courses/batches` | `create_batch` | ROLE | ya | ya | ya |
| GET | `/courses/certificates` | `list_certificates` | ROLE | ya | - | ya |
| POST | `/courses/certificates` | `issue_certificate` | ROLE | ya | ya | ya |
| GET | `/courses/enrollments` | `list_enrollments` | ROLE | ya | - | ya |
| POST | `/courses/enrollments` | `create_enrollment` | ROLE | ya | ya | ya |
| GET | `/courses/programs` | `list_programs` | ROLE | ya | - | ya |
| POST | `/courses/programs` | `create_program` | ROLE | ya | ya | ya |

### `/elearning`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/elearning/courses` | `list_courses` | ROLE | ya | - | ya |
| POST | `/elearning/courses` | `create_course` | ROLE | ya | ya | ya |
| GET | `/elearning/courses/{id}/announcements` | `list_announcements` | ROLE | ya | - | ya |
| POST | `/elearning/courses/{id}/announcements` | `create_announcement` | ROLE | ya | ya | ya |
| GET | `/elearning/courses/{id}/assignments` | `list_assignments` | ROLE | ya | - | ya |
| POST | `/elearning/courses/{id}/assignments` | `create_assignment` | ROLE | ya | ya | ya |
| POST | `/elearning/courses/{id}/enroll` | `enroll` | ROLE | ya | ya | ya |
| GET | `/elearning/courses/{id}/lessons` | `list_lessons` | ROLE | ya | - | ya |
| POST | `/elearning/courses/{id}/lessons` | `create_lesson` | ROLE | ya | ya | ya |
| GET | `/elearning/courses/{id}/quizzes` | `list_quizzes` | ROLE | ya | - | ya |
| POST | `/elearning/courses/{id}/quizzes` | `create_quiz` | ROLE | ya | ya | ya |

### `/employees`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/employees/` | `list` | ROLE | ya | - | ya |
| POST | `/employees/` | `create` | ROLE | ya | ya | ya |
| GET | `/employees/export` | `export_employees` | ROLE | ya | - | ya |
| POST | `/employees/import` | `import` | ROLE | ya | ya | ya |
| GET | `/employees/reports/expiring-sk` | `expiring_sk` | ROLE | ya | - | ya |
| GET | `/employees/reports/unverified` | `unverified` | ROLE | ya | - | ya |
| GET | `/employees/summary` | `summary` | ROLE | ya | - | ya |
| GET | `/employees/{id}` | `get_one` | ROLE | ya | - | ya |
| PATCH | `/employees/{id}` | `update` | ROLE | ya | ya | ya |
| GET | `/employees/{id}/assignments` | `list_assignments` | ROLE | ya | - | ya |
| POST | `/employees/{id}/assignments` | `create_assignment` | ROLE | ya | ya | ya |
| PATCH | `/employees/{id}/assignments/{assignment_id}` | `update_assignment` | ROLE | ya | ya | ya |
| GET | `/employees/{id}/educations` | `list_educations` | ROLE | ya | - | ya |
| GET | `/employees/{id}/history` | `history` | ROLE | ya | - | ya |
| GET | `/employees/{id}/sk` | `list_sk` | ROLE | ya | - | ya |
| POST | `/employees/{id}/sk` | `create_sk_document` | ROLE | ya | ya | ya |
| PATCH | `/employees/{id}/sk/{sk_id}` | `update_sk_document` | ROLE | ya | ya | ya |
| GET | `/employees/{id}/sk/{sk_id}/file` | `get_sk_file` | ROLE | ya | - | ya |
| POST | `/employees/{id}/sk/{sk_id}/issue` | `issue_sk_document` | ROLE | ya | ya | ya |
| POST | `/employees/{id}/sk/{sk_id}/revoke` | `revoke_sk_document` | ROLE | ya | ya | ya |
| POST | `/employees/{id}/sk/{sk_id}/supersede` | `supersede_sk_document` | ROLE | ya | ya | ya |
| POST | `/employees/{id}/status` | `change_status` | ROLE | ya | ya | ya |

### `/evote`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/evote/elections` | `list_elections` | ROLE | ya | - | ya |
| POST | `/evote/elections` | `create_election` | ROLE | ya | ya | ya |
| GET | `/evote/elections/{id}/results` | `results` | ROLE | ya | - | ya |
| POST | `/evote/elections/{id}/status` | `set_election_status` | ROLE | ya | ya | ya |
| POST | `/evote/elections/{id}/voters` | `add_voter` | ROLE | ya | ya | ya |

### `/expenses`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/expenses/` | `list` | ROLE | ya | - | ya |
| POST | `/expenses/` | `create_claim` | ROLE | ya | ya | ya |
| POST | `/expenses/{id}/pay` | `pay` | ROLE | ya | ya | ya |

### `/higher_ed`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/higher_ed/bap` | `list_bap` | ROLE | ya | - | ya |
| POST | `/higher_ed/bap` | `create_bap` | ROLE | ya | ya | ya |
| GET | `/higher_ed/concentrations` | `list_concentrations` | ROLE | ya | - | ya |
| POST | `/higher_ed/concentrations` | `create_concentration` | ROLE | ya | ya | ya |
| GET | `/higher_ed/faculties` | `list_faculties` | ROLE | ya | - | ya |
| POST | `/higher_ed/faculties` | `create_faculty` | ROLE | ya | ya | ya |
| GET | `/higher_ed/grades` | `list_grades` | ROLE | ya | - | ya |
| GET | `/higher_ed/kkn/batches` | `list_batches` | ROLE | ya | - | ya |
| POST | `/higher_ed/kkn/batches` | `create_batch` | ROLE | ya | ya | ya |
| GET | `/higher_ed/kkn/groups` | `list_groups` | ROLE | ya | - | ya |
| POST | `/higher_ed/kkn/groups` | `create_group` | ROLE | ya | ya | ya |
| GET | `/higher_ed/kkn/logs` | `list_kkn_logs` | ROLE | ya | - | ya |
| POST | `/higher_ed/kkn/logs` | `create_kkn_log` | ROLE | ya | ya | ya |
| GET | `/higher_ed/krs` | `list_krs` | ROLE | ya | - | ya |
| POST | `/higher_ed/krs` | `create_krs` | ROLE | ya | ya | ya |
| POST | `/higher_ed/krs/{id}/status` | `set_krs_status` | ROLE | ya | ya | ya |
| GET | `/higher_ed/mbkm` | `list_mbkm` | ROLE | ya | - | ya |
| POST | `/higher_ed/mbkm` | `create_mbkm` | ROLE | ya | ya | ya |
| POST | `/higher_ed/mbkm/{id}/status` | `set_mbkm_status` | ROLE | ya | ya | ya |
| GET | `/higher_ed/student-semesters` | `list_student_semesters` | ROLE | ya | - | ya |
| GET | `/higher_ed/study-programs` | `list_programs` | ROLE | ya | - | ya |
| POST | `/higher_ed/study-programs` | `create_program` | ROLE | ya | ya | ya |
| GET | `/higher_ed/theses` | `list_theses` | ROLE | ya | - | ya |
| POST | `/higher_ed/theses` | `create_thesis` | ROLE | ya | ya | ya |
| POST | `/higher_ed/theses/{id}/stage` | `set_thesis_stage` | ROLE | ya | ya | ya |
| GET | `/higher_ed/yudisium` | `list_yudisium` | ROLE | ya | - | ya |
| POST | `/higher_ed/yudisium` | `create_yudisium` | ROLE | ya | ya | ya |

### `/id_cards`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/id_cards/` | `list` | ROLE | ya | - | ya |
| POST | `/id_cards/` | `issue` | ROLE | ya | ya | ya |
| GET | `/id_cards/templates` | `list_templates` | ROLE | ya | - | ya |
| POST | `/id_cards/templates` | `create_template` | ROLE | ya | ya | ya |
| POST | `/id_cards/{id}/revoke` | `revoke` | ROLE | ya | ya | ya |

### `/industry`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/industry/bkk-jobs` | `list_jobs` | ROLE | ya | - | ya |
| POST | `/industry/bkk-jobs` | `create_job` | ROLE | ya | ya | ya |
| POST | `/industry/journals/{id}/validate` | `validate_journal` | ROLE | ya | ya | ya |
| GET | `/industry/partners` | `list_partners` | ROLE | ya | - | ya |
| POST | `/industry/partners` | `create_partner` | ROLE | ya | ya | ya |
| GET | `/industry/placements` | `list_placements` | ROLE | ya | - | ya |
| POST | `/industry/placements` | `create_placement` | ROLE | ya | ya | ya |
| GET | `/industry/placements/{id}/journals` | `list_journals` | ROLE | ya | - | ya |
| POST | `/industry/placements/{id}/journals` | `create_journal` | ROLE | ya | ya | ya |

### `/inventory`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/inventory/` | `list_items` | ROLE | ya | - | ya |
| POST | `/inventory/` | `create_item` | ROLE | ya | ya | ya |
| GET | `/inventory/items` | `list_items` | ROLE | ya | - | ya |
| POST | `/inventory/items` | `create_item` | ROLE | ya | ya | ya |
| POST | `/inventory/items/{id}/adjust` | `adjust` | ROLE | ya | ya | ya |
| PATCH | `/inventory/items/{id}/price` | `set_price` | ROLE | ya | ya | ya |
| GET | `/inventory/warehouses` | `list_warehouses` | ROLE | ya | - | ya |
| POST | `/inventory/warehouses` | `create_warehouse` | ROLE | ya | ya | ya |

### `/invoicing`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/invoicing/` | `list` | ROLE | ya | - | ya |
| POST | `/invoicing/` | `create` | ROLE | ya | ya | ya |
| GET | `/invoicing/export` | `export_invoices` | ROLE | ya | - | ya |
| POST | `/invoicing/parent-invoices` | `create_parent_invoice` | ROLE | **tidak** | ya | ya |
| POST | `/invoicing/parent-invoices/{id}/pay` | `pay_parent_invoice` | ROLE | **tidak** | ya | ya |
| GET | `/invoicing/payment-channels` | `payment_channels_handler` | ROLE | ya | - | ya |
| POST | `/invoicing/{id}/credit-notes` | `credit_note` | ROLE | ya | ya | ya |
| POST | `/invoicing/{id}/gateway-charge` | `create_gateway_charge` | ROLE | **tidak** | ya | ya |
| GET | `/invoicing/{id}/ledger` | `ledger` | ROLE | ya | - | ya |
| POST | `/invoicing/{id}/pay` | `pay` | ROLE | ya | ya | ya |
| POST | `/invoicing/{id}/void` | `void_invoice` | ROLE | ya | ya | ya |

### `/journal`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/journal/journals` | `list_journals` | ROLE | ya | - | ya |
| POST | `/journal/journals` | `create_journal` | ROLE | ya | ya | ya |
| GET | `/journal/journals/{id}/issues` | `list_issues` | ROLE | ya | - | ya |
| POST | `/journal/journals/{id}/issues` | `create_issue` | ROLE | ya | ya | ya |
| GET | `/journal/submissions` | `list_submissions` | ROLE | ya | - | ya |
| POST | `/journal/submissions` | `create_submission` | ROLE | ya | ya | ya |
| GET | `/journal/submissions/{id}/review-package` | `review_package` | ROLE | ya | - | ya |
| GET | `/journal/submissions/{id}/reviews` | `list_reviews` | ROLE | ya | - | ya |
| POST | `/journal/submissions/{id}/reviews` | `create_review` | ROLE | ya | ya | ya |
| POST | `/journal/submissions/{id}/reviews/{review_id}/complete` | `complete_review` | ROLE | ya | ya | ya |
| POST | `/journal/submissions/{id}/status` | `set_submission_status` | ROLE | ya | ya | ya |

### `/letters`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/letters/` | `list` | ROLE | ya | - | ya |
| POST | `/letters/` | `create` | ROLE | **tidak** | ya | ya |
| POST | `/letters/{id}/sign` | `sign_letter` | ROLE | ya | ya | ya |

### `/library`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/library/books` | `list_books` | ROLE | ya | - | ya |
| POST | `/library/books` | `create_book` | ROLE | ya | ya | ya |
| GET | `/library/books/{id}/copies` | `list_copies` | ROLE | ya | - | ya |
| POST | `/library/books/{id}/copies` | `create_copy` | ROLE | ya | ya | ya |
| GET | `/library/circulations` | `list_circulations` | ROLE | ya | - | ya |
| POST | `/library/circulations` | `borrow` | ROLE | ya | ya | ya |
| POST | `/library/circulations/{id}/return` | `return_copy` | ROLE | ya | ya | ya |
| GET | `/library/ebooks` | `list_ebooks` | ROLE | ya | - | ya |
| POST | `/library/ebooks` | `create_ebook` | ROLE | ya | ya | ya |
| POST | `/library/ebooks/{id}/read` | `log_read` | ROLE | ya | ya | ya |

### `/lppm`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/lppm/activities` | `list_activities` | ROLE | ya | - | ya |
| POST | `/lppm/activities` | `create_activity` | ROLE | ya | ya | ya |
| POST | `/lppm/activities/{id}/status` | `set_activity_status` | ROLE | ya | ya | ya |
| GET | `/lppm/bkd` | `list_bkd` | ROLE | ya | - | ya |
| POST | `/lppm/bkd` | `upsert_bkd` | ROLE | ya | ya | ya |
| GET | `/lppm/grants` | `list_grants` | ROLE | ya | - | ya |
| POST | `/lppm/grants` | `create_grant` | ROLE | ya | ya | ya |
| POST | `/lppm/grants/{id}/status` | `set_grant_status` | ROLE | ya | ya | ya |
| GET | `/lppm/outputs` | `list_outputs` | ROLE | ya | - | ya |
| POST | `/lppm/outputs` | `create_output` | ROLE | ya | ya | ya |

### `/payroll`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/payroll/` | `list_runs` | ROLE | ya | - | ya |
| POST | `/payroll/` | `create_run` | ROLE | ya | ya | ya |
| GET | `/payroll/payslips` | `list_all_payslips` | ROLE | ya | - | ya |
| PATCH | `/payroll/payslips/{id}` | `update_payslip` | ROLE | ya | ya | ya |
| GET | `/payroll/rates` | `list_rates` | ROLE | ya | - | ya |
| POST | `/payroll/rates` | `create_rate` | ROLE | ya | ya | ya |
| GET | `/payroll/runs` | `list_runs` | ROLE | ya | - | ya |
| POST | `/payroll/runs` | `create_run` | ROLE | ya | ya | ya |
| POST | `/payroll/runs/{id}/calculate` | `calculate_run` | ROLE | ya | ya | ya |
| GET | `/payroll/runs/{id}/payslips` | `list_payslips` | ROLE | ya | - | ya |
| POST | `/payroll/runs/{id}/payslips` | `create_payslip` | ROLE | ya | ya | ya |
| POST | `/payroll/runs/{id}/post` | `post_run` | ROLE | ya | ya | ya |

### `/pddikti`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/pddikti/configs` | `list_configs` | ROLE | ya | - | ya |
| POST | `/pddikti/configs` | `create_config` | ROLE | ya | ya | ya |
| GET | `/pddikti/jobs` | `list_jobs` | ROLE | ya | - | ya |
| POST | `/pddikti/jobs` | `create_job` | ROLE | ya | ya | ya |
| POST | `/pddikti/jobs/csv` | `create_job_csv` | ROLE | ya | ya | ya |
| GET | `/pddikti/jobs/{id}` | `get_job` | ROLE | ya | - | ya |
| POST | `/pddikti/jobs/{id}/dispatch` | `dispatch_job` | ROLE | ya | ya | ya |
| GET | `/pddikti/mappings` | `list_mappings` | ROLE | ya | - | ya |
| POST | `/pddikti/mappings` | `create_mapping` | ROLE | ya | ya | ya |

### `/portal/academic`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/academic/classes` | `portal_classes` | PORTAL | ya | - | ya |
| GET | `/portal/academic/grades` | `portal_grades` | ROLE | ya | - | ya |
| GET | `/portal/academic/krs` | `portal_krs` | PORTAL | ya | - | ya |
| GET | `/portal/academic/report-cards` | `portal_report_cards` | PORTAL | ya | - | ya |
| GET | `/portal/academic/schedules` | `portal_schedules` | PORTAL | ya | - | ya |
| GET | `/portal/academic/semesters` | `portal_semesters` | ROLE | ya | - | ya |

### `/portal/appraisals`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/appraisals/records` | `portal_records` | PORTAL | ya | - | ya |

### `/portal/attendance`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/attendance/` | `portal_attendance` | PORTAL | ya | - | ya |

### `/portal/boarding`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/boarding/leave-permits` | `portal_permits` | PORTAL | ya | - | ya |
| GET | `/portal/boarding/placements` | `portal_placements` | PORTAL | ya | - | ya |
| GET | `/portal/boarding/prayer` | `portal_prayer` | ROLE | ya | - | ya |
| GET | `/portal/boarding/tahfidz` | `portal_tahfidz` | PORTAL | ya | - | ya |
| GET | `/portal/boarding/visits` | `portal_visits` | PORTAL | ya | - | ya |

### `/portal/cbt`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/cbt/attempts` | `portal_attempts` | ROLE | ya | - | ya |
| POST | `/portal/cbt/attempts/{id}/anti-cheat` | `log_anti_cheat` | ROLE | ya | ya | ya |
| POST | `/portal/cbt/attempts/{id}/submit` | `submit_attempt` | ROLE | ya | ya | ya |
| POST | `/portal/cbt/sessions/{id}/attempts` | `start_attempt` | ROLE | ya | ya | ya |
| GET | `/portal/cbt/sessions/{id}/questions` | `participant_questions` | ROLE | ya | - | ya |

### `/portal/counseling`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/counseling/cases` | `portal_cases` | ROLE | ya | - | ya |
| GET | `/portal/counseling/requests` | `portal_requests` | PORTAL | ya | - | ya |
| POST | `/portal/counseling/requests` | `create_my_request` | ROLE | ya | ya | ya |
| GET | `/portal/counseling/sessions` | `portal_sessions` | ROLE | ya | - | ya |

### `/portal/courses`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/courses/assessments` | `portal_assessments` | ROLE | ya | - | ya |

### `/portal/elearning`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/elearning/courses` | `portal_courses` | PORTAL | ya | - | ya |

### `/portal/evote`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/evote/elections` | `portal_elections` | ROLE | ya | - | ya |
| POST | `/portal/evote/elections/{id}/ballots` | `cast_ballot` | ROLE | ya | ya | ya |

### `/portal/expenses`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/expenses/` | `portal_claims` | PORTAL | ya | - | ya |

### `/portal/id_cards`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/id_cards/` | `portal_cards` | PORTAL | ya | - | ya |

### `/portal/industry`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/industry/placements` | `portal_placements` | PORTAL | ya | - | ya |

### `/portal/invoicing`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/invoicing/` | `portal_list` | ROLE | ya | - | ya |

### `/portal/letters`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/letters/requests` | `portal_requests` | PORTAL | ya | - | ya |

### `/portal/library`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/library/catalog` | `portal_catalog` | PORTAL | ya | - | ya |

### `/portal/payroll`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/payroll/payslips` | `portal_payslips` | ROLE | ya | - | ya |

### `/portal/student_affairs`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/student_affairs/discipline-points` | `portal_points` | PORTAL | ya | - | ya |

### `/portal/time_off`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/time_off/requests` | `portal_requests` | PORTAL | ya | - | ya |

### `/portal/wallet`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/portal/wallet/` | `portal_wallets` | PORTAL | ya | - | ya |

### `/pos`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/pos/` | `list` | ROLE | ya | - | ya |
| POST | `/pos/` | `create_sale` | ROLE | ya | ya | ya |
| POST | `/pos/{id}/void` | `request_void` | ROLE | ya | ya | ya |

### `/public`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/public/websites` | `public_website_for_host` | - | ya | - | ya |
| GET | `/public/websites/{slug}` | `public_website` | - | publik | - | ya |
| GET | `/public/websites/{slug}/posts` | `public_posts` | - | publik | - | ya |
| GET | `/public/websites/{slug}/posts/{post_slug}` | `public_post` | - | publik | - | ya |

### `/public/repository`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/public/repository/repository/items` | `public_items` | - | ya | - | ya |
| GET | `/public/repository/repository/oai` | `oai` | - | publik | - | ya |

### `/public/sign`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/public/sign/verify/{id}` | `public_verify` | - | publik | - | ya |
| POST | `/public/sign/verify/{id}/check-file` | `public_check_file` | - | publik | - | ya |

### `/qa`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/qa/accreditations` | `list_accreditations` | ROLE | ya | - | ya |
| POST | `/qa/accreditations` | `create_accreditation` | ROLE | ya | ya | ya |
| POST | `/qa/accreditations/{id}/lkps/{table_code}/generate` | `generate_lkps` | ROLE | ya | ya | ya |
| POST | `/qa/accreditations/{id}/status` | `set_accreditation_status` | ROLE | ya | ya | ya |
| GET | `/qa/cycles` | `list_cycles` | ROLE | ya | - | ya |
| POST | `/qa/cycles` | `create_cycle` | ROLE | ya | ya | ya |
| POST | `/qa/cycles/{id}/status` | `set_cycle_status` | ROLE | ya | ya | ya |
| GET | `/qa/findings` | `list_findings` | ROLE | ya | - | ya |
| POST | `/qa/findings` | `create_finding` | ROLE | ya | ya | ya |
| GET | `/qa/findings/{id}/ptk` | `list_ptk` | ROLE | ya | - | ya |
| POST | `/qa/findings/{id}/ptk` | `create_ptk` | ROLE | ya | ya | ya |
| POST | `/qa/findings/{id}/status` | `set_finding_status` | ROLE | ya | ya | ya |
| POST | `/qa/ptk/{id}/verify` | `verify_ptk` | ROLE | ya | ya | ya |
| GET | `/qa/rtm` | `list_rtm` | ROLE | ya | - | ya |
| POST | `/qa/rtm` | `create_rtm` | ROLE | ya | ya | ya |
| GET | `/qa/standards` | `list_standards` | ROLE | ya | - | ya |
| POST | `/qa/standards` | `create_standard` | ROLE | ya | ya | ya |

### `/recruitment`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/recruitment/` | `list` | ROLE | ya | - | ya |
| POST | `/recruitment/` | `create` | ROLE | ya | ya | ya |
| POST | `/recruitment/{id}/convert` | `convert` | ROLE | ya | ya | ya |
| POST | `/recruitment/{id}/stage` | `move_stage` | ROLE | ya | ya | ya |

### `/repository`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/repository/items` | `list_items` | ROLE | ya | - | ya |
| POST | `/repository/items` | `create_item` | ROLE | ya | ya | ya |
| POST | `/repository/items/from-thesis/{thesis_id}` | `ingest_thesis` | ROLE | ya | ya | ya |
| GET | `/repository/items/{id}` | `get_item` | ROLE | ya | - | ya |
| GET | `/repository/items/{id}/files` | `list_files` | ROLE | ya | - | ya |
| POST | `/repository/items/{id}/files` | `create_file` | ROLE | ya | ya | ya |
| POST | `/repository/items/{id}/status` | `set_item_status` | ROLE | ya | ya | ya |

### `/sign`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/sign/` | `list` | ROLE | ya | - | ya |
| POST | `/sign/` | `create` | ROLE | ya | ya | ya |
| GET | `/sign/{id}/pdf` | `pdf` | ROLE | ya | - | ya |
| POST | `/sign/{id}/revoke` | `revoke` | ROLE | ya | ya | ya |

### `/student_affairs`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/student_affairs/discipline-points` | `list_points` | ROLE | ya | - | ya |
| POST | `/student_affairs/discipline-points` | `create_points` | ROLE | ya | ya | ya |
| GET | `/student_affairs/extracurriculars` | `list_extracurriculars` | ROLE | ya | - | ya |
| POST | `/student_affairs/extracurriculars` | `create_extracurricular` | ROLE | ya | ya | ya |
| GET | `/student_affairs/orgs` | `list_orgs` | ROLE | ya | - | ya |
| POST | `/student_affairs/orgs` | `create_org` | ROLE | ya | ya | ya |
| GET | `/student_affairs/warning-letters` | `list_letters` | ROLE | ya | - | ya |
| POST | `/student_affairs/warning-letters` | `create_letter` | ROLE | ya | ya | ya |

### `/students`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/students/` | `list` | ROLE | ya | - | ya |
| POST | `/students/` | `create` | ROLE | ya | ya | ya |
| GET | `/students/export` | `export_students` | ROLE | ya | - | ya |
| POST | `/students/import` | `import_students` | ROLE | ya | ya | ya |
| GET | `/students/{id}` | `get_one` | ROLE | ya | - | ya |
| PATCH | `/students/{id}` | `update` | ROLE | ya | ya | ya |
| DELETE | `/students/{id}/guardians` | `unlink_guardian` | ROLE | ya | ya | ya |
| GET | `/students/{id}/guardians` | `list_guardians` | ROLE | ya | - | ya |
| POST | `/students/{id}/guardians` | `link_guardian` | ROLE | ya | ya | ya |
| POST | `/students/{id}/status` | `change_status` | ROLE | ya | ya | ya |

### `/teaching_modules`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/teaching_modules/` | `list` | ROLE | ya | - | ya |
| POST | `/teaching_modules/` | `create` | ROLE | ya | ya | ya |
| POST | `/teaching_modules/{id}/approve` | `approve` | ROLE | ya | ya | ya |
| POST | `/teaching_modules/{id}/publish` | `publish` | ROLE | ya | ya | ya |
| POST | `/teaching_modules/{id}/submit` | `submit` | ROLE | ya | ya | ya |

### `/time_off`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/time_off/` | `list_requests` | ROLE | ya | - | ya |
| POST | `/time_off/` | `create_request` | ROLE | ya | ya | ya |
| GET | `/time_off/balances` | `list_balances` | ROLE | ya | - | ya |
| POST | `/time_off/balances` | `create_balance` | ROLE | ya | ya | ya |
| GET | `/time_off/requests` | `list_requests` | ROLE | ya | - | ya |
| POST | `/time_off/requests` | `create_request` | ROLE | ya | ya | ya |
| POST | `/time_off/requests/{id}/decide` | `decide` | ROLE | ya | ya | ya |

### `/wallet`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/wallet/` | `list` | ROLE | ya | - | ya |
| POST | `/wallet/` | `create` | ROLE | ya | ya | ya |
| GET | `/wallet/export` | `export_wallets` | ROLE | ya | - | ya |
| POST | `/wallet/{id}/auto-debit` | `auto_debit` | ROLE | ya | ya | ya |
| POST | `/wallet/{id}/debit` | `debit` | ROLE | ya | ya | ya |
| POST | `/wallet/{id}/internal-transfer` | `internal_transfer` | ROLE | ya | ya | ya |
| PATCH | `/wallet/{id}/limit` | `set_limit` | ROLE | ya | ya | ya |
| POST | `/wallet/{id}/mandates` | `create_mandate` | ROLE | ya | ya | ya |
| POST | `/wallet/{id}/mandates/{mandate_id}/revoke` | `revoke_mandate` | ROLE | ya | ya | ya |
| POST | `/wallet/{id}/pin` | `enroll_pin` | ROLE | ya | ya | ya |
| POST | `/wallet/{id}/savings` | `create_savings` | ROLE | ya | ya | ya |
| GET | `/wallet/{id}/savings/withdrawals` | `list_withdrawals` | ROLE | ya | - | ya |
| POST | `/wallet/{id}/savings/{savings_id}/save` | `save` | ROLE | ya | ya | ya |
| POST | `/wallet/{id}/savings/{savings_id}/withdraw` | `withdraw_savings` | ROLE | ya | ya | ya |
| POST | `/wallet/{id}/topup` | `topup` | ROLE | ya | ya | ya |

### `/website`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `/website/pages/{id}/blocks` | `list_blocks` | ROLE | ya | - | ya |
| POST | `/website/pages/{id}/blocks` | `create_block` | ROLE | ya | ya | ya |
| POST | `/website/pages/{id}/status` | `set_page_status` | ROLE | ya | ya | ya |
| GET | `/website/websites` | `list_websites` | ROLE | ya | - | ya |
| POST | `/website/websites` | `create_website` | ROLE | ya | ya | ya |
| POST | `/website/websites/{id}/domain` | `set_domain` | ROLE | ya | ya | ya |
| GET | `/website/websites/{id}/pages` | `list_pages` | ROLE | ya | - | ya |
| POST | `/website/websites/{id}/pages` | `create_page` | ROLE | ya | ya | ya |
| POST | `/website/websites/{id}/status` | `set_website_status` | ROLE | ya | ya | ya |

### `?`

| Method | Path | Handler | Guard | Scope | Tulis | Audit |
|---|---|---|---|---|---|---|
| GET | `?/journals` | `public_journals` | - | ya | - | - |

