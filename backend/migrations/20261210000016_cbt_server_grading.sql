-- WP-2.3 / T-050: CBT dinilai server.

-- T-050: jawaban peserta disimpan per soal; skor dihitung server dari answer_key.
CREATE TABLE cbt_attempt_answers (
    id UUID PRIMARY KEY,
    attempt_id UUID NOT NULL REFERENCES cbt_student_attempts (id) ON DELETE CASCADE,
    question_id UUID NOT NULL REFERENCES cbt_questions (id) ON DELETE CASCADE,
    answer JSONB NOT NULL,
    -- NULL = menunggu penilaian manual (esai atau kunci tidak dapat dinilai otomatis).
    is_correct BOOLEAN,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (attempt_id, question_id)
);

CREATE INDEX idx_cbt_answers_attempt ON cbt_attempt_answers (attempt_id);

ALTER TABLE cbt_attempt_answers ENABLE ROW LEVEL SECURITY;
ALTER TABLE cbt_attempt_answers FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_child_cbt_attempt_answers ON cbt_attempt_answers
    USING (EXISTS (SELECT 1 FROM cbt_student_attempts a
                   WHERE a.id = cbt_attempt_answers.attempt_id
                     AND postren_scope_allowed(a.scope_type, a.scope_id)));
