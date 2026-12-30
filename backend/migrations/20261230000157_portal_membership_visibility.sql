-- Akun siswa dan wali yang dibuat login Google/Microsoft memakai scope_type STUDENT atau
-- GUARDIAN dan menunjuk lembaganya lewat institution_id. Kebijakan lama hanya mengenal
-- FOUNDATION dan INSTITUTION, sehingga peran edutren_app tidak pernah melihat baris itu:
-- akunnya hilang dari daftar pengguna dan walinya tidak menerima pemberitahuan.
DROP POLICY IF EXISTS tenant_isolation_core_context_memberships ON core_context_memberships;
CREATE POLICY tenant_isolation_core_context_memberships ON core_context_memberships
    USING (
        edutren_scope_allowed(
            CASE
                WHEN scope_type NOT IN ('STUDENT', 'GUARDIAN') THEN scope_type
                WHEN institution_id IS NULL THEN 'FOUNDATION'
                ELSE 'INSTITUTION'
            END::text,
            CASE
                WHEN scope_type = 'INSTITUTION' THEN institution_id
                WHEN scope_type = 'FOUNDATION' THEN foundation_id
                ELSE COALESCE(institution_id, foundation_id)
            END
        )
    );
