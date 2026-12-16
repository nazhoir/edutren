-- WP-2.4 / T-103: indeks keyset untuk daftar ber-paginasi (`id < cursor ORDER BY id DESC`).
CREATE INDEX IF NOT EXISTS idx_journals_scope_id ON mod_journals (scope_type, scope_id, id);
CREATE INDEX IF NOT EXISTS idx_invoices_scope_id ON mod_invoices (scope_type, scope_id, id);
CREATE INDEX IF NOT EXISTS idx_approval_requests_scope_id ON mod_approval_requests (scope_type, scope_id, id);
CREATE INDEX IF NOT EXISTS idx_employees_scope_id ON mod_employees (scope_type, scope_id, id);
