-- T-222(a) tahap expand lanjutan: tautan kernel `person_id` untuk seluruh tabel
-- siswa dan pegawai. Kolom `student_id`/`<peran>_employee_id` tetap menjadi
-- kunci API sampai tahap contract; identitas orang disimpan sekali di
-- `core_persons` dan diisi trigger, termasuk lewat jalur generik `/rows`.
--
-- Pada tabel yang memuat siswa sekaligus pegawai (mis. `pst_tahfidz_exams`,
-- `bk_sessions`), `person_id` mengikuti **siswa** (pihak yang menjadi pokok
-- data); peran pegawai tetap di kolomnya sendiri dan ditautkan pada tahap
-- contract per pasangan modul.

-- Pegawai: nama kolom berbeda per tabel, jadi dibaca lewat `TG_ARGV`. Sebagian
-- tabel (`mod_payslips`, `mod_appraisals`) tidak punya kolom `scope_*`; ruang
-- kerja hanya dibandingkan bila kolomnya ada.
CREATE OR REPLACE FUNCTION postren_fill_person_from_employee() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE
    employee uuid;
    row_scope_type text := to_jsonb(NEW) ->> 'scope_type';
    row_scope_id uuid := (to_jsonb(NEW) ->> 'scope_id')::uuid;
BEGIN
    EXECUTE format('SELECT ($1).%I', TG_ARGV[0]) INTO employee USING NEW;
    IF employee IS NOT NULL THEN
        NEW.person_id := COALESCE((
            SELECT e.person_id
            FROM mod_employees e
            WHERE e.id = employee
              AND (row_scope_id IS NULL
                   OR (e.scope_type = row_scope_type AND e.scope_id = row_scope_id))
        ), NEW.person_id);
    END IF;
    RETURN NEW;
END $$;

ALTER TABLE edu_promotion_items ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE edu_promotion_items x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_edu_promotion_items_person ON edu_promotion_items (person_id);
CREATE TRIGGER trg_edu_promotion_items_person
    BEFORE INSERT OR UPDATE OF student_id ON edu_promotion_items
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE edu_study_group_memberships ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE edu_study_group_memberships x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_edu_study_group_memberships_person ON edu_study_group_memberships (person_id);
CREATE TRIGGER trg_edu_study_group_memberships_person
    BEFORE INSERT OR UPDATE OF student_id ON edu_study_group_memberships
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE grd_scores ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE grd_scores x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_grd_scores_person ON grd_scores (person_id);
CREATE TRIGGER trg_grd_scores_person
    BEFORE INSERT OR UPDATE OF student_id ON grd_scores
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE rpt_cards ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE rpt_cards x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_rpt_cards_person ON rpt_cards (person_id);
CREATE TRIGGER trg_rpt_cards_person
    BEFORE INSERT OR UPDATE OF student_id ON rpt_cards
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE rpt_cocurricular ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE rpt_cocurricular x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_rpt_cocurricular_person ON rpt_cocurricular (person_id);
CREATE TRIGGER trg_rpt_cocurricular_person
    BEFORE INSERT OR UPDATE OF student_id ON rpt_cocurricular
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE rpt_extracurricular_grades ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE rpt_extracurricular_grades x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_rpt_extracurricular_grades_person ON rpt_extracurricular_grades (person_id);
CREATE TRIGGER trg_rpt_extracurricular_grades_person
    BEFORE INSERT OR UPDATE OF student_id ON rpt_extracurricular_grades
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE edu_dorm_placements ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE edu_dorm_placements x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_edu_dorm_placements_person ON edu_dorm_placements (person_id);
CREATE TRIGGER trg_edu_dorm_placements_person
    BEFORE INSERT OR UPDATE OF student_id ON edu_dorm_placements
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE edu_health_visits ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE edu_health_visits x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_edu_health_visits_person ON edu_health_visits (person_id);
CREATE TRIGGER trg_edu_health_visits_person
    BEFORE INSERT OR UPDATE OF student_id ON edu_health_visits
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE edu_leave_permits ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE edu_leave_permits x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_edu_leave_permits_person ON edu_leave_permits (person_id);
CREATE TRIGGER trg_edu_leave_permits_person
    BEFORE INSERT OR UPDATE OF student_id ON edu_leave_permits
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE edu_tahfidz_logs ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE edu_tahfidz_logs x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_edu_tahfidz_logs_person ON edu_tahfidz_logs (person_id);
CREATE TRIGGER trg_edu_tahfidz_logs_person
    BEFORE INSERT OR UPDATE OF student_id ON edu_tahfidz_logs
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE pst_halaqah_members ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE pst_halaqah_members x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_pst_halaqah_members_person ON pst_halaqah_members (person_id);
CREATE TRIGGER trg_pst_halaqah_members_person
    BEFORE INSERT OR UPDATE OF student_id ON pst_halaqah_members
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE pst_kitab_progress ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE pst_kitab_progress x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_pst_kitab_progress_person ON pst_kitab_progress (person_id);
CREATE TRIGGER trg_pst_kitab_progress_person
    BEFORE INSERT OR UPDATE OF student_id ON pst_kitab_progress
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE pst_prayer_attendance ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE pst_prayer_attendance x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_pst_prayer_attendance_person ON pst_prayer_attendance (person_id);
CREATE TRIGGER trg_pst_prayer_attendance_person
    BEFORE INSERT OR UPDATE OF student_id ON pst_prayer_attendance
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE pst_tahfidz_exams ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE pst_tahfidz_exams x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_pst_tahfidz_exams_person ON pst_tahfidz_exams (person_id);
CREATE TRIGGER trg_pst_tahfidz_exams_person
    BEFORE INSERT OR UPDATE OF student_id ON pst_tahfidz_exams
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE pst_violations ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE pst_violations x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_pst_violations_person ON pst_violations (person_id);
CREATE TRIGGER trg_pst_violations_person
    BEFORE INSERT OR UPDATE OF student_id ON pst_violations
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE pst_visits ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE pst_visits x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_pst_visits_person ON pst_visits (person_id);
CREATE TRIGGER trg_pst_visits_person
    BEFORE INSERT OR UPDATE OF student_id ON pst_visits
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE cbt_student_attempts ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE cbt_student_attempts x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_cbt_student_attempts_person ON cbt_student_attempts (person_id);
CREATE TRIGGER trg_cbt_student_attempts_person
    BEFORE INSERT OR UPDATE OF student_id ON cbt_student_attempts
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE bk_anecdotal_notes ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE bk_anecdotal_notes x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_bk_anecdotal_notes_person ON bk_anecdotal_notes (person_id);
CREATE TRIGGER trg_bk_anecdotal_notes_person
    BEFORE INSERT OR UPDATE OF student_id ON bk_anecdotal_notes
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE bk_behavior_contracts ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE bk_behavior_contracts x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_bk_behavior_contracts_person ON bk_behavior_contracts (person_id);
CREATE TRIGGER trg_bk_behavior_contracts_person
    BEFORE INSERT OR UPDATE OF student_id ON bk_behavior_contracts
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE bk_cases ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE bk_cases x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_bk_cases_person ON bk_cases (person_id);
CREATE TRIGGER trg_bk_cases_person
    BEFORE INSERT OR UPDATE OF student_id ON bk_cases
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE bk_home_visits ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE bk_home_visits x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_bk_home_visits_person ON bk_home_visits (person_id);
CREATE TRIGGER trg_bk_home_visits_person
    BEFORE INSERT OR UPDATE OF student_id ON bk_home_visits
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE bk_interest_assessments ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE bk_interest_assessments x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_bk_interest_assessments_person ON bk_interest_assessments (person_id);
CREATE TRIGGER trg_bk_interest_assessments_person
    BEFORE INSERT OR UPDATE OF student_id ON bk_interest_assessments
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE bk_parent_summons ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE bk_parent_summons x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_bk_parent_summons_person ON bk_parent_summons (person_id);
CREATE TRIGGER trg_bk_parent_summons_person
    BEFORE INSERT OR UPDATE OF student_id ON bk_parent_summons
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE bk_referrals ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE bk_referrals x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_bk_referrals_person ON bk_referrals (person_id);
CREATE TRIGGER trg_bk_referrals_person
    BEFORE INSERT OR UPDATE OF student_id ON bk_referrals
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE bk_requests ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE bk_requests x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_bk_requests_person ON bk_requests (person_id);
CREATE TRIGGER trg_bk_requests_person
    BEFORE INSERT OR UPDATE OF student_id ON bk_requests
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE bk_sessions ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE bk_sessions x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_bk_sessions_person ON bk_sessions (person_id);
CREATE TRIGGER trg_bk_sessions_person
    BEFORE INSERT OR UPDATE OF student_id ON bk_sessions
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE crs_enrollments ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE crs_enrollments x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_crs_enrollments_person ON crs_enrollments (person_id);
CREATE TRIGGER trg_crs_enrollments_person
    BEFORE INSERT OR UPDATE OF student_id ON crs_enrollments
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE crs_placements ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE crs_placements x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_crs_placements_person ON crs_placements (person_id);
CREATE TRIGGER trg_crs_placements_person
    BEFORE INSERT OR UPDATE OF student_id ON crs_placements
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE crs_ratings ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE crs_ratings x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_crs_ratings_person ON crs_ratings (person_id);
CREATE TRIGGER trg_crs_ratings_person
    BEFORE INSERT OR UPDATE OF student_id ON crs_ratings
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE crs_session_attendance ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE crs_session_attendance x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_crs_session_attendance_person ON crs_session_attendance (person_id);
CREATE TRIGGER trg_crs_session_attendance_person
    BEFORE INSERT OR UPDATE OF student_id ON crs_session_attendance
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE lms_enrollments ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE lms_enrollments x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_lms_enrollments_person ON lms_enrollments (person_id);
CREATE TRIGGER trg_lms_enrollments_person
    BEFORE INSERT OR UPDATE OF student_id ON lms_enrollments
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE lms_submissions ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE lms_submissions x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_lms_submissions_person ON lms_submissions (person_id);
CREATE TRIGGER trg_lms_submissions_person
    BEFORE INSERT OR UPDATE OF student_id ON lms_submissions
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE pt_academic_leaves ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE pt_academic_leaves x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_pt_academic_leaves_person ON pt_academic_leaves (person_id);
CREATE TRIGGER trg_pt_academic_leaves_person
    BEFORE INSERT OR UPDATE OF student_id ON pt_academic_leaves
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE pt_grades ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE pt_grades x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_pt_grades_person ON pt_grades (person_id);
CREATE TRIGGER trg_pt_grades_person
    BEFORE INSERT OR UPDATE OF student_id ON pt_grades
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE pt_krs_items ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE pt_krs_items x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_pt_krs_items_person ON pt_krs_items (person_id);
CREATE TRIGGER trg_pt_krs_items_person
    BEFORE INSERT OR UPDATE OF student_id ON pt_krs_items
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE pt_student_semesters ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE pt_student_semesters x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_pt_student_semesters_person ON pt_student_semesters (person_id);
CREATE TRIGGER trg_pt_student_semesters_person
    BEFORE INSERT OR UPDATE OF student_id ON pt_student_semesters
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE pt_tracer_studies ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE pt_tracer_studies x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_pt_tracer_studies_person ON pt_tracer_studies (person_id);
CREATE TRIGGER trg_pt_tracer_studies_person
    BEFORE INSERT OR UPDATE OF student_id ON pt_tracer_studies
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE ltr_requests ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE ltr_requests x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_ltr_requests_person ON ltr_requests (person_id);
CREATE TRIGGER trg_ltr_requests_person
    BEFORE INSERT OR UPDATE OF student_id ON ltr_requests
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE saf_discipline_points ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE saf_discipline_points x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_saf_discipline_points_person ON saf_discipline_points (person_id);
CREATE TRIGGER trg_saf_discipline_points_person
    BEFORE INSERT OR UPDATE OF student_id ON saf_discipline_points
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE saf_evote_voter_roll ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE saf_evote_voter_roll x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_saf_evote_voter_roll_person ON saf_evote_voter_roll (person_id);
CREATE TRIGGER trg_saf_evote_voter_roll_person
    BEFORE INSERT OR UPDATE OF student_id ON saf_evote_voter_roll
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE saf_warning_letters ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE saf_warning_letters x SET person_id = s.person_id FROM mod_students s
WHERE s.id = x.student_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_saf_warning_letters_person ON saf_warning_letters (person_id);
CREATE TRIGGER trg_saf_warning_letters_person
    BEFORE INSERT OR UPDATE OF student_id ON saf_warning_letters
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE edu_schedule_substitutions ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE edu_schedule_substitutions x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.substitute_employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_edu_schedule_substitutions_person ON edu_schedule_substitutions (person_id);
CREATE TRIGGER trg_edu_schedule_substitutions_person
    BEFORE INSERT OR UPDATE OF substitute_employee_id ON edu_schedule_substitutions
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('substitute_employee_id');

ALTER TABLE edu_schedules ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE edu_schedules x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_edu_schedules_person ON edu_schedules (person_id);
CREATE TRIGGER trg_edu_schedules_person
    BEFORE INSERT OR UPDATE OF employee_id ON edu_schedules
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('employee_id');

ALTER TABLE edu_study_groups ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE edu_study_groups x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.homeroom_employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_edu_study_groups_person ON edu_study_groups (person_id);
CREATE TRIGGER trg_edu_study_groups_person
    BEFORE INSERT OR UPDATE OF homeroom_employee_id ON edu_study_groups
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('homeroom_employee_id');

ALTER TABLE edu_teaching_assignments ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE edu_teaching_assignments x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_edu_teaching_assignments_person ON edu_teaching_assignments (person_id);
CREATE TRIGGER trg_edu_teaching_assignments_person
    BEFORE INSERT OR UPDATE OF employee_id ON edu_teaching_assignments
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('employee_id');

ALTER TABLE mod_appraisals ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE mod_appraisals x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_mod_appraisals_person ON mod_appraisals (person_id);
CREATE TRIGGER trg_mod_appraisals_person
    BEFORE INSERT OR UPDATE OF employee_id ON mod_appraisals
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('employee_id');

ALTER TABLE pst_halaqahs ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE pst_halaqahs x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.teacher_employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_pst_halaqahs_person ON pst_halaqahs (person_id);
CREATE TRIGGER trg_pst_halaqahs_person
    BEFORE INSERT OR UPDATE OF teacher_employee_id ON pst_halaqahs
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('teacher_employee_id');

ALTER TABLE bk_classical_services ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE bk_classical_services x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.counselor_employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_bk_classical_services_person ON bk_classical_services (person_id);
CREATE TRIGGER trg_bk_classical_services_person
    BEFORE INSERT OR UPDATE OF counselor_employee_id ON bk_classical_services
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('counselor_employee_id');

ALTER TABLE crs_batches ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE crs_batches x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.instructor_employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_crs_batches_person ON crs_batches (person_id);
CREATE TRIGGER trg_crs_batches_person
    BEFORE INSERT OR UPDATE OF instructor_employee_id ON crs_batches
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('instructor_employee_id');

ALTER TABLE pt_class_offerings ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE pt_class_offerings x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.lecturer_employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_pt_class_offerings_person ON pt_class_offerings (person_id);
CREATE TRIGGER trg_pt_class_offerings_person
    BEFORE INSERT OR UPDATE OF lecturer_employee_id ON pt_class_offerings
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('lecturer_employee_id');

ALTER TABLE ltr_dispositions ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE ltr_dispositions x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.to_employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_ltr_dispositions_person ON ltr_dispositions (person_id);
CREATE TRIGGER trg_ltr_dispositions_person
    BEFORE INSERT OR UPDATE OF to_employee_id ON ltr_dispositions
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('to_employee_id');

ALTER TABLE mod_payslips ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE mod_payslips x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_mod_payslips_person ON mod_payslips (person_id);
CREATE TRIGGER trg_mod_payslips_person
    BEFORE INSERT OR UPDATE OF employee_id ON mod_payslips
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('employee_id');

ALTER TABLE pos_outlets ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE pos_outlets x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.manager_employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_pos_outlets_person ON pos_outlets (person_id);
CREATE TRIGGER trg_pos_outlets_person
    BEFORE INSERT OR UPDATE OF manager_employee_id ON pos_outlets
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('manager_employee_id');

ALTER TABLE mod_applicants ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE mod_applicants x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.converted_employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_mod_applicants_person ON mod_applicants (person_id);
CREATE TRIGGER trg_mod_applicants_person
    BEFORE INSERT OR UPDATE OF converted_employee_id ON mod_applicants
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('converted_employee_id');

ALTER TABLE saf_extracurriculars ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE saf_extracurriculars x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.coach_employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_saf_extracurriculars_person ON saf_extracurriculars (person_id);
CREATE TRIGGER trg_saf_extracurriculars_person
    BEFORE INSERT OR UPDATE OF coach_employee_id ON saf_extracurriculars
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('coach_employee_id');

ALTER TABLE mod_leave_requests ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE mod_leave_requests x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_mod_leave_requests_person ON mod_leave_requests (person_id);
CREATE TRIGGER trg_mod_leave_requests_person
    BEFORE INSERT OR UPDATE OF employee_id ON mod_leave_requests
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('employee_id');

ALTER TABLE mod_substitute_triggers ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE mod_substitute_triggers x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_mod_substitute_triggers_person ON mod_substitute_triggers (person_id);
CREATE TRIGGER trg_mod_substitute_triggers_person
    BEFORE INSERT OR UPDATE OF employee_id ON mod_substitute_triggers
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('employee_id');

ALTER TABLE mod_time_off_balances ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE mod_time_off_balances x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_mod_time_off_balances_person ON mod_time_off_balances (person_id);
CREATE TRIGGER trg_mod_time_off_balances_person
    BEFORE INSERT OR UPDATE OF employee_id ON mod_time_off_balances
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('employee_id');

ALTER TABLE mod_expense_claims ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE mod_expense_claims x SET person_id = e.person_id FROM mod_employees e
WHERE e.id = x.employee_id AND x.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_mod_expense_claims_person ON mod_expense_claims (person_id);
CREATE TRIGGER trg_mod_expense_claims_person
    BEFORE INSERT OR UPDATE OF employee_id ON mod_expense_claims
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_employee('employee_id');

