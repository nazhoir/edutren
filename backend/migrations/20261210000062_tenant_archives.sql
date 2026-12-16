-- T-225/T-214: arsip data modul per ruang kerja. Isi arsip disimpan utuh
-- (NDJSON berversi + checksum SHA-256) agar hapus permanen hanya boleh setelah
-- arsip dibuat dan pasang ulang dapat memulihkan data.
CREATE TABLE core_tenant_archives (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    module_code VARCHAR(40) NOT NULL,
    format VARCHAR(30) NOT NULL,
    checksum CHAR(64) NOT NULL,
    rows_total BIGINT NOT NULL CHECK (rows_total >= 0),
    content TEXT NOT NULL,
    created_by UUID REFERENCES core_users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_tenant_archives_scope
    ON core_tenant_archives (scope_type, scope_id, module_code, created_at DESC);

ALTER TABLE core_tenant_archives ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_tenant_archives FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_tenant_archives ON core_tenant_archives
    USING (postren_scope_allowed(scope_type, scope_id));
