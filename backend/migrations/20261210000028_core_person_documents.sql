-- ACT-07: berkas pribadi per orang (NIK) — Foto, KTP, KK, Akta Kelahiran, Ijazah.

CREATE TABLE core_person_documents (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    person_id UUID NOT NULL REFERENCES core_persons (id) ON DELETE CASCADE,
    kind VARCHAR(20) NOT NULL CHECK (kind IN ('PHOTO', 'KTP', 'KK', 'AKTA_LAHIR', 'IJAZAH')),
    file_key TEXT NOT NULL,
    file_name VARCHAR(255) NOT NULL,
    mime_type VARCHAR(100) NOT NULL,
    size_bytes BIGINT NOT NULL CHECK (size_bytes > 0),
    status VARCHAR(20) NOT NULL DEFAULT 'PENDING' CHECK (status IN ('PENDING', 'VERIFIED', 'REJECTED')),
    verified_by UUID REFERENCES core_users (id) ON DELETE SET NULL,
    verified_at TIMESTAMPTZ,
    note VARCHAR(500),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (person_id, kind)
);

CREATE INDEX idx_person_documents_person ON core_person_documents (scope_id, person_id);

ALTER TABLE core_person_documents ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_person_documents FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_core_person_documents ON core_person_documents
    USING (edutren_scope_allowed(scope_type, scope_id));
