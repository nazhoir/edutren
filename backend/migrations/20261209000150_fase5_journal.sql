-- Fase 5: Portal jurnal (FR-PT-03) — jurnal OJS-style, terbitan, naskah,
-- dan peer review double-blind (reviewer melihat paket tanpa identitas penulis).

CREATE TABLE jrn_journals (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(200) NOT NULL,
    issn VARCHAR(20),
    eissn VARCHAR(20),
    doi_prefix VARCHAR(40),
    ojs_url VARCHAR(300),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, name)
);

CREATE TABLE jrn_issues (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    journal_id UUID NOT NULL REFERENCES jrn_journals (id) ON DELETE CASCADE,
    volume SMALLINT NOT NULL CHECK (volume > 0),
    number SMALLINT NOT NULL CHECK (number > 0),
    year SMALLINT NOT NULL CHECK (year BETWEEN 1900 AND 2200),
    published_on DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (journal_id, volume, number, year)
);

CREATE TABLE jrn_submissions (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    journal_id UUID NOT NULL REFERENCES jrn_journals (id) ON DELETE CASCADE,
    issue_id UUID REFERENCES jrn_issues (id) ON DELETE SET NULL,
    title VARCHAR(300) NOT NULL,
    abstract TEXT NOT NULL,
    author_name VARCHAR(200) NOT NULL,
    author_email VARCHAR(200) NOT NULL,
    double_blind BOOLEAN NOT NULL DEFAULT TRUE,
    status VARCHAR(20) NOT NULL DEFAULT 'SUBMITTED'
        CHECK (status IN ('SUBMITTED', 'UNDER_REVIEW', 'ACCEPTED', 'REJECTED', 'PUBLISHED')),
    submitted_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE jrn_peer_reviews (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    submission_id UUID NOT NULL REFERENCES jrn_submissions (id) ON DELETE CASCADE,
    reviewer_ref VARCHAR(80) NOT NULL,
    recommendation VARCHAR(20)
        CHECK (recommendation IN ('ACCEPT', 'MINOR_REVISION', 'MAJOR_REVISION', 'REJECT')),
    comments TEXT,
    due_on DATE,
    completed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (submission_id, reviewer_ref)
);

CREATE INDEX idx_jrn_submissions_journal ON jrn_submissions (journal_id, status);
CREATE INDEX idx_jrn_reviews_submission ON jrn_peer_reviews (submission_id);

DO $$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'jrn_journals',
        'jrn_issues',
        'jrn_submissions',
        'jrn_peer_reviews'
    ]
    LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', table_name);
        EXECUTE format(
            'CREATE POLICY tenant_isolation_%I ON %I USING (edutren_scope_allowed(scope_type, scope_id))',
            table_name,
            table_name
        );
    END LOOP;
END $$;