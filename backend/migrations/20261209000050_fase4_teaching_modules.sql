-- Fase 4: modul ajar (FR-EDU-07) dengan alur DRAFT -> SUBMITTED -> APPROVED ->
-- PUBLISHED; publikasi menyalin isi ke lms_lessons agar kelas langsung terisi.

CREATE TABLE cur_teaching_modules (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    schedule_id UUID REFERENCES edu_schedules (id) ON DELETE SET NULL,
    study_group_id UUID NOT NULL REFERENCES edu_study_groups (id) ON DELETE CASCADE,
    subject VARCHAR(80) NOT NULL,
    title VARCHAR(120) NOT NULL,
    content JSONB NOT NULL DEFAULT '{}'::jsonb,
    status VARCHAR(20) NOT NULL DEFAULT 'DRAFT'
        CHECK (status IN ('DRAFT', 'SUBMITTED', 'APPROVED', 'PUBLISHED')),
    published_lesson_id UUID,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_cur_teaching_modules_group ON cur_teaching_modules (scope_id, study_group_id);

ALTER TABLE cur_teaching_modules ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_cur_teaching_modules ON cur_teaching_modules
    USING (postren_scope_allowed(scope_type, scope_id));