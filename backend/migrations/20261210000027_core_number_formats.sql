-- ACT-06: format penomoran bertoken per yayasan/lembaga (NIY, NIS/NIM, pegawai, surat, mutasi, sertifikat).

CREATE TABLE core_number_formats (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    subject VARCHAR(30) NOT NULL CHECK (subject IN (
        'FOUNDATION_PERSON', 'STUDENT', 'EMPLOYEE', 'LETTER', 'CERTIFICATE', 'TRANSFER'
    )),
    pattern VARCHAR(120) NOT NULL,
    reset_period VARCHAR(12) NOT NULL DEFAULT 'YEARLY' CHECK (reset_period IN ('NEVER', 'YEARLY', 'MONTHLY')),
    padding SMALLINT NOT NULL DEFAULT 4 CHECK (padding BETWEEN 1 AND 10),
    next_value INTEGER NOT NULL DEFAULT 1 CHECK (next_value >= 1),
    description VARCHAR(300),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, subject)
);

ALTER TABLE core_number_formats ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_number_formats FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_core_number_formats ON core_number_formats
    USING (postren_scope_allowed(scope_type, scope_id));
