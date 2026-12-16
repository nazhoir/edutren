-- ACT-20: perluasan penuh modul BK (program, layanan klasikal, rujukan, anekdot, kontrak perilaku, permintaan portal).

CREATE TABLE bk_programs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(200) NOT NULL,
    kind VARCHAR(16) NOT NULL CHECK (kind IN ('TAHUNAN', 'SEMESTERAN')),
    component VARCHAR(24) NOT NULL CHECK (component IN ('LAYANAN_DASAR', 'PEMINATAN', 'RESPONSIF', 'DUKUNGAN_SISTEM')),
    field VARCHAR(16) NOT NULL CHECK (field IN ('PRIBADI', 'SOSIAL', 'BELAJAR', 'KARIR')),
    objective TEXT NOT NULL,
    target_group VARCHAR(120),
    planned_hours INTEGER,
    status VARCHAR(16) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'ACTIVE', 'DONE')),
    evaluation TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE bk_programs ENABLE ROW LEVEL SECURITY;
ALTER TABLE bk_programs FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_bk_programs ON bk_programs
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE bk_classical_services (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    program_id UUID REFERENCES bk_programs (id) ON DELETE SET NULL,
    study_group_id UUID NOT NULL REFERENCES edu_study_groups (id) ON DELETE RESTRICT,
    held_on DATE NOT NULL,
    topic VARCHAR(200) NOT NULL,
    method VARCHAR(20) NOT NULL CHECK (method IN ('CERAMAH', 'DISKUSI', 'PERMAINAN', 'SIMULASI', 'STUDI_KASUS')),
    counselor_employee_id UUID REFERENCES mod_employees (id) ON DELETE SET NULL,
    evaluation_process TEXT,
    evaluation_result TEXT,
    status VARCHAR(16) NOT NULL DEFAULT 'PLANNED' CHECK (status IN ('PLANNED', 'DONE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE bk_classical_services ENABLE ROW LEVEL SECURITY;
ALTER TABLE bk_classical_services FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_bk_classical_services ON bk_classical_services
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE bk_referrals (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE RESTRICT,
    kind VARCHAR(20) NOT NULL CHECK (kind IN ('PSIKOLOG', 'PSIKIATER', 'PUSKESMAS', 'KEPOLISIAN', 'UPTD_PPA', 'WALI_KELAS', 'ORANG_TUA')),
    referred_to VARCHAR(200) NOT NULL,
    reason TEXT NOT NULL,
    referred_on DATE NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'IN_PROGRESS', 'CLOSED')),
    outcome TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE bk_referrals ENABLE ROW LEVEL SECURITY;
ALTER TABLE bk_referrals FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_bk_referrals ON bk_referrals
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE bk_anecdotal_notes (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE RESTRICT,
    observed_on DATE NOT NULL,
    situation TEXT NOT NULL,
    behavior TEXT NOT NULL,
    observer_employee_id UUID REFERENCES mod_employees (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE bk_anecdotal_notes ENABLE ROW LEVEL SECURITY;
ALTER TABLE bk_anecdotal_notes FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_bk_anecdotal_notes ON bk_anecdotal_notes
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE bk_behavior_contracts (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE RESTRICT,
    agreed_on DATE NOT NULL,
    commitments TEXT NOT NULL,
    review_on DATE,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'FULFILLED', 'BROKEN')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE bk_behavior_contracts ENABLE ROW LEVEL SECURITY;
ALTER TABLE bk_behavior_contracts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_bk_behavior_contracts ON bk_behavior_contracts
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE bk_requests (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE RESTRICT,
    requested_by VARCHAR(16) NOT NULL CHECK (requested_by IN ('SISWA', 'WALI', 'GURU')),
    topic VARCHAR(24) NOT NULL CHECK (topic IN ('BELAJAR', 'PRIBADI', 'SOSIAL', 'KARIR', 'PERUNDUNGAN', 'LAINNYA')),
    description TEXT NOT NULL,
    preferred_on DATE,
    status VARCHAR(16) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'SCHEDULED', 'DONE', 'CANCELLED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE bk_requests ENABLE ROW LEVEL SECURITY;
ALTER TABLE bk_requests FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_bk_requests ON bk_requests
    USING (postren_scope_allowed(scope_type, scope_id));

ALTER TABLE bk_sessions
    ADD COLUMN IF NOT EXISTS kind VARCHAR(24),
    ADD COLUMN IF NOT EXISTS field VARCHAR(16),
    ADD COLUMN IF NOT EXISTS topic VARCHAR(200),
    ADD COLUMN IF NOT EXISTS case_id UUID REFERENCES bk_cases (id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS follow_up TEXT;

ALTER TABLE bk_interest_assessments
    ADD COLUMN IF NOT EXISTS assessed_on DATE,
    ADD COLUMN IF NOT EXISTS summary TEXT,
    ADD COLUMN IF NOT EXISTS status VARCHAR(16) DEFAULT 'ANALYZED';
