-- T-280: taksonomi jenis lembaga terkontrol + kapabilitas operasional per lembaga.
-- Kategori tetap lima (termasuk DINIYAH dari migrasi 000025); jenis memetakan ke kategori.

CREATE TABLE core_institution_types (
    code VARCHAR(40) PRIMARY KEY,
    category VARCHAR(20) NOT NULL
        CHECK (category IN ('FORMAL', 'PESANTREN', 'DINIYAH', 'NON_FORMAL', 'HIGHER_ED')),
    label VARCHAR(80) NOT NULL,
    sort SMALLINT NOT NULL DEFAULT 0
);

INSERT INTO core_institution_types (code, category, label, sort) VALUES
    ('PAUD', 'FORMAL', 'PAUD', 10),
    ('TK', 'FORMAL', 'Taman Kanak-kanak', 20),
    ('SD', 'FORMAL', 'Sekolah Dasar', 30),
    ('MI', 'FORMAL', 'Madrasah Ibtidaiyah', 40),
    ('SMP', 'FORMAL', 'Sekolah Menengah Pertama', 50),
    ('MTS', 'FORMAL', 'Madrasah Tsanawiyah', 60),
    ('SMA', 'FORMAL', 'Sekolah Menengah Atas', 70),
    ('MA', 'FORMAL', 'Madrasah Aliyah', 80),
    ('SMK', 'FORMAL', 'Sekolah Menengah Kejuruan', 90),
    ('PONDOK_SALAF', 'PESANTREN', 'Pondok Pesantren Salafiyah', 100),
    ('PONDOK_MODERN', 'PESANTREN', 'Pondok Pesantren Modern', 110),
    ('DINIYAH', 'PESANTREN', 'Madrasah Diniyah', 120),
    ('LKP_KURSUS', 'NON_FORMAL', 'Lembaga Kursus dan Pelatihan', 130),
    ('PKBM', 'NON_FORMAL', 'Pusat Kegiatan Belajar Masyarakat', 140),
    ('BIMBEL', 'NON_FORMAL', 'Bimbingan Belajar', 150),
    ('PELATIHAN', 'NON_FORMAL', 'Lembaga Pelatihan Kerja', 160),
    ('UNIVERSITAS', 'HIGHER_ED', 'Universitas', 170),
    ('INSTITUT', 'HIGHER_ED', 'Institut', 180),
    ('SEKOLAH_TINGGI', 'HIGHER_ED', 'Sekolah Tinggi', 190),
    ('POLITEKNIK', 'HIGHER_ED', 'Politeknik', 200),
    ('AKADEMI', 'HIGHER_ED', 'Akademi', 210),
    ('MAHAD_ALY', 'HIGHER_ED', 'Ma''had Aly', 220);

-- Kapabilitas operasional (boarding, vocational, siakad_pt, ...). Satu baris per
-- ruang kerja; yayasan dapat menandai kapabilitas bersama lewat scope FOUNDATION.
CREATE TABLE core_institution_capabilities (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    capability VARCHAR(40) NOT NULL CHECK (capability ~ '^[a-z][a-z0-9_]{1,39}$'),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id, capability)
);

CREATE INDEX idx_institution_capabilities_scope
    ON core_institution_capabilities (scope_type, scope_id);

ALTER TABLE core_institution_capabilities ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_institution_capabilities FORCE ROW LEVEL SECURITY;
DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies
        WHERE schemaname = 'public'
          AND tablename = 'core_institution_capabilities'
          AND policyname = 'tenant_isolation_core_institution_capabilities'
    ) THEN
        CREATE POLICY tenant_isolation_core_institution_capabilities
            ON core_institution_capabilities
            USING (postren_scope_allowed(scope_type, scope_id))
            WITH CHECK (postren_scope_allowed(scope_type, scope_id));
    END IF;
END $$;

-- sub_type lama dinormalkan; nilai validasi terhadap core_institution_types di kode
-- agar lembaga lama tidak gagal migrasi.
UPDATE core_institutions SET sub_type = UPPER(BTRIM(sub_type)) WHERE sub_type IS NOT NULL;
UPDATE core_institutions SET sub_type = NULL WHERE sub_type = '';
