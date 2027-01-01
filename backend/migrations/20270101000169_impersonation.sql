-- An administrator opens the account of an employee, student, or guardian to see what they see
-- (K-122). Each row is one visit: who, whose account, why, and until when. Like
-- `core_refresh_tokens` it is read while the request is being authenticated, before a tenant is
-- known, so it has no RLS.
CREATE TABLE core_impersonations (
    id UUID PRIMARY KEY,
    admin_user_id UUID NOT NULL REFERENCES core_users (id) ON DELETE CASCADE,
    -- Signing the administrator out everywhere, or taking the role away, ends the visit too.
    admin_token_version BIGINT NOT NULL,
    target_user_id UUID NOT NULL REFERENCES core_users (id) ON DELETE CASCADE,
    membership_id UUID NOT NULL REFERENCES core_context_memberships (id) ON DELETE CASCADE,
    reason VARCHAR(300) NOT NULL,
    started_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ NOT NULL,
    ended_at TIMESTAMPTZ
);
CREATE INDEX idx_core_impersonations_admin ON core_impersonations (admin_user_id, started_at DESC);
CREATE INDEX idx_core_impersonations_target ON core_impersonations (target_user_id, started_at DESC);
CREATE INDEX idx_core_impersonations_membership ON core_impersonations (membership_id);

-- The real person behind an entry. The connection carries it for the whole request, so no write
-- has to remember to pass it on.
ALTER TABLE core_audit_logs ADD COLUMN impersonator_user_id UUID;
ALTER TABLE core_audit_logs
    ALTER COLUMN impersonator_user_id
    SET DEFAULT NULLIF(current_setting('app.impersonator_id', true), '')::uuid;

INSERT INTO core_notification_templates (code, title_template, body_template) VALUES
    ('security.impersonated', 'Admin membuka akun Anda',
     '{{admin}} masuk ke akun Anda pada {{at}}. Alasan: {{reason}}. Kata sandi Anda tidak diketahui admin. Bila Anda merasa tidak perlu dibantu, tanyakan kepada admin lembaga.')
ON CONFLICT (code) DO NOTHING;
