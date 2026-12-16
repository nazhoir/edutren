-- Fase 4: LMS ruang kelas harian (FR-EDU-07). Satu course per rombel+mapel,
-- dengan materi, tugas, kuis, dan pengumuman yang menempel pada course.

CREATE TABLE lms_courses (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    study_group_id UUID NOT NULL REFERENCES edu_study_groups (id) ON DELETE CASCADE,
    subject VARCHAR(80) NOT NULL,
    title VARCHAR(120) NOT NULL,
    description TEXT,
    status VARCHAR(20) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('DRAFT', 'ACTIVE', 'ARCHIVED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, study_group_id, subject)
);

CREATE TABLE lms_enrollments (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    course_id UUID NOT NULL REFERENCES lms_courses (id) ON DELETE CASCADE,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    enrolled_on DATE NOT NULL DEFAULT CURRENT_DATE,
    UNIQUE (course_id, student_id)
);

CREATE TABLE lms_class_announcements (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    course_id UUID NOT NULL REFERENCES lms_courses (id) ON DELETE CASCADE,
    title VARCHAR(120) NOT NULL,
    body TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE lms_lessons (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    course_id UUID NOT NULL REFERENCES lms_courses (id) ON DELETE CASCADE,
    teaching_module_id UUID,
    title VARCHAR(120) NOT NULL,
    content JSONB NOT NULL DEFAULT '{}'::jsonb,
    position SMALLINT NOT NULL DEFAULT 0,
    published_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE lms_assignments (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    course_id UUID NOT NULL REFERENCES lms_courses (id) ON DELETE CASCADE,
    title VARCHAR(120) NOT NULL,
    instructions TEXT,
    due_at TIMESTAMPTZ,
    max_score SMALLINT NOT NULL DEFAULT 100 CHECK (max_score BETWEEN 1 AND 1000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE lms_quizzes (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    course_id UUID NOT NULL REFERENCES lms_courses (id) ON DELETE CASCADE,
    title VARCHAR(120) NOT NULL,
    quiz_type VARCHAR(20) NOT NULL DEFAULT 'QUIZ' CHECK (quiz_type IN ('QUIZ', 'REMEDIAL')),
    kktp SMALLINT NOT NULL DEFAULT 75 CHECK (kktp BETWEEN 0 AND 100),
    question_count SMALLINT NOT NULL DEFAULT 0 CHECK (question_count >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_lms_courses_group ON lms_courses (scope_id, study_group_id);
CREATE INDEX idx_lms_lessons_course ON lms_lessons (course_id, position);
CREATE INDEX idx_lms_enrollments_student ON lms_enrollments (student_id);

DO $$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'lms_courses',
        'lms_enrollments',
        'lms_class_announcements',
        'lms_lessons',
        'lms_assignments',
        'lms_quizzes'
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