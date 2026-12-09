-- Fase 4/5: mode SIAKAD Perguruan Tinggi & Ma'had Aly pada modul Akademik —
-- fakultas/prodi/peminatan, KRS, BAP, konversi MBKM/RPL, tugas akhir, yudisium,
-- dan KKN (posko + log harian GPS).

CREATE TABLE pt_faculties (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(160) NOT NULL,
    code VARCHAR(20) NOT NULL,
    dean_employee_id UUID,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, code)
);

CREATE TABLE pt_study_programs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    faculty_id UUID NOT NULL REFERENCES pt_faculties (id) ON DELETE CASCADE,
    name VARCHAR(160) NOT NULL,
    code VARCHAR(20) NOT NULL,
    level VARCHAR(20) NOT NULL
        CHECK (level IN ('D3', 'D4', 'S1', 'PROFESI', 'S2', 'S3', 'MAHAD_ALY')),
    accreditation VARCHAR(30),
    head_employee_id UUID,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, code)
);

CREATE TABLE pt_concentrations (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    study_program_id UUID NOT NULL REFERENCES pt_study_programs (id) ON DELETE CASCADE,
    name VARCHAR(160) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (study_program_id, name)
);

CREATE TABLE pt_krs_entries (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL,
    study_program_id UUID NOT NULL REFERENCES pt_study_programs (id) ON DELETE CASCADE,
    period_id UUID NOT NULL REFERENCES edu_academic_periods (id) ON DELETE CASCADE,
    semester SMALLINT NOT NULL CHECK (semester BETWEEN 1 AND 14),
    total_sks SMALLINT NOT NULL CHECK (total_sks BETWEEN 1 AND 30),
    status VARCHAR(20) NOT NULL DEFAULT 'DRAFT'
        CHECK (status IN ('DRAFT', 'SUBMITTED', 'APPROVED', 'REJECTED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (student_id, period_id)
);

CREATE TABLE pt_bap_logs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    schedule_id UUID NOT NULL REFERENCES edu_schedules (id) ON DELETE CASCADE,
    held_on DATE NOT NULL,
    topic VARCHAR(300) NOT NULL,
    attendance_summary JSONB NOT NULL DEFAULT '{}'::jsonb,
    signed_document_key VARCHAR(300),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (schedule_id, held_on)
);

CREATE TABLE pt_mbkm_rpl_conversions (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL,
    activity VARCHAR(200) NOT NULL,
    sks SMALLINT NOT NULL CHECK (sks BETWEEN 1 AND 30),
    evidence_key VARCHAR(300),
    status VARCHAR(20) NOT NULL DEFAULT 'PROPOSED'
        CHECK (status IN ('PROPOSED', 'APPROVED', 'REJECTED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE pt_theses (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL,
    study_program_id UUID NOT NULL REFERENCES pt_study_programs (id) ON DELETE CASCADE,
    title VARCHAR(300) NOT NULL,
    advisor_employee_id UUID,
    stage VARCHAR(20) NOT NULL DEFAULT 'PROPOSAL'
        CHECK (stage IN ('PROPOSAL', 'SEMINAR', 'DEFENSE', 'REVISION', 'GRADUATED')),
    decided_on DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (student_id)
);

CREATE TABLE pt_yudisium_graduations (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL,
    thesis_id UUID REFERENCES pt_theses (id) ON DELETE SET NULL,
    gpa NUMERIC(4, 2) NOT NULL CHECK (gpa BETWEEN 0 AND 4),
    graduated_on DATE NOT NULL,
    ijazah_no VARCHAR(80),
    skpi JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (student_id)
);

CREATE TABLE pt_kkn_batches (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(160) NOT NULL,
    starts_on DATE NOT NULL,
    ends_on DATE NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (ends_on >= starts_on)
);

CREATE TABLE pt_kkn_groups (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    batch_id UUID NOT NULL REFERENCES pt_kkn_batches (id) ON DELETE CASCADE,
    village VARCHAR(160) NOT NULL,
    dpl_employee_id UUID,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (batch_id, village)
);

CREATE TABLE pt_kkn_daily_logs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    group_id UUID NOT NULL REFERENCES pt_kkn_groups (id) ON DELETE CASCADE,
    log_date DATE NOT NULL,
    activity TEXT NOT NULL,
    photo_key VARCHAR(300),
    latitude NUMERIC(9, 6) CHECK (latitude BETWEEN -90 AND 90),
    longitude NUMERIC(9, 6) CHECK (longitude BETWEEN -180 AND 180),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (group_id, log_date)
);

CREATE INDEX idx_pt_krs_student ON pt_krs_entries (student_id, period_id);
CREATE INDEX idx_pt_kkn_logs_group ON pt_kkn_daily_logs (group_id, log_date);

DO $$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'pt_faculties',
        'pt_study_programs',
        'pt_concentrations',
        'pt_krs_entries',
        'pt_bap_logs',
        'pt_mbkm_rpl_conversions',
        'pt_theses',
        'pt_yudisium_graduations',
        'pt_kkn_batches',
        'pt_kkn_groups',
        'pt_kkn_daily_logs'
    ]
    LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', table_name);
        EXECUTE format(
            'CREATE POLICY tenant_isolation_%I ON %I USING (postren_scope_allowed(scope_type, scope_id))',
            table_name,
            table_name
        );
    END LOOP;
END $$;