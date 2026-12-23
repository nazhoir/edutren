-- The backfill reads audit rows of every workspace.
SELECT set_config('app.bypass_rls', 'on', true);

-- "Lupa kata sandi": one-time reset links and the requests counted for the limits.
-- A request for an unknown account, or one over the account limit, is stored without
-- `user_id` and `token_hash` so it still counts against the network it came from.
CREATE TABLE core_password_resets (
    id UUID PRIMARY KEY,
    user_id UUID REFERENCES core_users(id) ON DELETE CASCADE,
    token_hash TEXT UNIQUE,
    client_ip TEXT,
    -- Set when an admin made the link; those do not count against the account limit.
    created_by_user_id UUID REFERENCES core_users(id) ON DELETE SET NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_password_reset_token CHECK (token_hash IS NULL OR user_id IS NOT NULL)
);

CREATE INDEX idx_password_resets_user ON core_password_resets (user_id, created_at);
CREATE INDEX idx_password_resets_ip ON core_password_resets (client_ip, created_at);
CREATE INDEX idx_password_resets_created ON core_password_resets (created_at);

-- The provider that created the account. Such an account has no password of its own here,
-- so "Lupa kata sandi" points to that provider. Cleared once a password is set.
ALTER TABLE core_users
    ADD COLUMN sso_provider VARCHAR(20)
        CHECK (sso_provider IN ('GOOGLE', 'MICROSOFT', 'EDUTREN'));

UPDATE core_users u
SET sso_provider = first_login.provider
FROM (
    SELECT DISTINCT ON (entity_id) entity_id, after_state ->> 'provider' AS provider
    FROM core_audit_logs
    WHERE action = 'SSO_UPSTREAM_LOGIN'
      AND entity_table = 'core_users'
      AND after_state ->> 'auto_provision' = 'true'
    ORDER BY entity_id, created_at
) first_login
WHERE u.id = first_login.entity_id
  AND first_login.provider IN ('GOOGLE', 'MICROSOFT', 'EDUTREN')
  AND NOT EXISTS (
      SELECT 1 FROM core_audit_logs changed
      WHERE changed.entity_id = u.id AND changed.action = 'PASSWORD_CHANGED'
  );

INSERT INTO core_notification_templates (code, title_template, body_template) VALUES
    (
        'auth.reset_email.failed',
        'Email lupa kata sandi tidak terkirim',
        '{{name}} meminta link kata sandi baru, tetapi emailnya tidak terkirim. {{reason}} Anda bisa membuatkan link dari halaman pengguna ini.'
    )
ON CONFLICT (code) DO NOTHING;
