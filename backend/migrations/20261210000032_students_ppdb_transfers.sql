-- ACT-12: perluasan mod_students, PPDB online (ppdb_waves, ppdb_applications), dan mutasi lintas lembaga (stu_transfers).

ALTER TABLE mod_students
    ADD COLUMN IF NOT EXISTS nisn VARCHAR(20),
    ADD COLUMN IF NOT EXISTS nis VARCHAR(30),
    ADD COLUMN IF NOT EXISTS gender CHAR(1) CHECK (gender IS NULL OR gender IN ('L', 'P')),
    ADD COLUMN IF NOT EXISTS birth_place VARCHAR(100),
    ADD COLUMN IF NOT EXISTS religion VARCHAR(20),
    ADD COLUMN IF NOT EXISTS address TEXT,
    ADD COLUMN IF NOT EXISTS study_group_id UUID REFERENCES edu_study_groups (id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS enrolled_on DATE,
    ADD COLUMN IF NOT EXISTS enrollment_verified_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS enrollment_verified_by UUID REFERENCES core_users (id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS boarding_status VARCHAR(20),
    ADD COLUMN IF NOT EXISTS study_program_id UUID,
    ADD COLUMN IF NOT EXISTS entry_year INTEGER,
    ADD COLUMN IF NOT EXISTS advisor_employee_id UUID REFERENCES mod_employees (id) ON DELETE SET NULL;

CREATE TABLE ppdb_waves (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(120) NOT NULL,
    track VARCHAR(20) NOT NULL CHECK (track IN ('DOMISILI', 'PRESTASI', 'AFIRMASI', 'MUTASI', 'REGULER')),
    opens_on DATE NOT NULL,
    closes_on DATE NOT NULL,
    quota INTEGER NOT NULL CHECK (quota >= 0),
    form_fee_minor BIGINT NOT NULL DEFAULT 0 CHECK (form_fee_minor >= 0),
    status VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'OPEN', 'CLOSED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (closes_on >= opens_on)
);

ALTER TABLE ppdb_waves ENABLE ROW LEVEL SECURITY;
ALTER TABLE ppdb_waves FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_ppdb_waves ON ppdb_waves
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE ppdb_applications (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    wave_id UUID NOT NULL REFERENCES ppdb_waves (id) ON DELETE RESTRICT,
    registration_number VARCHAR(40) NOT NULL,
    nik VARCHAR(20) NOT NULL,
    full_name VARCHAR(200) NOT NULL,
    birth_date DATE NOT NULL,
    gender CHAR(1) CHECK (gender IS NULL OR gender IN ('L', 'P')),
    origin_school VARCHAR(200),
    guardian_name VARCHAR(200),
    guardian_phone VARCHAR(30),
    study_program_id UUID,
    test_score NUMERIC(6, 2),
    status VARCHAR(20) NOT NULL DEFAULT 'SUBMITTED' CHECK (status IN (
        'SUBMITTED', 'VERIFIED', 'TESTED', 'ACCEPTED', 'REJECTED', 'ENROLLED'
    )),
    note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, registration_number)
);

ALTER TABLE ppdb_applications ENABLE ROW LEVEL SECURITY;
ALTER TABLE ppdb_applications FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_ppdb_applications ON ppdb_applications
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE stu_transfers (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    transfer_number VARCHAR(50),
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE RESTRICT,
    kind VARCHAR(16) NOT NULL CHECK (kind IN ('INTERNAL', 'OUT', 'IN')),
    from_unit_id UUID REFERENCES core_institutions (id) ON DELETE SET NULL,
    to_unit_id UUID REFERENCES core_institutions (id) ON DELETE SET NULL,
    to_group_id UUID REFERENCES edu_study_groups (id) ON DELETE SET NULL,
    school_name VARCHAR(200),
    reason TEXT NOT NULL,
    effective_on DATE,
    new_member_number VARCHAR(40),
    document_key TEXT,
    status VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN (
        'DRAFT', 'SUBMITTED', 'APPROVED', 'RECEIVED', 'DONE', 'REJECTED', 'CANCELLED'
    )),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE stu_transfers ENABLE ROW LEVEL SECURITY;
ALTER TABLE stu_transfers FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_stu_transfers ON stu_transfers
    USING (postren_scope_allowed(scope_type, scope_id));
