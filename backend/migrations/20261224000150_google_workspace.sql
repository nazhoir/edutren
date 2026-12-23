-- Modul Google Workspace: koneksi milik yayasan atau lembaga, akun email, grup, dan
-- pengajuan. Kunci service account hanya tersimpan sebagai ciphertext (AES-256-GCM).

CREATE SCHEMA IF NOT EXISTS m_google_workspace;

-- Koneksi ke satu Google Workspace, milik tepat satu ruang kerja.
CREATE TABLE m_google_workspace.gws_connections (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    admin_email VARCHAR(254) NOT NULL,
    client_email VARCHAR(254) NOT NULL,
    credentials_ciphertext TEXT NOT NULL,
    customer_id VARCHAR(64) NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'ERROR')),
    last_error TEXT,
    checked_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id)
);

-- Satu domain hanya boleh dimiliki satu koneksi di server ini.
CREATE TABLE m_google_workspace.gws_domains (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    connection_id UUID NOT NULL REFERENCES m_google_workspace.gws_connections (id) ON DELETE CASCADE,
    domain VARCHAR(253) NOT NULL UNIQUE CHECK (domain = LOWER(domain)),
    is_primary BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_gws_domains_connection ON m_google_workspace.gws_domains (connection_id);

-- Izin yayasan agar satu lembaga memakai Workspace milik yayasan. Akun dan grup lembaga itu
-- dibatasi pada satu domain dan satu unit organisasi.
CREATE TABLE m_google_workspace.gws_shares (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL DEFAULT 'FOUNDATION' CHECK (scope_type = 'FOUNDATION'),
    scope_id UUID NOT NULL,
    connection_id UUID NOT NULL REFERENCES m_google_workspace.gws_connections (id) ON DELETE CASCADE,
    institution_id UUID NOT NULL UNIQUE,
    domain VARCHAR(253) NOT NULL,
    org_unit_path VARCHAR(400) NOT NULL CHECK (org_unit_path LIKE '/_%'),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_gws_shares_connection ON m_google_workspace.gws_shares (connection_id);

-- Pengaturan per ruang kerja. Tanpa baris berarti semua bawaan.
CREATE TABLE m_google_workspace.gws_settings (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    reset_needs_approval BOOLEAN NOT NULL DEFAULT FALSE,
    foundation_can_view BOOLEAN NOT NULL DEFAULT FALSE,
    claims_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    auto_suspend BOOLEAN NOT NULL DEFAULT TRUE,
    suspend_after_days INTEGER NOT NULL DEFAULT 7 CHECK (suspend_after_days BETWEEN 0 AND 365),
    staff_domain VARCHAR(253),
    student_domain VARCHAR(253),
    staff_pattern VARCHAR(80) NOT NULL DEFAULT '{depan}.{belakang}',
    student_pattern VARCHAR(80) NOT NULL DEFAULT '{nomor}',
    staff_org_unit VARCHAR(400),
    student_org_unit VARCHAR(400),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id)
);

-- Akun Google yang dikelola ruang kerja ini. Kata sandi tidak pernah disimpan.
CREATE TABLE m_google_workspace.gws_accounts (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    connection_id UUID NOT NULL REFERENCES m_google_workspace.gws_connections (id) ON DELETE CASCADE,
    person_id UUID,
    kind VARCHAR(16) NOT NULL CHECK (kind IN ('STAFF', 'STUDENT', 'OTHER')),
    google_user_id VARCHAR(64) NOT NULL,
    email VARCHAR(254) NOT NULL CHECK (email = LOWER(email)),
    full_name VARCHAR(200) NOT NULL,
    org_unit_path VARCHAR(400) NOT NULL DEFAULT '/',
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'SUSPENDED')),
    origin VARCHAR(16) NOT NULL CHECK (origin IN ('CREATED', 'CLAIMED', 'LINKED')),
    -- FALSE: akun dibuat dari pengajuan dan pemiliknya belum pernah menerima kata sandi.
    password_issued BOOLEAN NOT NULL DEFAULT TRUE,
    password_reset_at TIMESTAMPTZ,
    -- Pertama kali pemilik akun terlihat sudah keluar atau lulus.
    departed_at TIMESTAMPTZ,
    -- Admin mengaktifkan lagi akun orang yang sudah keluar; jangan ditangguhkan otomatis.
    keep_active BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (connection_id, google_user_id),
    UNIQUE (email)
);
CREATE INDEX idx_gws_accounts_scope ON m_google_workspace.gws_accounts (scope_type, scope_id, full_name, id);
CREATE INDEX idx_gws_accounts_person ON m_google_workspace.gws_accounts (person_id) WHERE person_id IS NOT NULL;

-- Grup Google yang dikelola ruang kerja ini. Anggota dibaca langsung dari Google.
CREATE TABLE m_google_workspace.gws_groups (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    connection_id UUID NOT NULL REFERENCES m_google_workspace.gws_connections (id) ON DELETE CASCADE,
    google_group_id VARCHAR(64) NOT NULL,
    email VARCHAR(254) NOT NULL UNIQUE CHECK (email = LOWER(email)),
    name VARCHAR(120) NOT NULL,
    description VARCHAR(300),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (connection_id, google_group_id)
);
CREATE INDEX idx_gws_groups_scope ON m_google_workspace.gws_groups (scope_type, scope_id, name, id);

-- Pengajuan pemilik akun: alamat email baru, atau reset kata sandi yang perlu persetujuan.
CREATE TABLE m_google_workspace.gws_requests (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    kind VARCHAR(16) NOT NULL CHECK (kind IN ('CLAIM', 'RESET')),
    user_id UUID NOT NULL,
    person_id UUID NOT NULL,
    person_kind VARCHAR(16) NOT NULL CHECK (person_kind IN ('STAFF', 'STUDENT')),
    full_name VARCHAR(200) NOT NULL,
    account_id UUID REFERENCES m_google_workspace.gws_accounts (id) ON DELETE CASCADE,
    email VARCHAR(254) NOT NULL CHECK (email = LOWER(email)),
    status VARCHAR(16) NOT NULL DEFAULT 'PENDING'
        CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED', 'DONE', 'CANCELLED')),
    note VARCHAR(300),
    decided_by UUID,
    decided_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (kind = 'CLAIM' OR account_id IS NOT NULL)
);
CREATE INDEX idx_gws_requests_scope ON m_google_workspace.gws_requests (scope_type, scope_id, status, created_at DESC, id DESC);
CREATE INDEX idx_gws_requests_user ON m_google_workspace.gws_requests (user_id, created_at DESC);
CREATE INDEX idx_gws_requests_account ON m_google_workspace.gws_requests (account_id);
-- Satu pengajuan reset terbuka per akun, dan satu pengajuan alamat menunggu per orang.
CREATE UNIQUE INDEX uq_gws_requests_open_reset ON m_google_workspace.gws_requests (account_id)
    WHERE kind = 'RESET' AND status IN ('PENDING', 'APPROVED');
CREATE UNIQUE INDEX uq_gws_requests_open_claim ON m_google_workspace.gws_requests (scope_type, scope_id, person_id)
    WHERE kind = 'CLAIM' AND status = 'PENDING';
CREATE UNIQUE INDEX uq_gws_requests_claimed_email ON m_google_workspace.gws_requests (email)
    WHERE kind = 'CLAIM' AND status = 'PENDING';

DO $$
DECLARE
    table_name TEXT;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'gws_connections', 'gws_domains', 'gws_shares', 'gws_settings',
        'gws_accounts', 'gws_groups', 'gws_requests'
    ] LOOP
        EXECUTE format('ALTER TABLE m_google_workspace.%I ENABLE ROW LEVEL SECURITY', table_name);
        EXECUTE format('ALTER TABLE m_google_workspace.%I FORCE ROW LEVEL SECURITY', table_name);
        EXECUTE format(
            'CREATE POLICY tenant_isolation_%s ON m_google_workspace.%I USING (edutren_scope_allowed(scope_type, scope_id))',
            table_name, table_name
        );
    END LOOP;
END $$;

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_google_workspace TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_google_workspace TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_google_workspace TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_google_workspace
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_google_workspace
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_google_workspace TO edutren_migrator;
    END IF;
END $$;

INSERT INTO core_notification_templates (code, title_template, body_template) VALUES
    ('google_workspace.request.new', 'Pengajuan akun Google baru', '{{name}} mengajukan {{what}}.'),
    ('google_workspace.request.decided', '{{title}}', '{{message}}'),
    ('google_workspace.password.reset', 'Kata sandi Google diatur ulang', 'Kata sandi {{email}} baru saja diatur ulang {{by}}. Bila bukan Anda yang meminta, hubungi admin lembaga.'),
    ('google_workspace.accounts.departed', 'Akun Google akan ditangguhkan', '{{count}} akun milik orang yang sudah keluar atau lulus akan ditangguhkan otomatis pada {{date}}.'),
    ('google_workspace.connection.failed', 'Google Workspace bermasalah', 'Edutren tidak bisa mengelola akun Google. {{reason}}')
ON CONFLICT (code) DO NOTHING;
