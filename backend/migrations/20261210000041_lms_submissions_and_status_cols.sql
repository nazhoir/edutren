-- ACT-21: pengumpulan tugas LMS (lms_submissions) serta status sirkulasi perpustakaan & jurnal PKL.

CREATE TABLE lms_submissions (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    assignment_id UUID NOT NULL REFERENCES lms_assignments (id) ON DELETE CASCADE,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    submitted_at TIMESTAMPTZ,
    answer_text TEXT,
    file_key TEXT,
    score NUMERIC(6, 2),
    feedback TEXT,
    status VARCHAR(16) NOT NULL DEFAULT 'ASSIGNED' CHECK (status IN ('ASSIGNED', 'SUBMITTED', 'LATE', 'GRADED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (assignment_id, student_id)
);

ALTER TABLE lms_submissions ENABLE ROW LEVEL SECURITY;
ALTER TABLE lms_submissions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_lms_submissions ON lms_submissions
    USING (edutren_scope_allowed(scope_type, scope_id));

ALTER TABLE lib_circulations
    ADD COLUMN IF NOT EXISTS status VARCHAR(16) NOT NULL DEFAULT 'LOANED'
        CHECK (status IN ('LOANED', 'RETURNED', 'OVERDUE'));

ALTER TABLE ind_pkl_daily_journals
    ADD COLUMN IF NOT EXISTS status VARCHAR(16) NOT NULL DEFAULT 'PENDING'
        CHECK (status IN ('PENDING', 'VALIDATED'));
