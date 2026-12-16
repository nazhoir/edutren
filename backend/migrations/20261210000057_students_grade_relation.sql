-- T-101: kelas siswa diturunkan dari rombel induk. `mod_students.grade` tetap
-- ada sebagai cache untuk laporan/impor, tetapi diisi dari
-- `edu_study_groups -> edu_grade_levels` setiap keanggotaan rombel induk
-- berubah. Penulisan teks bebas ditolak di modul (lihat `mod-students`).

CREATE OR REPLACE FUNCTION edutren_sync_student_grade() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE
    target_student UUID;
    grade_name TEXT;
BEGIN
    IF TG_OP = 'DELETE' THEN
        target_student := OLD.student_id;
    ELSE
        target_student := NEW.student_id;
    END IF;

    SELECT l.name INTO grade_name
    FROM edu_study_group_memberships m
    JOIN edu_study_groups g ON g.id = m.study_group_id
    JOIN edu_grade_levels l ON l.id = g.grade_level_id
    WHERE m.student_id = target_student
      AND m.primary_period_id IS NOT NULL
    ORDER BY m.joined_on DESC, m.created_at DESC
    LIMIT 1;

    UPDATE mod_students
    SET grade = grade_name
    WHERE id = target_student
      AND grade IS DISTINCT FROM grade_name;

    RETURN NULL;
END $$;

CREATE TRIGGER trg_membership_grade
    AFTER INSERT OR UPDATE OR DELETE ON edu_study_group_memberships
    FOR EACH ROW EXECUTE FUNCTION edutren_sync_student_grade();
