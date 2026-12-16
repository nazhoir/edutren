-- T-080/T-081/T-082: scheduler ber-kunci DB, layanan notifikasi (kanal,
-- preferensi, template, token push), dan penanda jatuh tempo tagihan.

-- T-080: job terjadwal global (lintas ruang kerja). Klaim memakai
-- `locked_until`, sehingga dua instance tidak menjalankan job yang sama.
CREATE TABLE core_scheduled_jobs (
    id UUID PRIMARY KEY,
    code VARCHAR(80) NOT NULL UNIQUE,
    name VARCHAR(160) NOT NULL,
    module_code VARCHAR(40),
    cron VARCHAR(80) NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    locked_by VARCHAR(120),
    locked_until TIMESTAMPTZ,
    next_run_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_run_at TIMESTAMPTZ,
    last_status VARCHAR(16) CHECK (last_status IN ('SUCCEEDED', 'FAILED')),
    attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    max_attempts INTEGER NOT NULL DEFAULT 3 CHECK (max_attempts >= 1),
    last_error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_scheduled_jobs_due ON core_scheduled_jobs (next_run_at)
    WHERE enabled;

-- T-080: log setiap eksekusi (metrik dan penelusuran kegagalan).
CREATE TABLE core_job_runs (
    id UUID PRIMARY KEY,
    job_id UUID NOT NULL REFERENCES core_scheduled_jobs (id) ON DELETE CASCADE,
    status VARCHAR(16) NOT NULL CHECK (status IN ('SUCCEEDED', 'FAILED')),
    started_at TIMESTAMPTZ NOT NULL,
    finished_at TIMESTAMPTZ NOT NULL,
    duration_ms BIGINT NOT NULL CHECK (duration_ms >= 0),
    error TEXT
);

CREATE INDEX idx_job_runs_job ON core_job_runs (job_id, started_at DESC);

-- T-081: notifikasi menyimpan kode event, kunci anti-duplikat, dan payload
-- untuk kanal email/push.
ALTER TABLE core_notifications
    ADD COLUMN event_code VARCHAR(80),
    ADD COLUMN dedupe_key VARCHAR(160),
    ADD COLUMN payload JSONB NOT NULL DEFAULT '{}'::jsonb;

CREATE UNIQUE INDEX uq_notifications_dedupe
    ON core_notifications (scope_id, dedupe_key)
    WHERE dedupe_key IS NOT NULL;

CREATE TABLE core_notification_preferences (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES core_users (id) ON DELETE CASCADE,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    channel VARCHAR(16) NOT NULL CHECK (channel IN ('IN_APP', 'EMAIL', 'PUSH')),
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (user_id, scope_id, channel)
);

ALTER TABLE core_notification_preferences ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_notification_preferences FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_notification_preferences ON core_notification_preferences
    USING (edutren_scope_allowed(scope_type, scope_id))
    WITH CHECK (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE core_push_tokens (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES core_users (id) ON DELETE CASCADE,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    platform VARCHAR(10) NOT NULL CHECK (platform IN ('ANDROID', 'IOS', 'WEB')),
    token VARCHAR(300) NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_seen_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_push_tokens_user ON core_push_tokens (user_id, scope_id);

ALTER TABLE core_push_tokens ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_push_tokens FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_push_tokens ON core_push_tokens
    USING (edutren_scope_allowed(scope_type, scope_id))
    WITH CHECK (edutren_scope_allowed(scope_type, scope_id));

-- T-081: template notifikasi per kode event; placeholder `{{kunci}}`.
CREATE TABLE core_notification_templates (
    code VARCHAR(80) PRIMARY KEY,
    title_template VARCHAR(200) NOT NULL,
    body_template TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO core_notification_templates (code, title_template, body_template) VALUES
    (
        'approval.request.created',
        'Permintaan baru menunggu keputusan',
        'Permintaan {{stage}} dari modul {{module}} menunggu keputusan Anda.'
    ),
    (
        'approval.request.decided',
        'Permintaan {{status}}',
        'Permintaan {{stage}} dari modul {{module}} telah {{status}}.'
    ),
    (
        'invoicing.due_reminder',
        'Tagihan {{invoice_number}} mendekati jatuh tempo',
        'Tagihan {{invoice_number}} jatuh tempo {{due_date}}. Sisa: {{outstanding}}.'
    );
