-- ACT-22: SIAKAD Perguruan Tinggi lengkap (mata kuliah, kelas kuliah, KRS item, nilai mutu, semester mahasiswa, cuti, wisuda, tracer study).

CREATE TABLE pt_courses (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    study_program_id UUID REFERENCES pt_study_programs (id) ON DELETE SET NULL,
    code VARCHAR(30) NOT NULL,
    name VARCHAR(160) NOT NULL,
    credits SMALLINT NOT NULL CHECK (credits BETWEEN 1 AND 12),
    semester_no SMALLINT,
    prerequisite_course_id UUID REFERENCES pt_courses (id) ON DELETE SET NULL,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, code)
);

ALTER TABLE pt_courses ENABLE ROW LEVEL SECURITY;
ALTER TABLE pt_courses FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pt_courses ON pt_courses
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE pt_class_offerings (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    period_id UUID NOT NULL REFERENCES edu_academic_periods (id) ON DELETE RESTRICT,
    course_id UUID NOT NULL REFERENCES pt_courses (id) ON DELETE RESTRICT,
    class_code VARCHAR(20) NOT NULL,
    lecturer_employee_id UUID REFERENCES mod_employees (id) ON DELETE SET NULL,
    room VARCHAR(60),
    schedule_label VARCHAR(120),
    capacity INTEGER NOT NULL DEFAULT 40,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pt_class_offerings ENABLE ROW LEVEL SECURITY;
ALTER TABLE pt_class_offerings FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pt_class_offerings ON pt_class_offerings
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE pt_krs_items (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    offering_id UUID NOT NULL REFERENCES pt_class_offerings (id) ON DELETE RESTRICT,
    status VARCHAR(16) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'SUBMITTED', 'APPROVED', 'REJECTED', 'DROPPED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (student_id, offering_id)
);

ALTER TABLE pt_krs_items ENABLE ROW LEVEL SECURITY;
ALTER TABLE pt_krs_items FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pt_krs_items ON pt_krs_items
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE pt_grades (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    krs_item_id UUID NOT NULL REFERENCES pt_krs_items (id) ON DELETE CASCADE,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    course_id UUID NOT NULL REFERENCES pt_courses (id) ON DELETE RESTRICT,
    numeric_score NUMERIC(5, 2),
    letter_grade VARCHAR(4),
    grade_point NUMERIC(3, 2),
    status VARCHAR(16) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'FINAL')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (krs_item_id)
);

ALTER TABLE pt_grades ENABLE ROW LEVEL SECURITY;
ALTER TABLE pt_grades FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pt_grades ON pt_grades
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE pt_student_semesters (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    period_id UUID NOT NULL REFERENCES edu_academic_periods (id) ON DELETE RESTRICT,
    semester_no SMALLINT NOT NULL,
    ips NUMERIC(3, 2) NOT NULL DEFAULT 0,
    ipk NUMERIC(3, 2) NOT NULL DEFAULT 0,
    credits_taken SMALLINT NOT NULL DEFAULT 0,
    credits_total SMALLINT NOT NULL DEFAULT 0,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'LEAVE', 'INACTIVE', 'GRADUATED', 'DROPPED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (student_id, period_id)
);

ALTER TABLE pt_student_semesters ENABLE ROW LEVEL SECURITY;
ALTER TABLE pt_student_semesters FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pt_student_semesters ON pt_student_semesters
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE pt_academic_leaves (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    period_id UUID NOT NULL REFERENCES edu_academic_periods (id) ON DELETE RESTRICT,
    reason TEXT NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'PENDING' CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED')),
    decided_by UUID REFERENCES core_users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pt_academic_leaves ENABLE ROW LEVEL SECURITY;
ALTER TABLE pt_academic_leaves FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pt_academic_leaves ON pt_academic_leaves
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE pt_ceremonies (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(160) NOT NULL,
    held_on DATE NOT NULL,
    location VARCHAR(200),
    quota INTEGER,
    status VARCHAR(16) NOT NULL DEFAULT 'PLANNED' CHECK (status IN ('PLANNED', 'OPEN', 'DONE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pt_ceremonies ENABLE ROW LEVEL SECURITY;
ALTER TABLE pt_ceremonies FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pt_ceremonies ON pt_ceremonies
    USING (postren_scope_allowed(scope_type, scope_id));

ALTER TABLE pt_yudisium_graduations
    ADD COLUMN IF NOT EXISTS ceremony_id UUID REFERENCES pt_ceremonies (id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS predicate VARCHAR(40);

CREATE TABLE pt_tracer_studies (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    graduation_year INTEGER NOT NULL,
    employment_status VARCHAR(24) NOT NULL CHECK (employment_status IN ('EMPLOYED', 'SELF_EMPLOYED', 'STUDYING', 'SEEKING')),
    company_name VARCHAR(200),
    months_to_job INTEGER,
    note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pt_tracer_studies ENABLE ROW LEVEL SECURITY;
ALTER TABLE pt_tracer_studies FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pt_tracer_studies ON pt_tracer_studies
    USING (postren_scope_allowed(scope_type, scope_id));
