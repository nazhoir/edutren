-- T-251: kebijakan berbagi data antar ruang kerja dengan persetujuan dua sisi.
-- Satu baris = satu izin dataset dari pemilik data ke penerima. Izin hanya
-- berlaku bila KEDUA sisi menyetujui, belum dicabut, dan masih dalam masa
-- berlaku. Pencabutan (oleh salah satu sisi) berlaku seketika.
CREATE TABLE core_sharing_policies (
    id UUID PRIMARY KEY,
    -- Id dataset mengikuti manifest modul (`students.directory`, …).
    dataset_id VARCHAR(80) NOT NULL,
    owner_scope_type VARCHAR(20) NOT NULL CHECK (owner_scope_type IN ('FOUNDATION', 'INSTITUTION')),
    owner_scope_id UUID NOT NULL,
    grantee_scope_type VARCHAR(20) NOT NULL CHECK (grantee_scope_type IN ('FOUNDATION', 'INSTITUTION')),
    grantee_scope_id UUID NOT NULL,
    mode VARCHAR(20) NOT NULL CHECK (mode IN ('AGGREGATE', 'READ', 'READ_WRITE')),
    -- Kolom yang dimasker pada hasil baca (nama kolom dataset, bukan tabel).
    mask_columns TEXT[] NOT NULL DEFAULT '{}',
    -- Filter baris opsional dalam bentuk JSON (`{"column": "nilai"}`) — hanya
    -- kolom yang dideklarasikan dataset yang dihormati gateway.
    row_filter JSONB,
    valid_from TIMESTAMPTZ,
    valid_until TIMESTAMPTZ,
    owner_approved_at TIMESTAMPTZ,
    owner_approved_by UUID REFERENCES core_users (id),
    grantee_approved_at TIMESTAMPTZ,
    grantee_approved_by UUID REFERENCES core_users (id),
    revoked_at TIMESTAMPTZ,
    revoked_by UUID REFERENCES core_users (id),
    created_by UUID REFERENCES core_users (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_sharing_policies_pair UNIQUE (
        dataset_id, owner_scope_type, owner_scope_id, grantee_scope_type, grantee_scope_id
    ),
    CONSTRAINT ck_sharing_policies_sides CHECK (
        owner_scope_type <> grantee_scope_type OR owner_scope_id <> grantee_scope_id
    )
);

CREATE INDEX idx_sharing_policies_grantee
    ON core_sharing_policies (grantee_scope_type, grantee_scope_id, dataset_id);
CREATE INDEX idx_sharing_policies_owner
    ON core_sharing_policies (owner_scope_type, owner_scope_id, dataset_id);

ALTER TABLE core_sharing_policies ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_sharing_policies FORCE ROW LEVEL SECURITY;
-- Kedua sisi melihat baris yang menyebutnya; pihak lain tidak.
CREATE POLICY tenant_isolation_sharing_policies ON core_sharing_policies
    USING (
        postren_scope_allowed(owner_scope_type, owner_scope_id)
        OR postren_scope_allowed(grantee_scope_type, grantee_scope_id)
    );

-- T-252: log akses append-only. Tidak ada kebijakan UPDATE/DELETE sehingga
-- baris tidak dapat diubah atau dihapus lewat peran aplikasi.
CREATE TABLE core_sharing_access_log (
    id UUID PRIMARY KEY,
    dataset_id VARCHAR(80) NOT NULL,
    policy_id UUID REFERENCES core_sharing_policies (id),
    owner_scope_type VARCHAR(20) NOT NULL,
    owner_scope_id UUID NOT NULL,
    grantee_scope_type VARCHAR(20) NOT NULL,
    grantee_scope_id UUID NOT NULL,
    actor_user_id UUID REFERENCES core_users (id),
    mode VARCHAR(20) NOT NULL,
    row_count INTEGER NOT NULL,
    masked_columns TEXT[] NOT NULL DEFAULT '{}',
    ip_address INET,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_sharing_access_log_owner
    ON core_sharing_access_log (owner_scope_type, owner_scope_id, created_at DESC);
CREATE INDEX idx_sharing_access_log_grantee
    ON core_sharing_access_log (grantee_scope_type, grantee_scope_id, created_at DESC);

ALTER TABLE core_sharing_access_log ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_sharing_access_log FORCE ROW LEVEL SECURITY;
CREATE POLICY append_sharing_access_log ON core_sharing_access_log
    FOR INSERT
    WITH CHECK (TRUE);
CREATE POLICY read_sharing_access_log ON core_sharing_access_log
    FOR SELECT
    USING (
        postren_scope_allowed(owner_scope_type, owner_scope_id)
        OR postren_scope_allowed(grantee_scope_type, grantee_scope_id)
    );

-- Migrasi JSON lama `core_foundation_institution_links.sharing_policy`:
-- relasi yang sudah ACTIVE berarti kedua pihak sudah menyetujui, jadi dua tanda
-- centang terisi. Penanda lama (bukan tabel baru) tetap disimpan sebagai riwayat.
SELECT set_config('app.bypass_rls', 'on', true);

INSERT INTO core_sharing_policies (
    id, dataset_id, owner_scope_type, owner_scope_id, grantee_scope_type,
    grantee_scope_id, mode, owner_approved_at, owner_approved_by,
    grantee_approved_at, grantee_approved_by, created_by
)
SELECT gen_random_uuid(),
       d.dataset_id,
       'INSTITUTION',
       l.institution_id,
       'FOUNDATION',
       l.foundation_id,
       'READ',
       COALESCE(l.linked_at, l.created_at),
       l.approved_by_user_id,
       COALESCE(l.linked_at, l.created_at),
       l.approved_by_user_id,
       l.initiated_by_user_id
FROM core_foundation_institution_links l
CROSS JOIN LATERAL (
    VALUES
        ('students.directory', COALESCE((l.sharing_policy ->> 'share_person_directory')::boolean, false)),
        ('employees.directory', COALESCE((l.sharing_policy ->> 'share_person_directory')::boolean, false)),
        ('invoicing.receivable_summary', COALESCE((l.sharing_policy ->> 'share_finance_reports')::boolean, false))
) AS d(dataset_id, enabled)
WHERE l.status = 'ACTIVE'
  AND d.enabled
  AND l.approved_by_user_id IS NOT NULL;
