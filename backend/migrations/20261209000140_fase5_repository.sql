-- Fase 5: Repositori institusi (FR-PT-02) — metadata Dublin Core, file per bab
-- dengan embargo, dan auto-ingest dari tugas akhir.

CREATE TABLE repo_items (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    item_type VARCHAR(20) NOT NULL
        CHECK (item_type IN ('SKRIPSI', 'TESIS', 'DISERTASI', 'RISALAH', 'KKN')),
    title VARCHAR(300) NOT NULL,
    authors VARCHAR(300) NOT NULL,
    abstract TEXT,
    keywords VARCHAR(300),
    dc_metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    thesis_id UUID,
    status VARCHAR(20) NOT NULL DEFAULT 'DRAFT'
        CHECK (status IN ('DRAFT', 'PUBLISHED', 'WITHDRAWN')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE repo_item_files (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    item_id UUID NOT NULL REFERENCES repo_items (id) ON DELETE CASCADE,
    chapter VARCHAR(20) NOT NULL,
    file_key VARCHAR(300) NOT NULL,
    access_level VARCHAR(20) NOT NULL DEFAULT 'CAMPUS'
        CHECK (access_level IN ('PUBLIC', 'CAMPUS', 'EMBARGOED')),
    embargo_until DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (
        (access_level = 'EMBARGOED' AND embargo_until IS NOT NULL)
        OR (access_level <> 'EMBARGOED' AND embargo_until IS NULL)
    )
);

CREATE INDEX idx_repo_items_scope ON repo_items (scope_id, status);
CREATE UNIQUE INDEX uq_repo_thesis ON repo_items (thesis_id) WHERE thesis_id IS NOT NULL;
CREATE INDEX idx_repo_files_item ON repo_item_files (item_id, chapter);

DO $$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY['repo_items', 'repo_item_files']
    LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', table_name);
        EXECUTE format(
            'CREATE POLICY tenant_isolation_%I ON %I USING (postren_scope_allowed(scope_type, scope_id))',
            table_name,
            table_name
        );
    END LOOP;
END $$;