-- Koordinator kokurikuler per rombel dan peserta ekstrakurikuler per semester. Non-destruktif.
SELECT set_config('app.bypass_rls', 'on', true);

-- ------------------------------------------------------------------ koordinator kokurikuler
ALTER TABLE m_academic.edu_study_groups
    ADD COLUMN cocurricular_coordinator_id UUID
        REFERENCES m_employees.mod_employees (id) ON DELETE SET NULL;
CREATE INDEX idx_edu_study_groups_cocurricular
    ON m_academic.edu_study_groups (cocurricular_coordinator_id)
    WHERE cocurricular_coordinator_id IS NOT NULL;

-- ------------------------------------------------------------------ peserta ekskul
CREATE TABLE m_student_affairs.saf_extracurricular_members (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    extracurricular_id UUID NOT NULL
        REFERENCES m_student_affairs.saf_extracurriculars (id) ON DELETE CASCADE,
    student_id UUID NOT NULL REFERENCES m_students.mod_students (id) ON DELETE CASCADE,
    period_id UUID NOT NULL REFERENCES m_academic.edu_academic_periods (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (extracurricular_id, period_id, student_id)
);
CREATE INDEX idx_saf_extracurricular_members_scope
    ON m_student_affairs.saf_extracurricular_members (scope_type, scope_id, period_id);
CREATE INDEX idx_saf_extracurricular_members_student
    ON m_student_affairs.saf_extracurricular_members (student_id);
CREATE INDEX idx_saf_extracurricular_members_period
    ON m_student_affairs.saf_extracurricular_members (period_id);

ALTER TABLE m_student_affairs.saf_extracurricular_members ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_student_affairs.saf_extracurricular_members FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_saf_extracurricular_members
    ON m_student_affairs.saf_extracurricular_members
    USING (edutren_scope_allowed(scope_type::text, scope_id));

-- Siswa yang sudah punya nilai ekskul memang mengikuti ekskul itu.
INSERT INTO m_student_affairs.saf_extracurricular_members
    (scope_type, scope_id, extracurricular_id, student_id, period_id)
SELECT scope_type, scope_id, extracurricular_id, student_id, period_id
FROM m_academic.rpt_extracurricular_grades
ON CONFLICT DO NOTHING;
