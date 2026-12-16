-- Fase 4 (FR-EDU-04): struktur akademik. Satu workspace dapat menjalankan banyak
-- tingkat, peminatan, dan rombel per periode; moving class memakai group_type.

CREATE TABLE edu_academic_periods (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(60) NOT NULL,
    starts_on DATE NOT NULL,
    ends_on DATE NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (ends_on > starts_on),
    UNIQUE (scope_id, name)
);

-- Hanya satu periode aktif per workspace; dipakai untuk menebak konteks rombel/rapor.
CREATE UNIQUE INDEX uq_edu_academic_period_active
    ON edu_academic_periods (scope_id) WHERE is_active;

CREATE TABLE edu_grade_levels (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(40) NOT NULL,
    sequence INTEGER NOT NULL DEFAULT 0 CHECK (sequence >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, name)
);

CREATE TABLE edu_specializations (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    code VARCHAR(20) NOT NULL,
    name VARCHAR(60) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, code)
);

CREATE TABLE edu_study_groups (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    period_id UUID NOT NULL REFERENCES edu_academic_periods (id) ON DELETE RESTRICT,
    grade_level_id UUID NOT NULL REFERENCES edu_grade_levels (id) ON DELETE RESTRICT,
    name VARCHAR(40) NOT NULL,
    group_type VARCHAR(30) NOT NULL
        CHECK (group_type IN ('PRIMARY_HOMEROOM', 'ELECTIVE_MOVING_CLASS')),
    specialization_id UUID REFERENCES edu_specializations (id) ON DELETE SET NULL,
    homeroom_employee_id UUID REFERENCES mod_employees (id) ON DELETE SET NULL,
    quota INTEGER NOT NULL DEFAULT 32 CHECK (quota BETWEEN 1 AND 200),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (period_id, name)
);

CREATE TABLE edu_study_group_memberships (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    study_group_id UUID NOT NULL REFERENCES edu_study_groups (id) ON DELETE CASCADE,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    -- Diisi hanya untuk rombel PRIMARY_HOMEROOM; index parsial di bawah menegakkan
    -- satu rombel induk per siswa per periode tanpa bergantung pada kode aplikasi.
    primary_period_id UUID REFERENCES edu_academic_periods (id) ON DELETE CASCADE,
    joined_on DATE NOT NULL DEFAULT CURRENT_DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (study_group_id, student_id)
);

CREATE UNIQUE INDEX uq_edu_study_group_primary
    ON edu_study_group_memberships (student_id, primary_period_id)
    WHERE primary_period_id IS NOT NULL;

CREATE INDEX idx_edu_study_groups_period ON edu_study_groups (scope_id, period_id);
CREATE INDEX idx_edu_memberships_group ON edu_study_group_memberships (study_group_id);
CREATE INDEX idx_edu_memberships_student ON edu_study_group_memberships (student_id);

DO $$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'edu_academic_periods',
        'edu_grade_levels',
        'edu_specializations',
        'edu_study_groups',
        'edu_study_group_memberships'
    ]
    LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', table_name);
        EXECUTE format(
            'CREATE POLICY tenant_isolation_%I ON %I USING (edutren_scope_allowed(scope_type, scope_id))',
            table_name,
            table_name
        );
    END LOOP;
END $$;