-- Fase 4: BK kolaboratif (FR-EDU-09) — sesi/kasus dengan pemicu otomatis,
-- asesmen minat-bakat, home visit, dan panggilan wali berjenjang.

CREATE TABLE bk_sessions (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    counselor_employee_id UUID REFERENCES mod_employees (id) ON DELETE SET NULL,
    trigger_source VARCHAR(30) NOT NULL DEFAULT 'BOOKING'
        CHECK (trigger_source IN ('BOOKING', 'ATTENDANCE_ALERT', 'DISCIPLINE_ALERT', 'GRADE_DROP')),
    scheduled_at TIMESTAMPTZ,
    status VARCHAR(20) NOT NULL DEFAULT 'REQUESTED'
        CHECK (status IN ('REQUESTED', 'SCHEDULED', 'DONE', 'CANCELLED')),
    notes TEXT,
    share_with_guardian BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE bk_cases (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    severity VARCHAR(20) NOT NULL DEFAULT 'LOW' CHECK (severity IN ('LOW', 'MEDIUM', 'HIGH')),
    summary VARCHAR(200) NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'MONITORING', 'CLOSED')),
    share_with_guardian BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE bk_interest_assessments (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    instrument VARCHAR(80) NOT NULL,
    result JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE bk_home_visits (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    visited_on DATE NOT NULL,
    findings TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE bk_parent_summons (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    level VARCHAR(10) NOT NULL CHECK (level IN ('SP1', 'SP2', 'SP3', 'CALL')),
    reason TEXT NOT NULL,
    issued_on DATE NOT NULL DEFAULT CURRENT_DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_bk_sessions_student ON bk_sessions (scope_id, student_id);
CREATE INDEX idx_bk_cases_student ON bk_cases (scope_id, student_id);

DO $$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'bk_sessions',
        'bk_cases',
        'bk_interest_assessments',
        'bk_home_visits',
        'bk_parent_summons'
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