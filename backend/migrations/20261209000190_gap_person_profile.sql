-- Penutupan gap Fase 1-3: satu profil orang lintas modul.
-- Employee, student, dan applicant dengan NIK+scope sama harus menunjuk core_persons
-- yang sama (BR-IDN-01). Fungsi ini menghindari duplikasi logika di tiga modul.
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
BEGIN
    SELECT id INTO existing
    FROM core_persons
    WHERE nik = p_nik
      AND deleted_at IS NULL
      AND CASE
            WHEN p_foundation IS NOT NULL THEN owner_foundation_id = p_foundation
            ELSE owner_institution_id = p_institution
          END
    LIMIT 1;
    IF existing IS NOT NULL THEN
        RETURN existing;
    END IF;

    INSERT INTO core_persons
        (id, owner_foundation_id, owner_institution_id, nik, full_name,
         birth_date, birth_place, gender)
    VALUES
        (p_id, p_foundation, p_institution, p_nik, p_full_name,
         p_birth_date, NULLIF(p_birth_place, ''), NULLIF(p_gender, ''))
    ON CONFLICT DO NOTHING;

    SELECT id INTO existing
    FROM core_persons
    WHERE nik = p_nik
      AND deleted_at IS NULL
      AND CASE
            WHEN p_foundation IS NOT NULL THEN owner_foundation_id = p_foundation
            ELSE owner_institution_id = p_institution
          END
    LIMIT 1;
    RETURN existing;
END $$;