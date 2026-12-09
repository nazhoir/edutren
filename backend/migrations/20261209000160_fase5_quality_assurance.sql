-- Fase 5: Penjaminan mutu (FR-PT-04) — SPMI PPEPP (AMI, temuan, PTK, RTM)
-- dan SPME (instrumen akreditasi + snapshot LKPS auto-populasi).

CREATE TABLE qa_spmi_standards (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    doc_type VARCHAR(20) NOT NULL CHECK (doc_type IN ('KEBIJAKAN', 'MANUAL', 'STANDAR')),
    title VARCHAR(200) NOT NULL,
    version VARCHAR(20) NOT NULL,
    file_key VARCHAR(300),
    approved_on DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, doc_type, title, version)
);

CREATE TABLE qa_ami_cycles (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(160) NOT NULL,
    starts_on DATE NOT NULL,
    ends_on DATE NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'PLANNED'
        CHECK (status IN ('PLANNED', 'RUNNING', 'CLOSED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (ends_on >= starts_on)
);

CREATE TABLE qa_ami_findings (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    cycle_id UUID NOT NULL REFERENCES qa_ami_cycles (id) ON DELETE CASCADE,
    standard_id UUID REFERENCES qa_spmi_standards (id) ON DELETE SET NULL,
    finding_type VARCHAR(10) NOT NULL CHECK (finding_type IN ('KTS', 'OB')),
    description TEXT NOT NULL,
    root_cause TEXT,
    status VARCHAR(20) NOT NULL DEFAULT 'OPEN'
        CHECK (status IN ('OPEN', 'IN_PROGRESS', 'CLOSED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE qa_ptk_actions (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    finding_id UUID NOT NULL REFERENCES qa_ami_findings (id) ON DELETE CASCADE,
    action TEXT NOT NULL,
    evidence_key VARCHAR(300),
    verified_at TIMESTAMPTZ,
    verified_by VARCHAR(160),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE qa_rtm_minutes (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    cycle_id UUID REFERENCES qa_ami_cycles (id) ON DELETE SET NULL,
    held_on DATE NOT NULL,
    minutes TEXT NOT NULL,
    attendees JSONB NOT NULL DEFAULT '[]'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE qa_spme_accreditations (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    instrument VARCHAR(20) NOT NULL
        CHECK (instrument IN ('BAN_PT', 'LAMDIK', 'LAMEMBA', 'LAM_INFOKOM')),
    status VARCHAR(20) NOT NULL DEFAULT 'DRAFT'
        CHECK (status IN ('DRAFT', 'SUBMITTED', 'ASSESSED')),
    ledger JSONB NOT NULL DEFAULT '{}'::jsonb,
    score NUMERIC(5, 2) CHECK (score BETWEEN 0 AND 400),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE qa_lkps_snapshots (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    accreditation_id UUID NOT NULL REFERENCES qa_spme_accreditations (id) ON DELETE CASCADE,
    table_code VARCHAR(20) NOT NULL,
    payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    source_modules JSONB NOT NULL DEFAULT '[]'::jsonb,
    score_simulation NUMERIC(5, 2),
    generated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (accreditation_id, table_code)
);

CREATE INDEX idx_qa_findings_cycle ON qa_ami_findings (cycle_id, status);
CREATE INDEX idx_qa_ptk_finding ON qa_ptk_actions (finding_id);

DO $$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'qa_spmi_standards',
        'qa_ami_cycles',
        'qa_ami_findings',
        'qa_ptk_actions',
        'qa_rtm_minutes',
        'qa_spme_accreditations',
        'qa_lkps_snapshots'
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