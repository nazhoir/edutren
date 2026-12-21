-- Modul Alumni & Tracer Study (63 modul). Data alumni berdiri sendiri: rujukan ke
-- orang memakai `core_persons` (data inti), bukan tabel siswa, agar modul ini
-- tidak punya foreign key lintas modul.

CREATE SCHEMA IF NOT EXISTS m_alumni;

-- Direktori alumni per ruang kerja.
CREATE TABLE m_alumni.alm_alumni (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    person_id UUID REFERENCES core_persons(id) ON DELETE SET NULL,
    full_name VARCHAR(160) NOT NULL,
    graduation_year INTEGER NOT NULL CHECK (graduation_year BETWEEN 1900 AND 2200),
    last_level VARCHAR(80),
    phone VARCHAR(32),
    email VARCHAR(160),
    occupation VARCHAR(120),
    employer VARCHAR(160),
    city VARCHAR(120),
    career_status VARCHAR(20) NOT NULL DEFAULT 'UNKNOWN' CHECK (career_status IN ('UNKNOWN', 'STUDYING', 'WORKING', 'ENTREPRENEUR', 'NOT_WORKING')),
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE m_alumni.alm_alumni ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_alumni.alm_alumni FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_alm_alumni ON m_alumni.alm_alumni
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_alm_alumni_scope ON m_alumni.alm_alumni (scope_type, scope_id, created_at DESC, id DESC);
CREATE INDEX idx_alm_alumni_year ON m_alumni.alm_alumni (scope_type, scope_id, graduation_year DESC);

-- Lowongan, acara, dan kabar untuk alumni.
CREATE TABLE m_alumni.alm_posts (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    kind VARCHAR(10) NOT NULL CHECK (kind IN ('JOB', 'EVENT', 'NEWS')),
    title VARCHAR(200) NOT NULL,
    body TEXT,
    location VARCHAR(160),
    starts_at TIMESTAMPTZ,
    closes_on DATE,
    contact VARCHAR(160),
    status VARCHAR(16) NOT NULL DEFAULT 'PUBLISHED' CHECK (status IN ('DRAFT', 'PUBLISHED', 'CLOSED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE m_alumni.alm_posts ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_alumni.alm_posts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_alm_posts ON m_alumni.alm_posts
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_alm_posts_scope ON m_alumni.alm_posts (scope_type, scope_id, created_at DESC, id DESC);


-- Hak pakai skema setara skema modul lain (migrasi 000080/000082).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_alumni TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_alumni TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_alumni TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_alumni
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_alumni
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_alumni TO edutren_migrator;
    END IF;
END $$;
