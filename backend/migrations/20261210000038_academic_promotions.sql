-- ACT-18: kenaikan kelas dan kelulusan (batch + item keputusan per siswa).

CREATE TABLE edu_promotion_batches (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(160) NOT NULL,
    kind VARCHAR(16) NOT NULL CHECK (kind IN ('KENAIKAN', 'KELULUSAN')),
    period_from_id UUID NOT NULL REFERENCES edu_academic_periods (id) ON DELETE RESTRICT,
    academic_year_to VARCHAR(40) NOT NULL,
    meeting_on DATE,
    minutes_number VARCHAR(80),
    decided_by VARCHAR(160),
    status VARCHAR(16) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'SUBMITTED', 'APPROVED', 'APPLIED', 'REJECTED')),
    note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE edu_promotion_batches ENABLE ROW LEVEL SECURITY;
ALTER TABLE edu_promotion_batches FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_edu_promotion_batches ON edu_promotion_batches
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE edu_promotion_items (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    batch_id UUID NOT NULL REFERENCES edu_promotion_batches (id) ON DELETE CASCADE,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE RESTRICT,
    from_group_id UUID REFERENCES edu_study_groups (id) ON DELETE SET NULL,
    to_group_name VARCHAR(80),
    average_score NUMERIC(6, 2),
    attendance_pct NUMERIC(5, 2),
    below_kktp_count INTEGER,
    recommendation VARCHAR(16) CHECK (recommendation IS NULL OR recommendation IN ('NAIK', 'TINGGAL', 'LULUS', 'TIDAK_LULUS')),
    decision VARCHAR(16) NOT NULL DEFAULT 'PENDING' CHECK (decision IN ('PENDING', 'NAIK', 'TINGGAL', 'LULUS', 'TIDAK_LULUS')),
    reason TEXT,
    certificate_number VARCHAR(80),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (batch_id, student_id)
);

ALTER TABLE edu_promotion_items ENABLE ROW LEVEL SECURITY;
ALTER TABLE edu_promotion_items FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_edu_promotion_items ON edu_promotion_items
    USING (edutren_scope_allowed(scope_type, scope_id));
