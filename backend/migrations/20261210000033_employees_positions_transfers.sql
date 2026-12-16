-- ACT-13: perluasan mod_employees, jabatan (hr_positions), penugasan jabatan, dan mutasi/rangkap GTK.

ALTER TABLE mod_employees
    ADD COLUMN IF NOT EXISTS nip VARCHAR(30),
    ADD COLUMN IF NOT EXISTS nuptk VARCHAR(30),
    ADD COLUMN IF NOT EXISTS employment_type VARCHAR(20),
    ADD COLUMN IF NOT EXISTS phone VARCHAR(30),
    ADD COLUMN IF NOT EXISTS email VARCHAR(160),
    ADD COLUMN IF NOT EXISTS member_number VARCHAR(40),
    ADD COLUMN IF NOT EXISTS nidn VARCHAR(30),
    ADD COLUMN IF NOT EXISTS functional_position VARCHAR(80);

CREATE TABLE hr_positions (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(120) NOT NULL,
    kind VARCHAR(24) NOT NULL CHECK (kind IN ('STRUKTURAL', 'FUNGSIONAL', 'TUGAS_TAMBAHAN')),
    level VARCHAR(16) NOT NULL DEFAULT 'LEMBAGA' CHECK (level IN ('YAYASAN', 'LEMBAGA')),
    equivalent_hours INTEGER NOT NULL DEFAULT 0,
    description TEXT,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE hr_positions ENABLE ROW LEVEL SECURITY;
ALTER TABLE hr_positions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_hr_positions ON hr_positions
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE hr_position_assignments (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    employee_id UUID NOT NULL REFERENCES mod_employees (id) ON DELETE CASCADE,
    position_id UUID NOT NULL REFERENCES hr_positions (id) ON DELETE RESTRICT,
    sk_number VARCHAR(80),
    starts_on DATE NOT NULL,
    ends_on DATE,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('PLANNED', 'ACTIVE', 'ENDED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE hr_position_assignments ENABLE ROW LEVEL SECURITY;
ALTER TABLE hr_position_assignments FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_hr_position_assignments ON hr_position_assignments
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE hr_transfers (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    employee_id UUID NOT NULL REFERENCES mod_employees (id) ON DELETE RESTRICT,
    kind VARCHAR(20) NOT NULL CHECK (kind IN ('MUTASI', 'TUGAS_TAMBAHAN')),
    from_unit_id UUID REFERENCES core_institutions (id) ON DELETE SET NULL,
    to_unit_id UUID REFERENCES core_institutions (id) ON DELETE SET NULL,
    position_label VARCHAR(120) NOT NULL,
    sk_number VARCHAR(80),
    effective_on DATE NOT NULL,
    reason TEXT,
    status VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN (
        'DRAFT', 'SUBMITTED', 'APPROVED', 'DONE', 'REJECTED'
    )),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE hr_transfers ENABLE ROW LEVEL SECURITY;
ALTER TABLE hr_transfers FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_hr_transfers ON hr_transfers
    USING (postren_scope_allowed(scope_type, scope_id));
