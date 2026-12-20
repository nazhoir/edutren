-- K-64: satu NIK = satu orang dalam satu yayasan.
--
-- Sebelumnya `edutren_ensure_person` mencari profil orang per pemilik skala:
-- pencarian dari konteks lembaga memakai `owner_institution_id` sehingga NIK yang
-- sudah ada di Yayasan dapat dibuat ulang sebagai orang milik lembaga. Fungsi ini
-- menormalkan kepemilikan ke yayasan induk dan mencari profil lintas lembaga dalam
-- yayasan yang sama, sehingga pegawai dan siswa yang sama tetap berbagi satu baris
-- `core_persons` (BR-IDN-01).
CREATE OR REPLACE FUNCTION edutren_ensure_person(
    p_id UUID,
    p_foundation UUID,
    p_institution UUID,
    p_nik TEXT,
    p_full_name TEXT,
    p_birth_date DATE,
    p_birth_place TEXT,
    p_gender TEXT
) RETURNS UUID
LANGUAGE plpgsql AS $$
DECLARE
    existing UUID;
    resolved_foundation UUID;
BEGIN
    -- Kepemilikan mengikuti yayasan induk lembaga; lembaga tanpa yayasan tetap
    -- memakai kepemilikan lembaga seperti sebelumnya.
    resolved_foundation := COALESCE(
        p_foundation,
        (SELECT foundation_id FROM core_institutions WHERE id = p_institution)
    );

    IF resolved_foundation IS NOT NULL THEN
        SELECT id INTO existing
        FROM core_persons
        WHERE nik = p_nik
          AND deleted_at IS NULL
          AND (
                owner_foundation_id = resolved_foundation
                OR owner_institution_id IN (
                    SELECT id FROM core_institutions
                    WHERE foundation_id = resolved_foundation
                )
          )
        ORDER BY (owner_foundation_id = resolved_foundation) DESC, created_at
        LIMIT 1;
    ELSE
        SELECT id INTO existing
        FROM core_persons
        WHERE nik = p_nik
          AND deleted_at IS NULL
          AND owner_institution_id = p_institution
        LIMIT 1;
    END IF;

    IF existing IS NOT NULL THEN
        RETURN existing;
    END IF;

    INSERT INTO core_persons
        (id, owner_foundation_id, owner_institution_id, nik, full_name,
         birth_date, birth_place, gender)
    VALUES
        (p_id,
         resolved_foundation,
         CASE WHEN resolved_foundation IS NULL THEN p_institution END,
         p_nik, p_full_name,
         p_birth_date, NULLIF(p_birth_place, ''), NULLIF(p_gender, ''))
    ON CONFLICT DO NOTHING;

    IF resolved_foundation IS NOT NULL THEN
        SELECT id INTO existing
        FROM core_persons
        WHERE nik = p_nik
          AND deleted_at IS NULL
          AND (
                owner_foundation_id = resolved_foundation
                OR owner_institution_id IN (
                    SELECT id FROM core_institutions
                    WHERE foundation_id = resolved_foundation
                )
          )
        ORDER BY (owner_foundation_id = resolved_foundation) DESC, created_at
        LIMIT 1;
    ELSE
        SELECT id INTO existing
        FROM core_persons
        WHERE nik = p_nik
          AND deleted_at IS NULL
          AND owner_institution_id = p_institution
        LIMIT 1;
    END IF;

    RETURN existing;
END $$;

-- Backfill: pindahkan orang milik lembaga ke yayasan induknya bila belum ada
-- baris yayasan dengan NIK yang sama.
UPDATE core_persons p
SET owner_foundation_id = i.foundation_id,
    owner_institution_id = NULL
FROM core_institutions i
WHERE p.owner_institution_id = i.id
  AND p.owner_foundation_id IS NULL
  AND p.deleted_at IS NULL
  AND i.foundation_id IS NOT NULL
  AND NOT EXISTS (
      SELECT 1
      FROM core_persons q
      WHERE q.deleted_at IS NULL
        AND q.owner_foundation_id = i.foundation_id
        AND q.nik = p.nik
  );

-- Penggabungan duplikat warisan: baris orang milik lembaga yang NIK-nya sudah
-- dimiliki baris yayasan. Relasi dipindahkan ke baris yayasan, peran ganda
-- dilewati, lalu baris lembaga ditandai terhapus (bukan dihapus keras agar
-- jejak audit tetap ada).
DROP TABLE IF EXISTS edutren_person_merge;
CREATE TEMP TABLE edutren_person_merge AS
SELECT p.id AS institution_person,
       q.id AS foundation_person
FROM core_persons p
JOIN core_institutions i ON i.id = p.owner_institution_id
JOIN core_persons q
  ON q.owner_foundation_id = i.foundation_id
 AND q.nik = p.nik
 AND q.deleted_at IS NULL
WHERE p.owner_foundation_id IS NULL
  AND p.deleted_at IS NULL
  AND i.foundation_id IS NOT NULL;

-- Peran aktif yang sudah ada pada baris yayasan dibuang agar indeks unik
-- `uq_person_roles_active` tidak dilanggar saat dipindahkan.
DELETE FROM core_person_roles r
USING edutren_person_merge m
WHERE r.person_id = m.institution_person
  AND r.valid_to IS NULL
  AND EXISTS (
      SELECT 1
      FROM core_person_roles t
      WHERE t.person_id = m.foundation_person
        AND t.role = r.role
        AND t.scope_id = r.scope_id
        AND t.valid_to IS NULL
  );

UPDATE core_person_roles r
SET person_id = m.foundation_person
FROM edutren_person_merge m
WHERE r.person_id = m.institution_person;

-- Relasi orang: buang relasi yang menjadi duplikat atau menunjuk dirinya sendiri
-- (relasi rekonsiliasi NIK antara baris lembaga dan baris yayasan), lalu
-- pindahkan sisanya.
DELETE FROM core_person_links l
USING edutren_person_merge m
WHERE (l.left_person_id = m.institution_person AND l.right_person_id = m.foundation_person)
   OR (l.right_person_id = m.institution_person AND l.left_person_id = m.foundation_person);

DELETE FROM core_person_links l
USING edutren_person_merge m
WHERE l.left_person_id = m.institution_person
  AND EXISTS (
      SELECT 1
      FROM core_person_links t
      WHERE t.left_person_id = m.foundation_person
        AND t.right_person_id = l.right_person_id
  );

UPDATE core_person_links l
SET left_person_id = m.foundation_person
FROM edutren_person_merge m
WHERE l.left_person_id = m.institution_person;

UPDATE core_person_links l
SET right_person_id = m.foundation_person
FROM edutren_person_merge m
WHERE l.right_person_id = m.institution_person;

UPDATE core_persons p
SET deleted_at = now()
FROM edutren_person_merge m
WHERE p.id = m.institution_person;

DROP TABLE edutren_person_merge;
