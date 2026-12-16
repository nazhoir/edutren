-- ACT-17: tujuan pembelajaran (TP), kokurikuler, nilai ekstrakurikuler, dan kolom nilai Kurikulum Merdeka.

CREATE TABLE grd_learning_objectives (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    subject VARCHAR(100) NOT NULL,
    grade_level_id UUID NOT NULL REFERENCES edu_grade_levels (id) ON DELETE CASCADE,
    phase VARCHAR(4) NOT NULL CHECK (phase IN ('D', 'E', 'F')),
    code VARCHAR(30) NOT NULL,
    description TEXT NOT NULL,
    sequence INTEGER,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE grd_learning_objectives ENABLE ROW LEVEL SECURITY;
ALTER TABLE grd_learning_objectives FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_grd_learning_objectives ON grd_learning_objectives
    USING (postren_scope_allowed(scope_type, scope_id));

ALTER TABLE grd_components
    ADD COLUMN IF NOT EXISTS kind VARCHAR(20),
    ADD COLUMN IF NOT EXISTS objective_code VARCHAR(40),
    ADD COLUMN IF NOT EXISTS assessed_on DATE;

ALTER TABLE grd_scores
    ADD COLUMN IF NOT EXISTS mark VARCHAR(24);

CREATE TABLE rpt_cocurricular (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    period_id UUID NOT NULL REFERENCES edu_academic_periods (id) ON DELETE CASCADE,
    theme VARCHAR(200) NOT NULL,
    dimension VARCHAR(30) NOT NULL CHECK (dimension IN (
        'KEIMANAN', 'KEWARGAAN', 'PENALARAN_KRITIS', 'KREATIVITAS',
        'KOLABORASI', 'KEMANDIRIAN', 'KESEHATAN', 'KOMUNIKASI'
    )),
    level VARCHAR(8) NOT NULL CHECK (level IN ('BB', 'MB', 'BSH', 'SB')),
    note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE rpt_cocurricular ENABLE ROW LEVEL SECURITY;
ALTER TABLE rpt_cocurricular FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_rpt_cocurricular ON rpt_cocurricular
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE rpt_extracurricular_grades (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    period_id UUID NOT NULL REFERENCES edu_academic_periods (id) ON DELETE CASCADE,
    extracurricular_id UUID NOT NULL REFERENCES saf_extracurriculars (id) ON DELETE RESTRICT,
    predicate VARCHAR(20) NOT NULL CHECK (predicate IN ('SANGAT_BAIK', 'BAIK', 'CUKUP', 'KURANG')),
    note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE rpt_extracurricular_grades ENABLE ROW LEVEL SECURITY;
ALTER TABLE rpt_extracurricular_grades FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_rpt_extracurricular_grades ON rpt_extracurricular_grades
    USING (postren_scope_allowed(scope_type, scope_id));
