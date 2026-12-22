-- Adds least-privilege default_role_code for SSO upstream auto-provisioning.
-- Privileged roles (ADMIN, PRINCIPAL, TREASURER, HR, etc.) are forbidden so
-- auto-provisioned accounts can never escalate beyond explicitly allowed roles.
ALTER TABLE core_sso_upstream_policies
    ADD COLUMN IF NOT EXISTS default_role_code VARCHAR(32)
        CHECK (
            default_role_code IS NULL
            OR default_role_code IN ('STUDENT', 'GUARDIAN', 'TEACHER', 'STAFF')
        );
