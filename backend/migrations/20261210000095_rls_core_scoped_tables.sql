-- F1.04: RLS untuk empat tabel inti ber-scope. Kebijakan memakai fungsi
-- edutren_scope_allowed (migrasi 20261206000040). Jalur lintas-scope (login, MFA,
-- merek publik, konteks host, dan pembacaan keanggotaan milik pengguna) berjalan
-- dalam transaksi sistem (app.bypass_rls = on) dan tetap berfungsi.

ALTER TABLE core_workspace_modules ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_workspace_modules FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_core_workspace_modules ON core_workspace_modules
    USING (edutren_scope_allowed(scope_type, scope_id));

ALTER TABLE core_mobile_brand_configs ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_mobile_brand_configs FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_core_mobile_brand_configs ON core_mobile_brand_configs
    USING (edutren_scope_allowed(scope_type, scope_id));

-- core_workspace_domains belum punya pembaca SQL di kode (lihat F1.04).
ALTER TABLE core_workspace_domains ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_workspace_domains FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_core_workspace_domains ON core_workspace_domains
    USING (edutren_scope_allowed(scope_type, scope_id));

ALTER TABLE core_context_memberships ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_context_memberships FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_core_context_memberships ON core_context_memberships
    USING (edutren_scope_allowed(
        scope_type,
        CASE WHEN scope_type = 'INSTITUTION' THEN institution_id ELSE foundation_id END
    ));
