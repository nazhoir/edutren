-- Fase 4: mesin kurikulum multi-framework (FR-EDU-04). Rombel menunjuk kurikulum
-- yang dipakai sehingga satu lembaga dapat menjalankan beberapa kurikulum sekaligus.

CREATE TABLE cur_curricula (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    framework_type VARCHAR(30) NOT NULL CHECK (framework_type IN (
        'MERDEKA', 'PAUD', 'K13', 'PESANTREN_KMI', 'PESANTREN_SALAF',
        'SKKNI_COURSE', 'OBE_HIGHER_ED', 'CUSTOM'
    )),
    name VARCHAR(80) NOT NULL,
    grading_scale_config JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, name)
);

CREATE INDEX idx_cur_curricula_scope ON cur_curricula (scope_id);

ALTER TABLE edu_study_groups
    ADD COLUMN curriculum_id UUID REFERENCES cur_curricula (id) ON DELETE SET NULL;
CREATE INDEX idx_edu_study_groups_curriculum ON edu_study_groups (curriculum_id);

ALTER TABLE cur_curricula ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_cur_curricula ON cur_curricula
    USING (postren_scope_allowed(scope_type, scope_id));