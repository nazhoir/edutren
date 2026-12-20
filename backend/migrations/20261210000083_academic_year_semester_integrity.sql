-- Integritas tahun ajaran & semester (audit 1797565100):
--  * satu tahun ajaran ACTIVE per ruang kerja (aktivasi lewat POST /academic/years/{id}/activate);
--  * satu semester (GANJIL/GENAP) per tahun ajaran, sehingga semester tidak dobel.
-- Baris lama tanpa `academic_year_id` tidak terpengaruh (indeks parsial).

CREATE UNIQUE INDEX IF NOT EXISTS uq_edu_academic_year_active
    ON m_academic.edu_academic_years (scope_id)
    WHERE status = 'ACTIVE';

CREATE UNIQUE INDEX IF NOT EXISTS uq_edu_academic_period_year_semester
    ON m_academic.edu_academic_periods (scope_id, academic_year_id, semester)
    WHERE academic_year_id IS NOT NULL AND semester IS NOT NULL;
