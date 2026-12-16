-- T-253: federasi lintas instance. Kepercayaan dua arah memakai kunci bersama
-- per peer; hanya hash SHA-256 yang disimpan. Kebijakan berbagi tetap ditegakkan
-- di sisi pemilik data (tabel `fed_*` hanya menambah izin untuk instance lain).

CREATE TABLE fed_peers (
    id UUID PRIMARY KEY,
    name VARCHAR(120) NOT NULL,
    base_url VARCHAR(300) NOT NULL,
    secret_hash VARCHAR(64) NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'ACTIVE'
        CHECK (status IN ('ACTIVE', 'REVOKED')),
    created_by UUID REFERENCES core_users (id),
    last_seen_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (base_url)
);

-- Izin dataset yang diberikan pemilik data kepada satu peer. Pencabutan
-- berlaku seketika (`revoked_at`), bukan menunggu sinkronisasi.
CREATE TABLE fed_dataset_grants (
    id UUID PRIMARY KEY,
    peer_id UUID NOT NULL REFERENCES fed_peers (id) ON DELETE CASCADE,
    dataset_id VARCHAR(80) NOT NULL,
    owner_scope_type VARCHAR(20) NOT NULL
        CHECK (owner_scope_type IN ('FOUNDATION', 'INSTITUTION')),
    owner_scope_id UUID NOT NULL,
    mode VARCHAR(20) NOT NULL
        CHECK (mode IN ('AGGREGATE', 'READ')),
    mask_columns TEXT[] NOT NULL DEFAULT '{}',
    status VARCHAR(20) NOT NULL DEFAULT 'ACTIVE'
        CHECK (status IN ('ACTIVE', 'REVOKED')),
    created_by UUID REFERENCES core_users (id),
    revoked_by UUID REFERENCES core_users (id),
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (peer_id, dataset_id, owner_scope_type, owner_scope_id)
);

CREATE INDEX idx_fed_grants_peer ON fed_dataset_grants (peer_id, dataset_id);
CREATE INDEX idx_fed_grants_owner ON fed_dataset_grants (owner_scope_type, owner_scope_id);

ALTER TABLE fed_dataset_grants ENABLE ROW LEVEL SECURITY;
ALTER TABLE fed_dataset_grants FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_fed_grants ON fed_dataset_grants
    USING (edutren_scope_allowed(owner_scope_type, owner_scope_id));

-- Log baca lintas instance. Ditulis hanya lewat transaksi sistem (bypass RLS),
-- sehingga kebijakan di bawah menutup jalur baca biasa: log tidak dapat diubah
-- atau dihapus oleh tenant.
CREATE TABLE fed_access_log (
    id UUID PRIMARY KEY,
    peer_id UUID NOT NULL REFERENCES fed_peers (id),
    grant_id UUID NOT NULL REFERENCES fed_dataset_grants (id),
    dataset_id VARCHAR(80) NOT NULL,
    owner_scope_type VARCHAR(20) NOT NULL,
    owner_scope_id UUID NOT NULL,
    mode VARCHAR(20) NOT NULL,
    row_count INTEGER NOT NULL,
    masked_columns TEXT[] NOT NULL DEFAULT '{}',
    ip_address INET,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_fed_access_log_peer ON fed_access_log (peer_id, created_at);
CREATE INDEX idx_fed_access_log_dataset ON fed_access_log (dataset_id, created_at);

ALTER TABLE fed_access_log ENABLE ROW LEVEL SECURITY;
ALTER TABLE fed_access_log FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_fed_access_log ON fed_access_log
    USING (edutren_scope_allowed(owner_scope_type, owner_scope_id));
