-- Staff now fill these records themselves, often two people at the same time. The database keeps
-- one row for each thing that exists once: a pupil's grade for one activity in one semester, one
-- syahadah number, one purchase number. Where a pupil had two grades, the newest one stays.
SELECT set_config('app.bypass_rls', 'on', true);

DELETE FROM m_academic.rpt_cocurricular old
USING m_academic.rpt_cocurricular newer
WHERE newer.student_id = old.student_id AND newer.period_id = old.period_id
  AND newer.dimension = old.dimension AND LOWER(newer.theme) = LOWER(old.theme)
  AND (newer.updated_at, newer.id) > (old.updated_at, old.id);

CREATE UNIQUE INDEX uq_rpt_cocurricular_once
    ON m_academic.rpt_cocurricular (student_id, period_id, dimension, LOWER(theme));

DELETE FROM m_academic.rpt_extracurricular_grades old
USING m_academic.rpt_extracurricular_grades newer
WHERE newer.student_id = old.student_id AND newer.period_id = old.period_id
  AND newer.extracurricular_id = old.extracurricular_id
  AND (newer.updated_at, newer.id) > (old.updated_at, old.id);

CREATE UNIQUE INDEX uq_rpt_extracurricular_grades_once
    ON m_academic.rpt_extracurricular_grades (student_id, period_id, extracurricular_id);

-- Numbers used twice keep both rows; the later ones get a suffix so nothing is lost.
UPDATE m_boarding.pst_tahfidz_exams exam
SET certificate_number = LEFT(exam.certificate_number, 70) || '-' || twice.nth
FROM (
    SELECT id, ROW_NUMBER() OVER (
        PARTITION BY scope_id, certificate_number ORDER BY created_at, id) AS nth
    FROM m_boarding.pst_tahfidz_exams WHERE certificate_number IS NOT NULL
) twice
WHERE twice.id = exam.id AND twice.nth > 1;

CREATE UNIQUE INDEX uq_pst_tahfidz_exams_certificate
    ON m_boarding.pst_tahfidz_exams (scope_id, certificate_number)
    WHERE certificate_number IS NOT NULL;

UPDATE m_pos.pos_purchases purchase
SET purchase_number = LEFT(purchase.purchase_number, 40) || '-' || twice.nth
FROM (
    SELECT id, ROW_NUMBER() OVER (
        PARTITION BY scope_id, purchase_number ORDER BY created_at, id) AS nth
    FROM m_pos.pos_purchases WHERE purchase_number IS NOT NULL
) twice
WHERE twice.id = purchase.id AND twice.nth > 1;

CREATE UNIQUE INDEX uq_pos_purchases_number
    ON m_pos.pos_purchases (scope_id, purchase_number)
    WHERE purchase_number IS NOT NULL;
