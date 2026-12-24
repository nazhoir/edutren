-- The Edutren account is a sign-in provider too; the first version of this check only knew
-- Google and Microsoft, so turning Edutren on failed with a database error.
ALTER TABLE core_sso_upstream_policies
    DROP CONSTRAINT IF EXISTS core_sso_upstream_policies_provider_check;
ALTER TABLE core_sso_upstream_policies
    ADD CONSTRAINT core_sso_upstream_policies_provider_check
    CHECK (provider IN ('EDUTREN', 'GOOGLE', 'MICROSOFT'));
