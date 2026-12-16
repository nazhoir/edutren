-- ACT-08: notifikasi per peran/pengguna, pengumuman per lembaga, dan setelan operasional.

CREATE TABLE core_notifications (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    user_id UUID REFERENCES core_users (id) ON DELETE CASCADE,
    audience VARCHAR(16) NOT NULL CHECK (audience IN ('admin', 'guru', 'siswa', 'wali')),
    role_code VARCHAR(50),
    kind VARCHAR(16) NOT NULL DEFAULT 'INFO' CHECK (kind IN ('INFO', 'ACTION', 'WARNING')),
    title VARCHAR(200) NOT NULL,
    body TEXT,
    link VARCHAR(300),
    read_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_notifications_scope_role
    ON core_notifications (scope_id, audience, role_code, created_at DESC);

ALTER TABLE core_notifications ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_notifications FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_core_notifications ON core_notifications
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE core_announcements (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    title VARCHAR(200) NOT NULL,
    body TEXT NOT NULL,
    audience VARCHAR(16) NOT NULL DEFAULT 'SEMUA' CHECK (audience IN ('SEMUA', 'GURU', 'SISWA', 'WALI')),
    pinned BOOLEAN NOT NULL DEFAULT FALSE,
    published_at TIMESTAMPTZ,
    created_by UUID REFERENCES core_users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_announcements_scope_pub
    ON core_announcements (scope_id, published_at DESC);

ALTER TABLE core_announcements ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_announcements FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_core_announcements ON core_announcements
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE core_settings (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    setting_key VARCHAR(80) NOT NULL,
    value JSONB NOT NULL DEFAULT '{}'::jsonb,
    updated_by UUID REFERENCES core_users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, setting_key)
);

ALTER TABLE core_settings ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_settings FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_core_settings ON core_settings
    USING (edutren_scope_allowed(scope_type, scope_id));
