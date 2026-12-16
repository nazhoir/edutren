-- ACT-23: modul baru mod-courses (LKP / Pendidikan Non-Formal).

CREATE TABLE crs_programs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    code VARCHAR(30) NOT NULL,
    name VARCHAR(160) NOT NULL,
    duration_hours INTEGER NOT NULL DEFAULT 0,
    fee_minor BIGINT NOT NULL DEFAULT 0 CHECK (fee_minor >= 0),
    description TEXT,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, code)
);

ALTER TABLE crs_programs ENABLE ROW LEVEL SECURITY;
ALTER TABLE crs_programs FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_crs_programs ON crs_programs
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE crs_competency_units (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    program_id UUID NOT NULL REFERENCES crs_programs (id) ON DELETE CASCADE,
    code VARCHAR(40) NOT NULL,
    title VARCHAR(200) NOT NULL,
    min_score NUMERIC(5, 2) NOT NULL DEFAULT 70,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE crs_competency_units ENABLE ROW LEVEL SECURITY;
ALTER TABLE crs_competency_units FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_crs_competency_units ON crs_competency_units
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE crs_batches (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    program_id UUID NOT NULL REFERENCES crs_programs (id) ON DELETE RESTRICT,
    name VARCHAR(120) NOT NULL,
    instructor_employee_id UUID REFERENCES mod_employees (id) ON DELETE SET NULL,
    starts_on DATE NOT NULL,
    ends_on DATE NOT NULL,
    quota INTEGER NOT NULL DEFAULT 20,
    status VARCHAR(16) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('DRAFT', 'OPEN', 'RUNNING', 'COMPLETED', 'CANCELLED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE crs_batches ENABLE ROW LEVEL SECURITY;
ALTER TABLE crs_batches FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_crs_batches ON crs_batches
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE crs_enrollments (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    batch_id UUID NOT NULL REFERENCES crs_batches (id) ON DELETE CASCADE,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    enrolled_on DATE,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'COMPLETED', 'DROPPED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (batch_id, student_id)
);

ALTER TABLE crs_enrollments ENABLE ROW LEVEL SECURITY;
ALTER TABLE crs_enrollments FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_crs_enrollments ON crs_enrollments
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE crs_sessions (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    batch_id UUID NOT NULL REFERENCES crs_batches (id) ON DELETE CASCADE,
    session_no INTEGER NOT NULL,
    held_on DATE NOT NULL,
    topic VARCHAR(200) NOT NULL,
    notes TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE crs_sessions ENABLE ROW LEVEL SECURITY;
ALTER TABLE crs_sessions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_crs_sessions ON crs_sessions
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE crs_session_attendance (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    session_id UUID NOT NULL REFERENCES crs_sessions (id) ON DELETE CASCADE,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    status VARCHAR(16) NOT NULL CHECK (status IN ('PRESENT', 'LATE', 'PERMIT', 'SICK', 'ABSENT')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (session_id, student_id)
);

ALTER TABLE crs_session_attendance ENABLE ROW LEVEL SECURITY;
ALTER TABLE crs_session_attendance FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_crs_session_attendance ON crs_session_attendance
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE crs_assessments (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    enrollment_id UUID NOT NULL REFERENCES crs_enrollments (id) ON DELETE CASCADE,
    unit_id UUID NOT NULL REFERENCES crs_competency_units (id) ON DELETE CASCADE,
    score NUMERIC(5, 2) NOT NULL,
    result VARCHAR(8) NOT NULL CHECK (result IN ('K', 'BK')),
    assessed_on DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (enrollment_id, unit_id)
);

ALTER TABLE crs_assessments ENABLE ROW LEVEL SECURITY;
ALTER TABLE crs_assessments FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_crs_assessments ON crs_assessments
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE crs_certificates (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    enrollment_id UUID NOT NULL REFERENCES crs_enrollments (id) ON DELETE RESTRICT,
    certificate_number VARCHAR(80) NOT NULL,
    issued_on DATE NOT NULL,
    qr_token VARCHAR(80),
    status VARCHAR(16) NOT NULL DEFAULT 'ISSUED' CHECK (status IN ('ISSUED', 'REVOKED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, certificate_number)
);

ALTER TABLE crs_certificates ENABLE ROW LEVEL SECURITY;
ALTER TABLE crs_certificates FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_crs_certificates ON crs_certificates
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE crs_placements (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    company_name VARCHAR(200) NOT NULL,
    role_title VARCHAR(120),
    started_on DATE,
    status VARCHAR(16) NOT NULL DEFAULT 'PLACED' CHECK (status IN ('PLACED', 'ACTIVE', 'ENDED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE crs_placements ENABLE ROW LEVEL SECURITY;
ALTER TABLE crs_placements FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_crs_placements ON crs_placements
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE crs_ratings (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    batch_id UUID NOT NULL REFERENCES crs_batches (id) ON DELETE CASCADE,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    score SMALLINT NOT NULL CHECK (score BETWEEN 1 AND 5),
    comment TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (batch_id, student_id)
);

ALTER TABLE crs_ratings ENABLE ROW LEVEL SECURITY;
ALTER TABLE crs_ratings FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_crs_ratings ON crs_ratings
    USING (edutren_scope_allowed(scope_type, scope_id));
