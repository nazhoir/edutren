-- T-213/T-216: log operasi lifecycle modul, grup/paket modul, dan grup terpasang
-- per ruang kerja. Status modul per ruang kerja tetap `core_workspace_modules`;
-- tabel operasi hanya mencatat riwayat agar dapat dipratinjau, diulang, dan diaudit.

CREATE TABLE core_module_operations (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    module_id VARCHAR(60),
    action VARCHAR(20) NOT NULL CHECK (action IN ('INSTALL', 'DISABLE', 'INSTALL_GROUP', 'DISABLE_GROUP')),
    status VARCHAR(20) NOT NULL CHECK (status IN ('RUNNING', 'SUCCEEDED', 'FAILED')),
    steps JSONB NOT NULL DEFAULT '[]'::jsonb,
    skipped JSONB NOT NULL DEFAULT '[]'::jsonb,
    error TEXT,
    actor_user_id UUID REFERENCES core_users(id),
    started_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    finished_at TIMESTAMPTZ
);

CREATE INDEX idx_module_operations_scope
    ON core_module_operations (scope_type, scope_id, started_at DESC);

ALTER TABLE core_module_operations ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_module_operations FORCE ROW LEVEL SECURITY;
DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies
        WHERE schemaname = 'public'
          AND tablename = 'core_module_operations'
          AND policyname = 'tenant_isolation_core_module_operations'
    ) THEN
        CREATE POLICY tenant_isolation_core_module_operations
            ON core_module_operations
            USING (edutren_scope_allowed(scope_type, scope_id))
            WITH CHECK (edutren_scope_allowed(scope_type, scope_id));
    END IF;
END $$;

CREATE TABLE core_module_groups (
    code VARCHAR(40) PRIMARY KEY,
    label VARCHAR(80) NOT NULL,
    -- `BUNDLE` = paket pasang/copot bersama; `SUITE` = kelompok runtime satu menu.
    kind VARCHAR(10) NOT NULL DEFAULT 'BUNDLE' CHECK (kind IN ('BUNDLE', 'SUITE')),
    category VARCHAR(20) NOT NULL
        CHECK (category IN ('FORMAL', 'PESANTREN', 'DINIYAH', 'NON_FORMAL', 'HIGHER_ED')),
    sort SMALLINT NOT NULL DEFAULT 0
);

CREATE TABLE core_module_group_members (
    group_code VARCHAR(40) NOT NULL REFERENCES core_module_groups(code) ON DELETE CASCADE,
    module_id VARCHAR(60) NOT NULL,
    required BOOLEAN NOT NULL DEFAULT TRUE,
    sort SMALLINT NOT NULL DEFAULT 0,
    PRIMARY KEY (group_code, module_id)
);

-- Paket saran awal (T-282) kini menjadi data grup (T-216).
INSERT INTO core_module_groups (code, label, category, sort) VALUES
    ('formal', 'Sekolah Formal', 'FORMAL', 10),
    ('pesantren', 'Pesantren / Diniyah', 'PESANTREN', 20),
    ('non_formal', 'Kursus / PKBM', 'NON_FORMAL', 30),
    ('higher_ed', 'Perguruan Tinggi / Akademi', 'HIGHER_ED', 40);

INSERT INTO core_module_group_members (group_code, module_id, required, sort) VALUES
    ('formal', 'students', TRUE, 10),
    ('formal', 'employees', TRUE, 20),
    ('formal', 'academic', TRUE, 30),
    ('formal', 'attendance', FALSE, 40),
    ('formal', 'invoicing', TRUE, 50),
    ('formal', 'approvals', TRUE, 60),
    ('formal', 'library', FALSE, 70),
    ('pesantren', 'students', TRUE, 10),
    ('pesantren', 'employees', TRUE, 20),
    ('pesantren', 'academic', TRUE, 30),
    ('pesantren', 'attendance', FALSE, 40),
    ('pesantren', 'boarding', FALSE, 50),
    ('pesantren', 'counseling', FALSE, 60),
    ('pesantren', 'invoicing', TRUE, 70),
    ('pesantren', 'approvals', TRUE, 80),
    ('non_formal', 'students', TRUE, 10),
    ('non_formal', 'courses', FALSE, 20),
    ('non_formal', 'employees', TRUE, 30),
    ('non_formal', 'invoicing', TRUE, 40),
    ('non_formal', 'approvals', TRUE, 50),
    ('higher_ed', 'students', TRUE, 10),
    ('higher_ed', 'employees', TRUE, 20),
    ('higher_ed', 'academic', TRUE, 30),
    ('higher_ed', 'student_affairs', FALSE, 40),
    ('higher_ed', 'pddikti_connector', FALSE, 50),
    ('higher_ed', 'repository', FALSE, 60),
    ('higher_ed', 'quality_assurance', FALSE, 70),
    ('higher_ed', 'lppm_activities', FALSE, 80),
    ('higher_ed', 'invoicing', TRUE, 90),
    ('higher_ed', 'approvals', TRUE, 100),
    ('higher_ed', 'library', FALSE, 110);

CREATE TABLE core_workspace_groups (
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    group_code VARCHAR(40) NOT NULL REFERENCES core_module_groups(code),
    installed_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (scope_type, scope_id, group_code)
);

ALTER TABLE core_workspace_groups ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_workspace_groups FORCE ROW LEVEL SECURITY;
DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies
        WHERE schemaname = 'public'
          AND tablename = 'core_workspace_groups'
          AND policyname = 'tenant_isolation_core_workspace_groups'
    ) THEN
        CREATE POLICY tenant_isolation_core_workspace_groups
            ON core_workspace_groups
            USING (edutren_scope_allowed(scope_type, scope_id))
            WITH CHECK (edutren_scope_allowed(scope_type, scope_id));
    END IF;
END $$;
