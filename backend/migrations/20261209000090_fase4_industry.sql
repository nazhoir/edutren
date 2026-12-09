-- Fase 4: Hubungan industri (FR-EDU-11) — DU/DI + MoU, penempatan PKL,
-- jurnal harian SMK dengan validasi mentor, dan BKK.

CREATE TABLE ind_partners_dudi (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(120) NOT NULL,
    sector VARCHAR(60),
    mou_number VARCHAR(80),
    mou_signed_on DATE,
    mou_document_key VARCHAR(200),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, name)
);

CREATE TABLE ind_pkl_placements (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    partner_id UUID NOT NULL REFERENCES ind_partners_dudi (id) ON DELETE RESTRICT,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    starts_on DATE NOT NULL,
    ends_on DATE NOT NULL,
    mentor_name VARCHAR(120) NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'PLANNED'
        CHECK (status IN ('PLANNED', 'ACTIVE', 'COMPLETED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (ends_on >= starts_on),
    UNIQUE (student_id, starts_on)
);

CREATE TABLE ind_pkl_daily_journals (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    placement_id UUID NOT NULL REFERENCES ind_pkl_placements (id) ON DELETE CASCADE,
    journal_date DATE NOT NULL,
    activity TEXT NOT NULL,
    photo_key VARCHAR(200),
    latitude NUMERIC(9, 6),
    longitude NUMERIC(9, 6),
    validation_token VARCHAR(16) NOT NULL,
    validated_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (placement_id, journal_date)
);

CREATE TABLE ind_bkk_jobs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    title VARCHAR(120) NOT NULL,
    company VARCHAR(120) NOT NULL,
    description TEXT,
    closes_on DATE,
    status VARCHAR(20) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'CLOSED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_ind_pkl_student ON ind_pkl_placements (scope_id, student_id);
CREATE INDEX idx_ind_journals_placement ON ind_pkl_daily_journals (placement_id, journal_date);

DO $$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'ind_partners_dudi',
        'ind_pkl_placements',
        'ind_pkl_daily_journals',
        'ind_bkk_jobs'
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