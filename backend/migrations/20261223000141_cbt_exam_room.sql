-- Answers are now kept while a student is still working, and essays get points from a teacher.
-- `is_correct` stays empty until the attempt is handed in.
ALTER TABLE m_cbt.cbt_attempt_answers
    ADD COLUMN manual_score NUMERIC(5, 2) CHECK (manual_score BETWEEN 0 AND 100),
    ADD COLUMN updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW();

-- Finding the attempts whose time has run out.
CREATE INDEX idx_cbt_attempts_running
    ON m_cbt.cbt_student_attempts (scope_id, session_id) WHERE status = 'IN_PROGRESS';
