-- Fase 4: CBT bank soal lintas unit, sesi ujian ONLINE/LAN_SYNC, percobaan siswa,
-- log anti-curang, dan berita acara pengawas (FR-EDU-08).

CREATE TABLE cbt_question_banks (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(80) NOT NULL,
    subject VARCHAR(80) NOT NULL,
    shared_with_foundation BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, name)
);

CREATE TABLE cbt_questions (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    bank_id UUID NOT NULL REFERENCES cbt_question_banks (id) ON DELETE CASCADE,
    question_type VARCHAR(30) NOT NULL CHECK (question_type IN (
        'SINGLE_CHOICE', 'MULTIPLE_CHOICE', 'MATCHING', 'SHORT_ANSWER', 'ESSAY'
    )),
    prompt TEXT NOT NULL,
    options JSONB NOT NULL DEFAULT '[]'::jsonb,
    answer_key JSONB NOT NULL DEFAULT '{}'::jsonb,
    media_key VARCHAR(200),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE cbt_exams (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    bank_id UUID NOT NULL REFERENCES cbt_question_banks (id) ON DELETE RESTRICT,
    title VARCHAR(120) NOT NULL,
    starts_at TIMESTAMPTZ NOT NULL,
    ends_at TIMESTAMPTZ NOT NULL,
    duration_minutes SMALLINT NOT NULL CHECK (duration_minutes BETWEEN 1 AND 600),
    mode VARCHAR(20) NOT NULL DEFAULT 'ONLINE' CHECK (mode IN ('ONLINE', 'LAN_SYNC')),
    token VARCHAR(12) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (ends_at > starts_at)
);

CREATE TABLE cbt_exam_sessions (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    exam_id UUID NOT NULL REFERENCES cbt_exams (id) ON DELETE CASCADE,
    study_group_id UUID NOT NULL REFERENCES edu_study_groups (id) ON DELETE CASCADE,
    room VARCHAR(60),
    mode VARCHAR(20) NOT NULL DEFAULT 'ONLINE' CHECK (mode IN ('ONLINE', 'LAN_SYNC')),
    status VARCHAR(20) NOT NULL DEFAULT 'SCHEDULED' CHECK (status IN ('SCHEDULED', 'OPEN', 'CLOSED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (exam_id, study_group_id)
);

CREATE TABLE cbt_student_attempts (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    session_id UUID NOT NULL REFERENCES cbt_exam_sessions (id) ON DELETE CASCADE,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    started_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    submitted_at TIMESTAMPTZ,
    score NUMERIC(6, 2) CHECK (score BETWEEN 0 AND 100),
    status VARCHAR(20) NOT NULL DEFAULT 'IN_PROGRESS'
        CHECK (status IN ('IN_PROGRESS', 'SUBMITTED', 'GRADED')),
    UNIQUE (session_id, student_id)
);

CREATE TABLE cbt_anti_cheat_events (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    attempt_id UUID NOT NULL REFERENCES cbt_student_attempts (id) ON DELETE CASCADE,
    event_type VARCHAR(40) NOT NULL,
    detail VARCHAR(200),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE cbt_proctor_reports (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    session_id UUID NOT NULL REFERENCES cbt_exam_sessions (id) ON DELETE CASCADE,
    notes TEXT NOT NULL,
    signed_document_key VARCHAR(200),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (session_id)
);

CREATE INDEX idx_cbt_questions_bank ON cbt_questions (bank_id);
CREATE INDEX idx_cbt_exams_bank ON cbt_exams (bank_id);
CREATE INDEX idx_cbt_events_attempt ON cbt_anti_cheat_events (attempt_id);

DO $$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'cbt_question_banks',
        'cbt_questions',
        'cbt_exams',
        'cbt_exam_sessions',
        'cbt_student_attempts',
        'cbt_anti_cheat_events',
        'cbt_proctor_reports'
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