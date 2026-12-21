-- Modul Kurikulum OBE: capaian pembelajaran lulusan (CPL), pemetaan ke mata
-- kuliah, dan ketercapaian per periode. Prodi dan mata kuliah dirujuk dengan
-- kodenya (rujukan lunak) agar tidak ada foreign key lintas modul.

CREATE SCHEMA IF NOT EXISTS m_obe;

-- Capaian Pembelajaran Lulusan (CPL).
CREATE TABLE m_obe.obe_outcomes (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    program_code VARCHAR(40) NOT NULL,
    code VARCHAR(20) NOT NULL,
    description TEXT NOT NULL,
    domain VARCHAR(16) NOT NULL DEFAULT 'KNOWLEDGE' CHECK (domain IN ('ATTITUDE', 'KNOWLEDGE', 'GENERAL_SKILL', 'SPECIFIC_SKILL')),
    target_percent INTEGER NOT NULL DEFAULT 70 CHECK (target_percent BETWEEN 0 AND 100),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id, program_code, code)
);

ALTER TABLE m_obe.obe_outcomes ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_obe.obe_outcomes FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_obe_outcomes ON m_obe.obe_outcomes
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_obe_outcomes_scope ON m_obe.obe_outcomes (scope_type, scope_id, created_at DESC, id DESC);

-- Pemetaan CPL ke mata kuliah dengan bobot.
CREATE TABLE m_obe.obe_course_maps (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    outcome_id UUID NOT NULL REFERENCES m_obe.obe_outcomes(id) ON DELETE CASCADE,
    course_code VARCHAR(40) NOT NULL,
    contribution_percent INTEGER NOT NULL CHECK (contribution_percent BETWEEN 1 AND 100),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (outcome_id, course_code)
);

ALTER TABLE m_obe.obe_course_maps ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_obe.obe_course_maps FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_obe_course_maps ON m_obe.obe_course_maps
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_obe_course_maps_scope ON m_obe.obe_course_maps (scope_type, scope_id, created_at DESC, id DESC);

-- Ketercapaian CPL per periode.
CREATE TABLE m_obe.obe_attainments (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    outcome_id UUID NOT NULL REFERENCES m_obe.obe_outcomes(id) ON DELETE CASCADE,
    period_label VARCHAR(40) NOT NULL,
    attained_percent INTEGER NOT NULL CHECK (attained_percent BETWEEN 0 AND 100),
    note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (outcome_id, period_label)
);

ALTER TABLE m_obe.obe_attainments ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_obe.obe_attainments FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_obe_attainments ON m_obe.obe_attainments
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_obe_attainments_scope ON m_obe.obe_attainments (scope_type, scope_id, created_at DESC, id DESC);


-- Hak pakai skema setara skema modul lain (migrasi 000080/000082).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_obe TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_obe TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_obe TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_obe
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_obe
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_obe TO edutren_migrator;
    END IF;
END $$;
