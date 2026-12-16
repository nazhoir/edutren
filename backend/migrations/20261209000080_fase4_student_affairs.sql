-- Fase 4: Kesiswaan (FR-EDU-10) — poin pelanggaran, surat peringatan,
-- ekskul, organisasi siswa, dan e-voting anonim.

CREATE TABLE saf_discipline_points (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    points SMALLINT NOT NULL CHECK (points BETWEEN 1 AND 100),
    category VARCHAR(60) NOT NULL,
    note TEXT,
    recorded_on DATE NOT NULL DEFAULT CURRENT_DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE saf_warning_letters (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    level VARCHAR(10) NOT NULL CHECK (level IN ('SP1', 'SP2', 'SP3')),
    reason TEXT NOT NULL,
    issued_on DATE NOT NULL DEFAULT CURRENT_DATE,
    signed_document_key VARCHAR(200),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE saf_extracurriculars (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(80) NOT NULL,
    coach_employee_id UUID REFERENCES mod_employees (id) ON DELETE SET NULL,
    schedule_note VARCHAR(120),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, name)
);

CREATE TABLE saf_student_orgs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(80) NOT NULL,
    org_type VARCHAR(20) NOT NULL CHECK (org_type IN ('OSIS', 'OPPM', 'BEM')),
    period_label VARCHAR(40) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, org_type, period_label)
);

CREATE TABLE saf_evote_elections (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    title VARCHAR(120) NOT NULL,
    starts_at TIMESTAMPTZ NOT NULL,
    ends_at TIMESTAMPTZ NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'DRAFT'
        CHECK (status IN ('DRAFT', 'OPEN', 'CLOSED', 'PUBLISHED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (ends_at > starts_at)
);

CREATE TABLE saf_evote_voter_roll (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    election_id UUID NOT NULL REFERENCES saf_evote_elections (id) ON DELETE CASCADE,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    has_voted BOOLEAN NOT NULL DEFAULT FALSE,
    UNIQUE (election_id, student_id)
);

-- BR-VOTE-01: kotak suara anonim, tanpa kolom identitas pemilih.
CREATE TABLE saf_evote_ballots (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    election_id UUID NOT NULL REFERENCES saf_evote_elections (id) ON DELETE CASCADE,
    candidate_ref VARCHAR(80) NOT NULL,
    cast_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_saf_points_student ON saf_discipline_points (scope_id, student_id);
CREATE INDEX idx_saf_ballots_election ON saf_evote_ballots (election_id, candidate_ref);

DO $$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'saf_discipline_points',
        'saf_warning_letters',
        'saf_extracurriculars',
        'saf_student_orgs',
        'saf_evote_elections',
        'saf_evote_voter_roll',
        'saf_evote_ballots'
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