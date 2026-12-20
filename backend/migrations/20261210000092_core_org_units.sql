-- K-66 Tahap 5: unit kerja internal (Opsi B) untuk Satminkal dan penugasan.
--
-- `core_org_units` melengkapi `core_foundations`/`core_institutions`: satu baris
-- untuk yayasan, satu baris untuk setiap lembaga, dan (opsional) unit internal
-- seperti TU, prodi, asrama, atau laboratorium. Tabel ini global (public), bukan
-- tabel modul, sehingga tidak memakai `scope_type`/`scope_id`; isolasi dibaca
-- dari `foundation_id`/`institution_id` pada setiap kueri API.
--
-- Backfill bersifat idempoten: hanya membuat unit yayasan/lembaga yang belum ada,
-- tidak menimpa nama/kode yang sudah diubah pengguna, dan tidak menghapus apa pun.

CREATE TABLE IF NOT EXISTS core_org_units (
    id UUID PRIMARY KEY,
    foundation_id UUID NOT NULL REFERENCES core_foundations (id) ON DELETE CASCADE,
    -- NULL berarti unit langsung di bawah yayasan (mis. Sekretariat Yayasan).
    institution_id UUID REFERENCES core_institutions (id) ON DELETE CASCADE,
    parent_id UUID REFERENCES core_org_units (id) ON DELETE RESTRICT,
    code VARCHAR(32) NOT NULL,
    name VARCHAR(200) NOT NULL,
    kind VARCHAR(24) NOT NULL CHECK (kind IN (
        'YAYASAN', 'SEKOLAH', 'PRODI', 'TU', 'ASRAMA', 'LAB', 'LAINNYA'
    )),
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    sort_order INTEGER NOT NULL DEFAULT 0,
    notes TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_org_units_foundation_code
    ON core_org_units (foundation_id, code)
    WHERE institution_id IS NULL;
CREATE UNIQUE INDEX IF NOT EXISTS uq_org_units_institution_code
    ON core_org_units (institution_id, code)
    WHERE institution_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_org_units_foundation
    ON core_org_units (foundation_id, status);
CREATE INDEX IF NOT EXISTS idx_org_units_institution
    ON core_org_units (institution_id, status)
    WHERE institution_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_org_units_parent
    ON core_org_units (parent_id)
    WHERE parent_id IS NOT NULL;

-- Satu unit yayasan per yayasan aktif.
INSERT INTO core_org_units (id, foundation_id, institution_id, code, name, kind)
SELECT gen_random_uuid(), f.id, NULL, 'YAYASAN', f.name, 'YAYASAN'
FROM core_foundations f
WHERE f.deleted_at IS NULL
  AND NOT EXISTS (
      SELECT 1 FROM core_org_units u
      WHERE u.foundation_id = f.id AND u.institution_id IS NULL AND u.code = 'YAYASAN'
  );

-- Satu unit per lembaga aktif. Jenis mengikuti kategori lembaga; nama mengikuti
-- nama lembaga saat migrasi dijalankan (perubahan nama sesudahnya tidak menimpa).
INSERT INTO core_org_units (id, foundation_id, institution_id, code, name, kind)
SELECT gen_random_uuid(),
       i.foundation_id,
       i.id,
       'LEMBAGA',
       i.name,
       CASE WHEN upper(i.category) = 'HIGHER_ED' THEN 'PRODI' ELSE 'SEKOLAH' END
FROM core_institutions i
WHERE i.foundation_id IS NOT NULL
  AND i.deleted_at IS NULL
  AND NOT EXISTS (
      SELECT 1 FROM core_org_units u
      WHERE u.institution_id = i.id AND u.code = 'LEMBAGA'
  );
