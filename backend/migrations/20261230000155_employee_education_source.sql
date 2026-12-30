-- Nama sekolah/PT pada riwayat pendidikan, dan "pendidikan terakhir" yang selalu diturunkan dari
-- riwayat itu. Non-destruktif: pegawai tanpa riwayat (mis. hasil impor) tidak berubah.
SELECT set_config('app.bypass_rls', 'on', true);

ALTER TABLE m_employees.mod_employee_educations
    ADD COLUMN IF NOT EXISTS school_name VARCHAR(200);

ALTER TABLE m_recruitment.mod_applicants
    ADD COLUMN IF NOT EXISTS last_school_name VARCHAR(200);

CREATE OR REPLACE FUNCTION m_employees.education_rank(p_level text)
RETURNS integer
LANGUAGE sql
IMMUTABLE
AS $$
    SELECT CASE
        WHEN upper(p_level) ~ '\mS3\M' THEN 9
        WHEN upper(p_level) ~ '\mS2\M' THEN 8
        WHEN upper(p_level) ~ '\m(S1|D4)\M' THEN 7
        WHEN upper(p_level) ~ '\mD3\M' THEN 6
        WHEN upper(p_level) ~ '\mD2\M' THEN 5
        WHEN upper(p_level) ~ '\mD1\M' THEN 4
        WHEN upper(p_level) ~ '^\s*(SMA|SMK|MA|SLTA|PESANTREN)' THEN 3
        WHEN upper(p_level) ~ '^\s*(SMP|MTS|SLTP)' THEN 2
        WHEN upper(p_level) ~ '^\s*(SD|MI)' THEN 1
        ELSE 0
    END
$$;

CREATE OR REPLACE FUNCTION m_employees.sync_last_education()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    v_employee uuid := CASE WHEN TG_OP = 'DELETE' THEN OLD.employee_id ELSE NEW.employee_id END;
BEGIN
    UPDATE m_employees.mod_employees e
    SET education = (
        SELECT h.level
        FROM m_employees.mod_employee_educations h
        WHERE h.employee_id = v_employee
        ORDER BY m_employees.education_rank(h.level) DESC, h.year_out DESC
        LIMIT 1
    )
    WHERE e.id = v_employee;
    RETURN NULL;
END
$$;

DROP TRIGGER IF EXISTS trg_sync_last_education ON m_employees.mod_employee_educations;
CREATE TRIGGER trg_sync_last_education
    AFTER INSERT OR UPDATE OR DELETE ON m_employees.mod_employee_educations
    FOR EACH ROW EXECUTE FUNCTION m_employees.sync_last_education();

UPDATE m_employees.mod_employees e
SET education = h.level
FROM (
    SELECT DISTINCT ON (employee_id) employee_id, level
    FROM m_employees.mod_employee_educations
    ORDER BY employee_id, m_employees.education_rank(level) DESC, year_out DESC
) h
WHERE h.employee_id = e.id AND e.education IS DISTINCT FROM h.level;

-- Jenis GTK dan kategori tenaga kerja menyatakan hal yang sama; isi yang kosong dari pasangannya.
UPDATE m_employees.mod_employees
SET workforce_category = CASE gtk_type WHEN 'GURU' THEN 'PENDIDIK' ELSE 'TENAGA_KEPENDIDIKAN' END
WHERE workforce_category IS NULL AND gtk_type IN ('GURU', 'TENDIK');

UPDATE m_employees.mod_employees
SET gtk_type = CASE workforce_category WHEN 'PENDIDIK' THEN 'GURU' ELSE 'TENDIK' END
WHERE gtk_type IS NULL AND workforce_category IN ('PENDIDIK', 'TENAGA_KEPENDIDIKAN');
