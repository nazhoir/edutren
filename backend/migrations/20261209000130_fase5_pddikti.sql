-- Fase 5: Konektor PDDIKTI / EMIS Pendis (FR-PT-01) — konfigurasi sinkronisasi,
-- pemetaan UUID lokal <-> PDDIKTI (anti duplikasi), dan antrean job + log error.

CREATE TABLE pddikti_sync_configs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    entity VARCHAR(40) NOT NULL,
    endpoint_url VARCHAR(300) NOT NULL,
    bridge_token_ciphertext TEXT NOT NULL,
    feeder_mode VARCHAR(20) NOT NULL DEFAULT 'NEO_FEEDER'
        CHECK (feeder_mode IN ('NEO_FEEDER', 'EMIS_PENDIS')),
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, entity)
);

CREATE TABLE pddikti_entity_mappings (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    entity VARCHAR(40) NOT NULL,
    local_uuid UUID NOT NULL,
    pddikti_uuid VARCHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, entity, local_uuid),
    UNIQUE (scope_id, entity, pddikti_uuid)
);

CREATE TABLE pddikti_sync_jobs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    config_id UUID NOT NULL REFERENCES pddikti_sync_configs (id) ON DELETE CASCADE,
    direction VARCHAR(10) NOT NULL CHECK (direction IN ('PUSH', 'PULL')),
    status VARCHAR(20) NOT NULL DEFAULT 'QUEUED'
        CHECK (status IN ('QUEUED', 'RUNNING', 'SUCCESS', 'FAILED')),
    preflight_passed BOOLEAN NOT NULL DEFAULT FALSE,
    total_rows INTEGER NOT NULL DEFAULT 0 CHECK (total_rows >= 0),
    error_rows INTEGER NOT NULL DEFAULT 0 CHECK (error_rows >= 0),
    errors JSONB NOT NULL DEFAULT '[]'::jsonb,
    started_at TIMESTAMPTZ,
    finished_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_pddikti_jobs_config ON pddikti_sync_jobs (config_id, created_at DESC);

DO $$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'pddikti_sync_configs',
        'pddikti_entity_mappings',
        'pddikti_sync_jobs'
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