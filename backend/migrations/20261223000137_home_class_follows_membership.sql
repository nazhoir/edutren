-- A student's class was written down twice: the student form filled mod_students.study_group_id,
-- while schedules, grades, invoices, and the portal read edu_study_group_memberships. The member
-- list is now the only record; the columns on the student follow it.
SELECT set_config('app.bypass_rls', 'on', true);

CREATE OR REPLACE FUNCTION edutren_sync_student_grade() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE
    target_student UUID;
    class_id UUID;
    grade_name TEXT;
BEGIN
    IF TG_OP = 'DELETE' THEN
        target_student := OLD.student_id;
    ELSE
        target_student := NEW.student_id;
    END IF;

    SELECT g.id, l.name INTO class_id, grade_name
    FROM edu_study_group_memberships m
    JOIN edu_study_groups g ON g.id = m.study_group_id
    JOIN edu_grade_levels l ON l.id = g.grade_level_id
    WHERE m.student_id = target_student
      AND m.primary_period_id IS NOT NULL
    ORDER BY m.joined_on DESC, m.created_at DESC
    LIMIT 1;

    UPDATE mod_students
    SET grade = grade_name, study_group_id = class_id
    WHERE id = target_student
      AND (grade IS DISTINCT FROM grade_name OR study_group_id IS DISTINCT FROM class_id);

    RETURN NULL;
END $$;

-- Classes chosen on the student form so far become real memberships.
INSERT INTO m_academic.edu_study_group_memberships
    (id, scope_type, scope_id, study_group_id, student_id, primary_period_id)
SELECT gen_random_uuid(), s.scope_type, s.scope_id, g.id, s.id, g.period_id
FROM m_students.mod_students s
JOIN m_academic.edu_study_groups g
  ON g.id = s.study_group_id AND g.scope_type = s.scope_type AND g.scope_id = s.scope_id
WHERE s.status = 'ACTIVE'
  AND g.group_type = 'PRIMARY_HOMEROOM'
  AND NOT EXISTS (
      SELECT 1 FROM m_academic.edu_study_group_memberships m
      WHERE m.student_id = s.id AND m.primary_period_id = g.period_id)
ON CONFLICT DO NOTHING;

UPDATE m_students.mod_students s
SET study_group_id = latest.study_group_id
FROM (
    SELECT DISTINCT ON (student_id) student_id, study_group_id
    FROM m_academic.edu_study_group_memberships
    WHERE primary_period_id IS NOT NULL
    ORDER BY student_id, joined_on DESC, created_at DESC
) latest
WHERE latest.student_id = s.id
  AND s.study_group_id IS DISTINCT FROM latest.study_group_id;
