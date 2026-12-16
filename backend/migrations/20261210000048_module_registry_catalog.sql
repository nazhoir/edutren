-- T-210: registri katalog modul dari manifest (dokumen 10 §3.2) dan perluasan
-- core_workspace_modules untuk versi/status/kebijakan data per ruang kerja.

CREATE TABLE core_module_catalog (
    module_id TEXT PRIMARY KEY CHECK (module_id ~ '^[a-z][a-z0-9_]{1,39}$'),
    kind TEXT NOT NULL CHECK (kind IN ('domain', 'platform', 'connector')),
    publisher TEXT NOT NULL,
    category TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE core_module_versions (
    module_id TEXT NOT NULL REFERENCES core_module_catalog (module_id) ON DELETE CASCADE,
    version TEXT NOT NULL,
    manifest JSONB NOT NULL,
    package_sha256 TEXT,
    signature TEXT,
    status TEXT NOT NULL DEFAULT 'AVAILABLE'
        CHECK (status IN ('AVAILABLE', 'DEPRECATED', 'YANKED')),
    published_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (module_id, version)
);

CREATE TABLE core_instance_modules (
    module_id TEXT PRIMARY KEY REFERENCES core_module_catalog (module_id) ON DELETE CASCADE,
    installed_version TEXT,
    state TEXT NOT NULL DEFAULT 'INSTALLED'
        CHECK (state IN ('INSTALLED', 'UPGRADING', 'FAILED')),
    runtime_model TEXT,
    schema_name TEXT,
    installed_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    installed_by UUID REFERENCES core_users (id)
);

-- is_enabled lama tetap menjadi sumber perilaku; state adalah metadata transisi
-- satu rilis (dokumen 10 §3.2) sampai lifecycle manager (T-213) memakainya.
ALTER TABLE core_workspace_modules
    ADD COLUMN installed_version TEXT,
    ADD COLUMN state TEXT NOT NULL DEFAULT 'ACTIVE'
        CHECK (state IN ('INSTALLING', 'ACTIVE', 'INACTIVE', 'ARCHIVED', 'PURGED', 'FAILED')),
    ADD COLUMN data_policy TEXT NOT NULL DEFAULT 'DEACTIVATE'
        CHECK (data_policy IN ('DEACTIVATE', 'ARCHIVE', 'PURGE')),
    ADD COLUMN settings JSONB NOT NULL DEFAULT '{}';
