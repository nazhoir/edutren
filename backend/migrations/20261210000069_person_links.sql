-- T-255: tautan identitas lintas ruang kerja untuk rekonsiliasi saat bergabung
-- ke yayasan. Tautan TIDAK memindahkan kepemilikan profil (K-22/BR-ORG-05);
-- `core_persons.owner_*` tetap milik ruang kerja asal.

CREATE TABLE core_person_links (
    id UUID PRIMARY KEY,
    left_person_id UUID NOT NULL REFERENCES core_persons (id) ON DELETE CASCADE,
    right_person_id UUID NOT NULL REFERENCES core_persons (id) ON DELETE CASCADE,
    left_scope_type VARCHAR(20) NOT NULL
        CHECK (left_scope_type IN ('FOUNDATION', 'INSTITUTION')),
    left_scope_id UUID NOT NULL,
    right_scope_type VARCHAR(20) NOT NULL
        CHECK (right_scope_type IN ('FOUNDATION', 'INSTITUTION')),
    right_scope_id UUID NOT NULL,
    match_basis VARCHAR(20) NOT NULL DEFAULT 'NIK',
    status VARCHAR(20) NOT NULL DEFAULT 'PROPOSED'
        CHECK (status IN ('PROPOSED', 'CONFIRMED', 'REJECTED')),
    created_by UUID REFERENCES core_users (id),
    confirmed_by UUID REFERENCES core_users (id),
    confirmed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (left_person_id <> right_person_id)
);

CREATE UNIQUE INDEX uq_person_links_pair
    ON core_person_links (left_person_id, right_person_id);
CREATE INDEX idx_person_links_left ON core_person_links (left_scope_type, left_scope_id);
CREATE INDEX idx_person_links_right ON core_person_links (right_scope_type, right_scope_id);

ALTER TABLE core_person_links ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_person_links FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_person_links ON core_person_links
    USING (
        postren_scope_allowed(left_scope_type, left_scope_id)
        OR postren_scope_allowed(right_scope_type, right_scope_id)
    );
