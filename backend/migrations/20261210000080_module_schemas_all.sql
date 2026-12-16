-- T-222(d) inkremen kedua: seluruh tabel modul pindah ke skema m_<modul>.
--
-- Kueri aplikasi tetap ditulis tanpa kualifikasi; setiap koneksi pool
-- menyertakan skema-skema ini di `search_path` (postren-core/src/db.rs,
-- `MODULE_SCHEMAS`). `public` hanya menyimpan tabel inti (`core_*`) dan
-- `_sqlx_migrations`. Tabel yang sudah pindah sebelumnya (mod_attendance)
-- tidak disentuh lagi.

CREATE SCHEMA IF NOT EXISTS m_academic;
CREATE SCHEMA IF NOT EXISTS m_accounting;
CREATE SCHEMA IF NOT EXISTS m_appraisals;
CREATE SCHEMA IF NOT EXISTS m_approvals;
CREATE SCHEMA IF NOT EXISTS m_assets;
CREATE SCHEMA IF NOT EXISTS m_attendance;
CREATE SCHEMA IF NOT EXISTS m_blog;
CREATE SCHEMA IF NOT EXISTS m_boarding;
CREATE SCHEMA IF NOT EXISTS m_cbt;
CREATE SCHEMA IF NOT EXISTS m_counseling;
CREATE SCHEMA IF NOT EXISTS m_courses;
CREATE SCHEMA IF NOT EXISTS m_elearning;
CREATE SCHEMA IF NOT EXISTS m_employees;
CREATE SCHEMA IF NOT EXISTS m_expenses;
CREATE SCHEMA IF NOT EXISTS m_federation;
CREATE SCHEMA IF NOT EXISTS m_id_cards;
CREATE SCHEMA IF NOT EXISTS m_industry;
CREATE SCHEMA IF NOT EXISTS m_inventory;
CREATE SCHEMA IF NOT EXISTS m_invoicing;
CREATE SCHEMA IF NOT EXISTS m_journal;
CREATE SCHEMA IF NOT EXISTS m_letters;
CREATE SCHEMA IF NOT EXISTS m_library;
CREATE SCHEMA IF NOT EXISTS m_lppm_activities;
CREATE SCHEMA IF NOT EXISTS m_payroll;
CREATE SCHEMA IF NOT EXISTS m_pddikti_connector;
CREATE SCHEMA IF NOT EXISTS m_pos;
CREATE SCHEMA IF NOT EXISTS m_quality_assurance;
CREATE SCHEMA IF NOT EXISTS m_recruitment;
CREATE SCHEMA IF NOT EXISTS m_repository;
CREATE SCHEMA IF NOT EXISTS m_sign;
CREATE SCHEMA IF NOT EXISTS m_student_affairs;
CREATE SCHEMA IF NOT EXISTS m_students;
CREATE SCHEMA IF NOT EXISTS m_teaching_modules;
CREATE SCHEMA IF NOT EXISTS m_time_off;
CREATE SCHEMA IF NOT EXISTS m_wallet;
CREATE SCHEMA IF NOT EXISTS m_website;

ALTER TABLE public.cur_curricula SET SCHEMA m_academic;
ALTER TABLE public.edu_academic_periods SET SCHEMA m_academic;
ALTER TABLE public.edu_academic_years SET SCHEMA m_academic;
ALTER TABLE public.edu_calendar_events SET SCHEMA m_academic;
ALTER TABLE public.edu_grade_levels SET SCHEMA m_academic;
ALTER TABLE public.edu_promotion_batches SET SCHEMA m_academic;
ALTER TABLE public.edu_promotion_items SET SCHEMA m_academic;
ALTER TABLE public.edu_rooms SET SCHEMA m_academic;
ALTER TABLE public.edu_schedule_substitutions SET SCHEMA m_academic;
ALTER TABLE public.edu_schedules SET SCHEMA m_academic;
ALTER TABLE public.edu_specializations SET SCHEMA m_academic;
ALTER TABLE public.edu_study_group_memberships SET SCHEMA m_academic;
ALTER TABLE public.edu_study_groups SET SCHEMA m_academic;
ALTER TABLE public.edu_subjects SET SCHEMA m_academic;
ALTER TABLE public.edu_teaching_assignments SET SCHEMA m_academic;
ALTER TABLE public.edu_teaching_group_members SET SCHEMA m_academic;
ALTER TABLE public.edu_time_slots SET SCHEMA m_academic;
ALTER TABLE public.grd_components SET SCHEMA m_academic;
ALTER TABLE public.grd_learning_objectives SET SCHEMA m_academic;
ALTER TABLE public.grd_remedial_logs SET SCHEMA m_academic;
ALTER TABLE public.grd_scores SET SCHEMA m_academic;
ALTER TABLE public.pt_academic_leaves SET SCHEMA m_academic;
ALTER TABLE public.pt_bap_logs SET SCHEMA m_academic;
ALTER TABLE public.pt_ceremonies SET SCHEMA m_academic;
ALTER TABLE public.pt_class_offerings SET SCHEMA m_academic;
ALTER TABLE public.pt_concentrations SET SCHEMA m_academic;
ALTER TABLE public.pt_courses SET SCHEMA m_academic;
ALTER TABLE public.pt_faculties SET SCHEMA m_academic;
ALTER TABLE public.pt_grades SET SCHEMA m_academic;
ALTER TABLE public.pt_kkn_batches SET SCHEMA m_academic;
ALTER TABLE public.pt_kkn_daily_logs SET SCHEMA m_academic;
ALTER TABLE public.pt_kkn_groups SET SCHEMA m_academic;
ALTER TABLE public.pt_krs_entries SET SCHEMA m_academic;
ALTER TABLE public.pt_krs_items SET SCHEMA m_academic;
ALTER TABLE public.pt_mbkm_rpl_conversions SET SCHEMA m_academic;
ALTER TABLE public.pt_student_semesters SET SCHEMA m_academic;
ALTER TABLE public.pt_study_programs SET SCHEMA m_academic;
ALTER TABLE public.pt_theses SET SCHEMA m_academic;
ALTER TABLE public.pt_tracer_studies SET SCHEMA m_academic;
ALTER TABLE public.pt_yudisium_graduations SET SCHEMA m_academic;
ALTER TABLE public.rpt_cards SET SCHEMA m_academic;
ALTER TABLE public.rpt_cocurricular SET SCHEMA m_academic;
ALTER TABLE public.rpt_dispensations SET SCHEMA m_academic;
ALTER TABLE public.rpt_extracurricular_grades SET SCHEMA m_academic;
ALTER TABLE public.rpt_report_periods SET SCHEMA m_academic;
ALTER TABLE public.rpt_templates SET SCHEMA m_academic;

ALTER TABLE public.mod_accounts SET SCHEMA m_accounting;
ALTER TABLE public.mod_budgets SET SCHEMA m_accounting;
ALTER TABLE public.mod_journal_account_mappings SET SCHEMA m_accounting;
ALTER TABLE public.mod_journal_lines SET SCHEMA m_accounting;
ALTER TABLE public.mod_journal_sources SET SCHEMA m_accounting;
ALTER TABLE public.mod_journals SET SCHEMA m_accounting;

ALTER TABLE public.mod_appraisal_cycles SET SCHEMA m_appraisals;
ALTER TABLE public.mod_appraisals SET SCHEMA m_appraisals;

ALTER TABLE public.mod_approval_categories SET SCHEMA m_approvals;
ALTER TABLE public.mod_approval_policies SET SCHEMA m_approvals;
ALTER TABLE public.mod_approval_requests SET SCHEMA m_approvals;
ALTER TABLE public.mod_approval_steps SET SCHEMA m_approvals;

ALTER TABLE public.mod_asset_depreciations SET SCHEMA m_assets;
ALTER TABLE public.mod_asset_loans SET SCHEMA m_assets;
ALTER TABLE public.mod_asset_tickets SET SCHEMA m_assets;
ALTER TABLE public.mod_assets SET SCHEMA m_assets;

ALTER TABLE public.cms_blog_categories SET SCHEMA m_blog;
ALTER TABLE public.cms_blog_posts SET SCHEMA m_blog;

ALTER TABLE public.edu_dorm_placements SET SCHEMA m_boarding;
ALTER TABLE public.edu_dormitories SET SCHEMA m_boarding;
ALTER TABLE public.edu_health_visits SET SCHEMA m_boarding;
ALTER TABLE public.edu_leave_permits SET SCHEMA m_boarding;
ALTER TABLE public.edu_tahfidz_logs SET SCHEMA m_boarding;
ALTER TABLE public.pst_halaqah_members SET SCHEMA m_boarding;
ALTER TABLE public.pst_halaqahs SET SCHEMA m_boarding;
ALTER TABLE public.pst_kitab_progress SET SCHEMA m_boarding;
ALTER TABLE public.pst_kitabs SET SCHEMA m_boarding;
ALTER TABLE public.pst_prayer_attendance SET SCHEMA m_boarding;
ALTER TABLE public.pst_room_inspections SET SCHEMA m_boarding;
ALTER TABLE public.pst_tahfidz_exams SET SCHEMA m_boarding;
ALTER TABLE public.pst_violations SET SCHEMA m_boarding;
ALTER TABLE public.pst_visits SET SCHEMA m_boarding;

ALTER TABLE public.cbt_anti_cheat_events SET SCHEMA m_cbt;
ALTER TABLE public.cbt_attempt_answers SET SCHEMA m_cbt;
ALTER TABLE public.cbt_exam_sessions SET SCHEMA m_cbt;
ALTER TABLE public.cbt_exams SET SCHEMA m_cbt;
ALTER TABLE public.cbt_proctor_reports SET SCHEMA m_cbt;
ALTER TABLE public.cbt_question_banks SET SCHEMA m_cbt;
ALTER TABLE public.cbt_questions SET SCHEMA m_cbt;
ALTER TABLE public.cbt_student_attempts SET SCHEMA m_cbt;

ALTER TABLE public.bk_anecdotal_notes SET SCHEMA m_counseling;
ALTER TABLE public.bk_behavior_contracts SET SCHEMA m_counseling;
ALTER TABLE public.bk_case_access SET SCHEMA m_counseling;
ALTER TABLE public.bk_cases SET SCHEMA m_counseling;
ALTER TABLE public.bk_classical_services SET SCHEMA m_counseling;
ALTER TABLE public.bk_home_visits SET SCHEMA m_counseling;
ALTER TABLE public.bk_interest_assessments SET SCHEMA m_counseling;
ALTER TABLE public.bk_parent_summons SET SCHEMA m_counseling;
ALTER TABLE public.bk_programs SET SCHEMA m_counseling;
ALTER TABLE public.bk_referrals SET SCHEMA m_counseling;
ALTER TABLE public.bk_requests SET SCHEMA m_counseling;
ALTER TABLE public.bk_sessions SET SCHEMA m_counseling;

ALTER TABLE public.crs_assessments SET SCHEMA m_courses;
ALTER TABLE public.crs_batches SET SCHEMA m_courses;
ALTER TABLE public.crs_certificates SET SCHEMA m_courses;
ALTER TABLE public.crs_competency_units SET SCHEMA m_courses;
ALTER TABLE public.crs_enrollments SET SCHEMA m_courses;
ALTER TABLE public.crs_placements SET SCHEMA m_courses;
ALTER TABLE public.crs_programs SET SCHEMA m_courses;
ALTER TABLE public.crs_ratings SET SCHEMA m_courses;
ALTER TABLE public.crs_session_attendance SET SCHEMA m_courses;
ALTER TABLE public.crs_sessions SET SCHEMA m_courses;

ALTER TABLE public.lms_assignments SET SCHEMA m_elearning;
ALTER TABLE public.lms_class_announcements SET SCHEMA m_elearning;
ALTER TABLE public.lms_courses SET SCHEMA m_elearning;
ALTER TABLE public.lms_enrollments SET SCHEMA m_elearning;
ALTER TABLE public.lms_lessons SET SCHEMA m_elearning;
ALTER TABLE public.lms_quizzes SET SCHEMA m_elearning;
ALTER TABLE public.lms_submissions SET SCHEMA m_elearning;

ALTER TABLE public.hr_position_assignments SET SCHEMA m_employees;
ALTER TABLE public.hr_positions SET SCHEMA m_employees;
ALTER TABLE public.hr_transfers SET SCHEMA m_employees;
ALTER TABLE public.mod_employee_educations SET SCHEMA m_employees;
ALTER TABLE public.mod_employees SET SCHEMA m_employees;

ALTER TABLE public.mod_expense_claims SET SCHEMA m_expenses;

ALTER TABLE public.fed_access_log SET SCHEMA m_federation;
ALTER TABLE public.fed_dataset_grants SET SCHEMA m_federation;
ALTER TABLE public.fed_peers SET SCHEMA m_federation;

ALTER TABLE public.mod_id_card_templates SET SCHEMA m_id_cards;
ALTER TABLE public.mod_id_cards SET SCHEMA m_id_cards;

ALTER TABLE public.ind_bkk_jobs SET SCHEMA m_industry;
ALTER TABLE public.ind_partners_dudi SET SCHEMA m_industry;
ALTER TABLE public.ind_pkl_daily_journals SET SCHEMA m_industry;
ALTER TABLE public.ind_pkl_placements SET SCHEMA m_industry;

ALTER TABLE public.mod_inventory_items SET SCHEMA m_inventory;
ALTER TABLE public.mod_inventory_stock SET SCHEMA m_inventory;
ALTER TABLE public.mod_inventory_warehouses SET SCHEMA m_inventory;

ALTER TABLE public.mod_invoice_adjustments SET SCHEMA m_invoicing;
ALTER TABLE public.mod_invoice_allocations SET SCHEMA m_invoicing;
ALTER TABLE public.mod_invoice_ledgers SET SCHEMA m_invoicing;
ALTER TABLE public.mod_invoice_payment_charges SET SCHEMA m_invoicing;
ALTER TABLE public.mod_invoice_payments SET SCHEMA m_invoicing;
ALTER TABLE public.mod_invoices SET SCHEMA m_invoicing;

ALTER TABLE public.jrn_issues SET SCHEMA m_journal;
ALTER TABLE public.jrn_journals SET SCHEMA m_journal;
ALTER TABLE public.jrn_peer_reviews SET SCHEMA m_journal;
ALTER TABLE public.jrn_submissions SET SCHEMA m_journal;

ALTER TABLE public.ltr_dispositions SET SCHEMA m_letters;
ALTER TABLE public.ltr_incoming SET SCHEMA m_letters;
ALTER TABLE public.ltr_requests SET SCHEMA m_letters;
ALTER TABLE public.ltr_templates SET SCHEMA m_letters;
ALTER TABLE public.mod_letters SET SCHEMA m_letters;

ALTER TABLE public.lib_book_copies SET SCHEMA m_library;
ALTER TABLE public.lib_catalog_books SET SCHEMA m_library;
ALTER TABLE public.lib_circulations SET SCHEMA m_library;
ALTER TABLE public.lib_ebook_read_logs SET SCHEMA m_library;
ALTER TABLE public.lib_ebooks SET SCHEMA m_library;

ALTER TABLE public.lppm_bkd_summaries SET SCHEMA m_lppm_activities;
ALTER TABLE public.lppm_campus_activities SET SCHEMA m_lppm_activities;
ALTER TABLE public.lppm_grants SET SCHEMA m_lppm_activities;
ALTER TABLE public.lppm_outputs_hki SET SCHEMA m_lppm_activities;

ALTER TABLE public.mod_payroll_rate_configs SET SCHEMA m_payroll;
ALTER TABLE public.mod_payroll_runs SET SCHEMA m_payroll;
ALTER TABLE public.mod_payroll_ter_brackets SET SCHEMA m_payroll;
ALTER TABLE public.mod_payslips SET SCHEMA m_payroll;

ALTER TABLE public.pddikti_entity_mappings SET SCHEMA m_pddikti_connector;
ALTER TABLE public.pddikti_sync_configs SET SCHEMA m_pddikti_connector;
ALTER TABLE public.pddikti_sync_jobs SET SCHEMA m_pddikti_connector;

ALTER TABLE public.mod_pos_sale_items SET SCHEMA m_pos;
ALTER TABLE public.mod_pos_sales SET SCHEMA m_pos;
ALTER TABLE public.mod_pos_void_requests SET SCHEMA m_pos;
ALTER TABLE public.pos_categories SET SCHEMA m_pos;
ALTER TABLE public.pos_outlets SET SCHEMA m_pos;
ALTER TABLE public.pos_products SET SCHEMA m_pos;
ALTER TABLE public.pos_purchase_items SET SCHEMA m_pos;
ALTER TABLE public.pos_purchases SET SCHEMA m_pos;
ALTER TABLE public.pos_shifts SET SCHEMA m_pos;
ALTER TABLE public.pos_stock_moves SET SCHEMA m_pos;
ALTER TABLE public.pos_suppliers SET SCHEMA m_pos;

ALTER TABLE public.qa_ami_cycles SET SCHEMA m_quality_assurance;
ALTER TABLE public.qa_ami_findings SET SCHEMA m_quality_assurance;
ALTER TABLE public.qa_lkps_snapshots SET SCHEMA m_quality_assurance;
ALTER TABLE public.qa_ptk_actions SET SCHEMA m_quality_assurance;
ALTER TABLE public.qa_rtm_minutes SET SCHEMA m_quality_assurance;
ALTER TABLE public.qa_spme_accreditations SET SCHEMA m_quality_assurance;
ALTER TABLE public.qa_spmi_standards SET SCHEMA m_quality_assurance;

ALTER TABLE public.mod_applicants SET SCHEMA m_recruitment;

ALTER TABLE public.repo_item_files SET SCHEMA m_repository;
ALTER TABLE public.repo_items SET SCHEMA m_repository;

ALTER TABLE public.mod_sign_documents SET SCHEMA m_sign;

ALTER TABLE public.saf_discipline_points SET SCHEMA m_student_affairs;
ALTER TABLE public.saf_evote_ballots SET SCHEMA m_student_affairs;
ALTER TABLE public.saf_evote_elections SET SCHEMA m_student_affairs;
ALTER TABLE public.saf_evote_voter_roll SET SCHEMA m_student_affairs;
ALTER TABLE public.saf_extracurriculars SET SCHEMA m_student_affairs;
ALTER TABLE public.saf_student_orgs SET SCHEMA m_student_affairs;
ALTER TABLE public.saf_warning_letters SET SCHEMA m_student_affairs;

ALTER TABLE public.mod_students SET SCHEMA m_students;
ALTER TABLE public.ppdb_applications SET SCHEMA m_students;
ALTER TABLE public.ppdb_waves SET SCHEMA m_students;
ALTER TABLE public.stu_transfers SET SCHEMA m_students;

ALTER TABLE public.cur_teaching_modules SET SCHEMA m_teaching_modules;

ALTER TABLE public.mod_leave_requests SET SCHEMA m_time_off;
ALTER TABLE public.mod_substitute_triggers SET SCHEMA m_time_off;
ALTER TABLE public.mod_time_off_balances SET SCHEMA m_time_off;

ALTER TABLE public.mod_savings SET SCHEMA m_wallet;
ALTER TABLE public.mod_savings_withdrawals SET SCHEMA m_wallet;
ALTER TABLE public.mod_wallet_mandates SET SCHEMA m_wallet;
ALTER TABLE public.mod_wallet_transactions SET SCHEMA m_wallet;
ALTER TABLE public.mod_wallets SET SCHEMA m_wallet;

ALTER TABLE public.cms_page_blocks SET SCHEMA m_website;
ALTER TABLE public.cms_pages SET SCHEMA m_website;
ALTER TABLE public.cms_websites SET SCHEMA m_website;

-- Hak pakai skema + default privileges agar tabel baru dari migrasi modul
-- tetap dapat DML oleh peran aplikasi (setara migrasi 000011 untuk public).
DO $$
DECLARE
    s text;
    targets text[] := ARRAY['m_academic', 'm_accounting', 'm_appraisals', 'm_approvals', 'm_assets', 'm_attendance', 'm_blog', 'm_boarding', 'm_cbt', 'm_counseling', 'm_courses', 'm_elearning', 'm_employees', 'm_expenses', 'm_federation', 'm_id_cards', 'm_industry', 'm_inventory', 'm_invoicing', 'm_journal', 'm_letters', 'm_library', 'm_lppm_activities', 'm_payroll', 'm_pddikti_connector', 'm_pos', 'm_quality_assurance', 'm_recruitment', 'm_repository', 'm_sign', 'm_student_affairs', 'm_students', 'm_teaching_modules', 'm_time_off', 'm_wallet', 'm_website'];
BEGIN
    FOREACH s IN ARRAY targets LOOP
        IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'postren_app') THEN
            EXECUTE format('GRANT USAGE ON SCHEMA %I TO postren_app', s);
            EXECUTE format('ALTER DEFAULT PRIVILEGES IN SCHEMA %I GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO postren_app', s);
            EXECUTE format('ALTER DEFAULT PRIVILEGES IN SCHEMA %I GRANT USAGE, SELECT ON SEQUENCES TO postren_app', s);
        END IF;
        IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'postren_migrator') THEN
            EXECUTE format('GRANT USAGE ON SCHEMA %I TO postren_migrator', s);
        END IF;
    END LOOP;
END $$;
