-- Fase 5: LPPM, BKD, & pelaporan kegiatan (FR-PT-05) — hibah penelitian/PkM,
-- luaran HKI, agregasi BKD siap SISTER, dan LPJ kegiatan kampus.

CREATE TABLE lppm_grants (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    title VARCHAR(300) NOT NULL,
    scheme VARCHAR(40) NOT NULL CHECK (scheme IN ('PENELITIAN', 'PKM')),
    leader_employee_id UUID NOT NULL,
    members VARCHAR(400),
    budget NUMERIC(14, 2) NOT NULL DEFAULT 0 CHECK (budget >= 0),
    status VARCHAR(20) NOT NULL DEFAULT 'PROPOSED'
        CHECK (status IN ('PROPOSED', 'REVIEWED', 'APPROVED', 'CONTRACTED', 'MONEV', 'CLOSED', 'REJECTED')),
    review_note TEXT,
    contract_file_key VARCHAR(300),
    starts_on DATE,
    ends_on DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (ends_on IS NULL OR starts_on IS NULL OR ends_on >= starts_on)
);

CREATE TABLE lppm_outputs_hki (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    grant_id UUID REFERENCES lppm_grants (id) ON DELETE SET NULL,
    output_type VARCHAR(20) NOT NULL
        CHECK (output_type IN ('PUBLIKASI', 'BUKU', 'PATEN', 'HKI')),
    title VARCHAR(300) NOT NULL,
    identifier VARCHAR(120),
    published_on DATE,
    evidence_key VARCHAR(300),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE lppm_bkd_summaries (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    employee_id UUID NOT NULL,
    period_label VARCHAR(40) NOT NULL,
    pendidikan_sks NUMERIC(8, 2) NOT NULL DEFAULT 0 CHECK (pendidikan_sks >= 0),
    penelitian_sks NUMERIC(8, 2) NOT NULL DEFAULT 0 CHECK (penelitian_sks >= 0),
    pengabdian_sks NUMERIC(8, 2) NOT NULL DEFAULT 0 CHECK (pengabdian_sks >= 0),
    penunjang_sks NUMERIC(8, 2) NOT NULL DEFAULT 0 CHECK (penunjang_sks >= 0),
    sister_payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, employee_id, period_label)
);

CREATE TABLE lppm_campus_activities (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    title VARCHAR(300) NOT NULL,
    activity_date DATE NOT NULL,
    budget NUMERIC(14, 2) NOT NULL DEFAULT 0 CHECK (budget >= 0),
    status VARCHAR(20) NOT NULL DEFAULT 'PROPOSED'
        CHECK (status IN ('PROPOSED', 'APPROVED', 'DONE')),
    approval_id UUID,
    journal_id UUID,
    report_file_key VARCHAR(300),
    photo_key VARCHAR(300),
    evidence_standard_id UUID REFERENCES qa_spmi_standards (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_lppm_grants_scope ON lppm_grants (scope_id, status);
CREATE INDEX idx_lppm_outputs_grant ON lppm_outputs_hki (grant_id);

DO $$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'lppm_grants',
        'lppm_outputs_hki',
        'lppm_bkd_summaries',
        'lppm_campus_activities'
    ]
    LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', table_name);
        EXECUTE format(
            'CREATE POLICY tenant_isolation_%I ON %I USING (postren_scope_allowed(scope_type, scope_id))',
            table_name,
            table_name
        );
    END LOOP;
END $$;