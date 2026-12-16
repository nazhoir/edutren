-- WP-10.2 (T-092): pemetaan akun per ruang kerja dan catatan sumber jurnal
-- idempoten agar jurnal otomatis tidak tercatat ganda.

CREATE TABLE mod_journal_account_mappings (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    mapping_key VARCHAR(40) NOT NULL,
    account_id UUID NOT NULL REFERENCES mod_accounts (id),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, mapping_key)
);

ALTER TABLE mod_journal_account_mappings ENABLE ROW LEVEL SECURITY;
ALTER TABLE mod_journal_account_mappings FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_journal_account_mappings ON mod_journal_account_mappings
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE mod_journal_sources (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    source_type VARCHAR(40) NOT NULL,
    source_id UUID NOT NULL,
    journal_id UUID NOT NULL REFERENCES mod_journals (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id, source_type, source_id)
);

ALTER TABLE mod_journal_sources ENABLE ROW LEVEL SECURITY;
ALTER TABLE mod_journal_sources FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_journal_sources ON mod_journal_sources
    USING (postren_scope_allowed(scope_type, scope_id));
