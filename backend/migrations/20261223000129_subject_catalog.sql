-- Subjects described by curriculum, and the Foundation's choice of which institution shows them.
ALTER TABLE m_academic.edu_subjects
    ADD COLUMN framework_type VARCHAR(30) CHECK (framework_type IN ('MERDEKA', 'K13', 'CUSTOM')),
    ADD COLUMN stage VARCHAR(10) CHECK (stage IN ('PAUD', 'SD', 'SMP', 'SMA', 'SMK')),
    ADD COLUMN cluster VARCHAR(60),
    ADD COLUMN subject_group VARCHAR(60),
    ADD COLUMN phases VARCHAR(20) CHECK (phases ~ '^[A-F](,[A-F])*$'),
    ADD COLUMN grade_hours JSONB,
    ADD COLUMN catalog_key VARCHAR(60),
    ADD COLUMN shown_in VARCHAR(10) NOT NULL DEFAULT 'ALL' CHECK (shown_in IN ('ALL', 'SELECTED'));

COMMENT ON COLUMN m_academic.edu_subjects.shown_in IS
    'Foundation rows only: ALL = every institution, SELECTED = institutions in edu_subject_adoptions.';

CREATE UNIQUE INDEX uq_edu_subjects_catalog
    ON m_academic.edu_subjects (scope_id, catalog_key) WHERE catalog_key IS NOT NULL;

CREATE TABLE m_academic.edu_subject_adoptions (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type = 'FOUNDATION'),
    scope_id UUID NOT NULL,
    subject_id UUID NOT NULL REFERENCES m_academic.edu_subjects (id) ON DELETE CASCADE,
    institution_id UUID NOT NULL REFERENCES core_institutions (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (subject_id, institution_id)
);
CREATE INDEX idx_edu_subject_adoptions_institution
    ON m_academic.edu_subject_adoptions (institution_id);

ALTER TABLE m_academic.edu_subject_adoptions ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_academic.edu_subject_adoptions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_edu_subject_adoptions ON m_academic.edu_subject_adoptions
    USING (edutren_scope_allowed(scope_type, scope_id));
