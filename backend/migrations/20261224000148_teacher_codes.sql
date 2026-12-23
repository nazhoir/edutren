-- Short codes that stand for teachers on a printed timetable, next to the subject codes.
-- {employee_id: code}; the application keeps them unique within the workspace.
ALTER TABLE m_academic.edu_timetable_settings
    ADD COLUMN teacher_codes JSONB NOT NULL DEFAULT '{}'::jsonb
        CHECK (jsonb_typeof(teacher_codes) = 'object');
