-- Fase 4: jadwal anti-bentrok (FR-EDU-05), komponen penilaian (FR-EDU-06), dan
-- rapor multi-format. Jam disimpan sebagai menit sejak tengah malam agar bisa
-- dipakai EXCLUDE btree_gist tanpa tipe rentang waktu kustom.

CREATE EXTENSION IF NOT EXISTS btree_gist;

CREATE TABLE edu_schedules (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    period_id UUID NOT NULL REFERENCES edu_academic_periods (id) ON DELETE RESTRICT,
    study_group_id UUID NOT NULL REFERENCES edu_study_groups (id) ON DELETE CASCADE,
    subject VARCHAR(80) NOT NULL,
    employee_id UUID REFERENCES mod_employees (id) ON DELETE SET NULL,
    day_of_week SMALLINT NOT NULL CHECK (day_of_week BETWEEN 1 AND 7),
    starts_minute SMALLINT NOT NULL CHECK (starts_minute BETWEEN 0 AND 1439),
    ends_minute SMALLINT NOT NULL CHECK (ends_minute BETWEEN 1 AND 1440),
    room VARCHAR(60),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (ends_minute > starts_minute)
);

-- Anti-bentrok lintas unit: employee_id unik global, jadi satu guru tidak bisa
-- mengajar dua tempat pada hari & jam yang sama meski beda lembaga.
ALTER TABLE edu_schedules ADD CONSTRAINT ex_edu_schedule_teacher
    EXCLUDE USING gist (
        employee_id WITH =,
        day_of_week WITH =,
        int4range(starts_minute, ends_minute) WITH &&
    );

ALTER TABLE edu_schedules ADD CONSTRAINT ex_edu_schedule_group
    EXCLUDE USING gist (
        study_group_id WITH =,
        day_of_week WITH =,
        int4range(starts_minute, ends_minute) WITH &&
    );

CREATE INDEX idx_edu_schedules_scope ON edu_schedules (scope_id, period_id);

CREATE TABLE edu_schedule_substitutions (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    schedule_id UUID NOT NULL REFERENCES edu_schedules (id) ON DELETE CASCADE,
    substitute_employee_id UUID NOT NULL REFERENCES mod_employees (id) ON DELETE RESTRICT,
    substitute_date DATE NOT NULL,
    reason VARCHAR(200),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (schedule_id, substitute_date)
);

CREATE TABLE grd_components (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    study_group_id UUID NOT NULL REFERENCES edu_study_groups (id) ON DELETE CASCADE,
    subject VARCHAR(80) NOT NULL,
    name VARCHAR(80) NOT NULL,
    weight_pct SMALLINT NOT NULL DEFAULT 100 CHECK (weight_pct BETWEEN 1 AND 100),
    kktp SMALLINT NOT NULL DEFAULT 75 CHECK (kktp BETWEEN 0 AND 100),
    remedial_policy VARCHAR(20) NOT NULL DEFAULT 'HIGHEST'
        CHECK (remedial_policy IN ('HIGHEST', 'CAPPED_KKM', 'AVERAGE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (study_group_id, subject, name)
);

CREATE TABLE grd_scores (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    component_id UUID NOT NULL REFERENCES grd_components (id) ON DELETE CASCADE,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    score NUMERIC(6, 2) NOT NULL CHECK (score BETWEEN 0 AND 100),
    letter VARCHAR(4),
    narrative TEXT,
    status VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'FINAL')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (component_id, student_id)
);

CREATE TABLE grd_remedial_logs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    score_id UUID NOT NULL REFERENCES grd_scores (id) ON DELETE CASCADE,
    previous_score NUMERIC(6, 2) NOT NULL,
    new_score NUMERIC(6, 2) NOT NULL,
    note VARCHAR(200),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE rpt_templates (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(80) NOT NULL,
    format VARCHAR(30) NOT NULL CHECK (format IN (
        'ACADEMIC', 'P5_PROJECT', 'PESANTREN_TAHFIDZ', 'PAUD_NARRATIVE',
        'COURSE_PROGRESS', 'HIGHER_ED_KHS'
    )),
    layout JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, name)
);

CREATE TABLE rpt_cards (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    period_id UUID NOT NULL REFERENCES edu_academic_periods (id) ON DELETE RESTRICT,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    template_id UUID NOT NULL REFERENCES rpt_templates (id) ON DELETE RESTRICT,
    payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    status VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'PUBLISHED')),
    published_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (period_id, student_id, template_id)
);

CREATE TABLE rpt_dispensations (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    card_id UUID NOT NULL REFERENCES rpt_cards (id) ON DELETE CASCADE,
    reason VARCHAR(200) NOT NULL,
    valid_until DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (card_id)
);

DO $$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'edu_schedules',
        'edu_schedule_substitutions',
        'grd_components',
        'grd_scores',
        'grd_remedial_logs',
        'rpt_templates',
        'rpt_cards',
        'rpt_dispensations'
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