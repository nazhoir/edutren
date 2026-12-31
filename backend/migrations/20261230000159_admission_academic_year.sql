-- Gelombang SPMB menyebut tahun ajaran masuk. Non-destruktif.
SELECT set_config('app.bypass_rls', 'on', true);

ALTER TABLE m_students.ppdb_waves
    ADD COLUMN academic_year_id UUID
        REFERENCES m_academic.edu_academic_years (id) ON DELETE SET NULL;
CREATE INDEX idx_ppdb_waves_academic_year ON m_students.ppdb_waves (academic_year_id);

-- Tahun ajaran terdekat yang mulai setelah pendaftaran dibuka; lembaga memakai tahun ajaran
-- Yayasannya bila ada.
CREATE FUNCTION edutren_admission_year(p_scope_type TEXT, p_scope_id UUID, p_opens_on DATE)
RETURNS UUID LANGUAGE sql STABLE AS $$
    SELECT y.id
    FROM m_academic.edu_academic_years y
    WHERE y.starts_on > p_opens_on
      AND ((y.scope_type = p_scope_type AND y.scope_id = p_scope_id)
           OR (p_scope_type = 'INSTITUTION' AND y.scope_type = 'FOUNDATION'
               AND y.scope_id = (SELECT i.foundation_id FROM core_institutions i
                                 WHERE i.id = p_scope_id)))
    ORDER BY y.starts_on, y.id
    LIMIT 1
$$;

UPDATE m_students.ppdb_waves
SET academic_year_id = edutren_admission_year(scope_type::text, scope_id, opens_on);
