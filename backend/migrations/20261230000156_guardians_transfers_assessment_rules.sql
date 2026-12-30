-- Wali murid yang lengkap, jenjang lembaga untuk mutasi, konfigurasi penilaian sekali isi, dan
-- semester pada catatan yang sebelumnya berlaku global. Non-destruktif.
SELECT set_config('app.bypass_rls', 'on', true);

-- ------------------------------------------------------------------ orang tua dan wali
ALTER TABLE core_persons ADD COLUMN IF NOT EXISTS occupation VARCHAR(120);

ALTER TABLE core_guardianships
    ADD COLUMN IF NOT EXISTS id UUID NOT NULL DEFAULT gen_random_uuid(),
    ADD COLUMN IF NOT EXISTS relation VARCHAR(12) NOT NULL DEFAULT 'WALI',
    ADD COLUMN IF NOT EXISTS is_primary BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW();

ALTER TABLE core_guardianships
    ADD CONSTRAINT core_guardianships_relation_check CHECK (relation IN ('AYAH', 'IBU', 'WALI'));

CREATE UNIQUE INDEX uq_core_guardianships_id ON core_guardianships (id);
-- Satu siswa hanya punya satu kontak utama.
CREATE UNIQUE INDEX uq_core_guardianships_primary
    ON core_guardianships (student_person_id) WHERE is_primary;

-- ------------------------------------------------------------------ jenjang lembaga
ALTER TABLE core_institution_types ADD COLUMN IF NOT EXISTS education_level VARCHAR(12);

UPDATE core_institution_types SET education_level = CASE
    WHEN code IN ('PAUD', 'TK') THEN 'PAUD'
    WHEN code IN ('SD', 'MI') THEN 'SD'
    WHEN code IN ('SMP', 'MTS') THEN 'SMP'
    WHEN code IN ('SMA', 'MA', 'SMK') THEN 'SMA'
    WHEN category = 'HIGHER_ED' THEN 'PT'
END;

-- ------------------------------------------------------------------ konfigurasi penilaian
CREATE TABLE m_academic.grd_assessment_rules (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    kind VARCHAR(20) NOT NULL
        CHECK (kind IN ('FORMATIF', 'SUMATIF_LM', 'SAS', 'SAT', 'PRAKTIK')),
    weight_pct SMALLINT NOT NULL CHECK (weight_pct BETWEEN 0 AND 100),
    kktp SMALLINT CHECK (kktp BETWEEN 0 AND 100),
    remedial_policy VARCHAR(20) NOT NULL DEFAULT 'HIGHEST'
        CHECK (remedial_policy IN ('HIGHEST', 'CAPPED_KKM', 'AVERAGE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id, kind)
);

ALTER TABLE m_academic.grd_assessment_rules ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_academic.grd_assessment_rules FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_grd_assessment_rules ON m_academic.grd_assessment_rules
    USING (edutren_scope_allowed(scope_type, scope_id));

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT SELECT, INSERT, UPDATE, DELETE ON m_academic.grd_assessment_rules TO edutren_app;
    END IF;
END $$;

-- Asesmen formatif boleh berbobot 0 (tidak masuk nilai rapor).
ALTER TABLE m_academic.grd_components DROP CONSTRAINT grd_components_weight_pct_check;
ALTER TABLE m_academic.grd_components
    ADD CONSTRAINT grd_components_weight_pct_check CHECK (weight_pct BETWEEN 0 AND 100);

-- Bobot dari konfigurasi adalah bobot jenis penilaian, dibagi rata ke semua penilaian jenis itu.
-- Baris lama tetap memakai bobotnya sendiri.
ALTER TABLE m_academic.grd_components
    ADD COLUMN IF NOT EXISTS weight_basis VARCHAR(8) NOT NULL DEFAULT 'OWN'
        CHECK (weight_basis IN ('OWN', 'KIND'));

-- Tujuan pembelajaran ditulis guru mapel; fase A sampai C (SD/MI) ikut diterima.
ALTER TABLE m_academic.grd_learning_objectives
    ADD COLUMN IF NOT EXISTS created_by_employee_id UUID;
ALTER TABLE m_academic.grd_learning_objectives DROP CONSTRAINT grd_learning_objectives_phase_check;
ALTER TABLE m_academic.grd_learning_objectives
    ADD CONSTRAINT grd_learning_objectives_phase_check CHECK (phase IN ('A', 'B', 'C', 'D', 'E', 'F'));

-- ------------------------------------------------------------------ semester catatan
-- Semester yang memuat `p_date` pada ruang kerja itu atau Yayasannya; di antara dua semester
-- (libur) dipakai semester terakhir yang sudah dimulai.
CREATE OR REPLACE FUNCTION edutren_period_at(p_scope_type text, p_scope_id uuid, p_date date)
RETURNS uuid
LANGUAGE sql
STABLE
SECURITY DEFINER
SET search_path = m_academic, public, pg_temp
AS $$
    SELECT p.id
    FROM m_academic.edu_academic_periods p
    WHERE p.starts_on <= p_date
      AND ((p.scope_type = p_scope_type AND p.scope_id = p_scope_id)
           OR (p_scope_type = 'INSTITUTION' AND p.scope_type = 'FOUNDATION'
               AND p.scope_id = (SELECT i.foundation_id FROM core_institutions i
                                 WHERE i.id = p_scope_id)))
    ORDER BY (p.ends_on >= p_date) DESC, p.starts_on DESC, p.is_active DESC, p.id
    LIMIT 1
$$;

-- Semester sebuah rombel; catatan milik rombel mengikuti semester rombelnya, bukan tanggal dibuat.
CREATE OR REPLACE FUNCTION edutren_group_period(p_group_id uuid)
RETURNS uuid
LANGUAGE sql
STABLE
SECURITY DEFINER
SET search_path = m_academic, public, pg_temp
AS $$
    SELECT period_id FROM m_academic.edu_study_groups WHERE id = p_group_id
$$;

-- `TG_ARGV[0]` = kolom tanggal catatan; tanpa argumen dipakai hari ini saat baris dibuat.
CREATE OR REPLACE FUNCTION edutren_stamp_period()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    v_date date := CURRENT_DATE;
BEGIN
    IF TG_NARGS > 0 THEN
        v_date := COALESCE((to_jsonb(NEW) ->> TG_ARGV[0])::date, CURRENT_DATE);
        NEW.period_id := edutren_period_at(NEW.scope_type, NEW.scope_id, v_date);
    ELSE
        NEW.period_id := COALESCE(
            NEW.period_id,
            edutren_group_period((to_jsonb(NEW) ->> 'study_group_id')::uuid),
            edutren_period_at(NEW.scope_type, NEW.scope_id, v_date));
    END IF;
    RETURN NEW;
END
$$;

ALTER TABLE m_employees.hr_position_assignments ADD COLUMN IF NOT EXISTS period_id UUID;
ALTER TABLE m_employees.hr_transfers ADD COLUMN IF NOT EXISTS period_id UUID;
ALTER TABLE m_students.stu_transfers ADD COLUMN IF NOT EXISTS period_id UUID;
ALTER TABLE m_elearning.lms_courses ADD COLUMN IF NOT EXISTS period_id UUID;
ALTER TABLE m_teaching_modules.cur_teaching_modules ADD COLUMN IF NOT EXISTS period_id UUID;
ALTER TABLE m_boarding.pst_halaqahs ADD COLUMN IF NOT EXISTS period_id UUID;
ALTER TABLE m_student_affairs.saf_student_orgs ADD COLUMN IF NOT EXISTS period_id UUID;
ALTER TABLE m_counseling.bk_programs ADD COLUMN IF NOT EXISTS period_id UUID;

UPDATE m_elearning.lms_courses SET period_id = edutren_group_period(study_group_id);
UPDATE m_teaching_modules.cur_teaching_modules SET period_id = edutren_group_period(study_group_id);

DO $$
DECLARE
    r record;
BEGIN
    FOR r IN
        SELECT * FROM (VALUES
            ('m_employees', 'hr_position_assignments', 'starts_on'),
            ('m_employees', 'hr_transfers', 'effective_on'),
            ('m_students', 'stu_transfers', 'effective_on'),
            ('m_elearning', 'lms_courses', NULL),
            ('m_teaching_modules', 'cur_teaching_modules', NULL),
            ('m_boarding', 'pst_halaqahs', NULL),
            ('m_student_affairs', 'saf_student_orgs', NULL),
            ('m_counseling', 'bk_programs', NULL)
        ) AS t(schema_name, table_name, date_column)
    LOOP
        EXECUTE format(
            'UPDATE %I.%I SET period_id = edutren_period_at(scope_type, scope_id, %s)
             WHERE period_id IS NULL',
            r.schema_name, r.table_name,
            CASE WHEN r.date_column IS NULL THEN 'created_at::date'
                 ELSE format('COALESCE(%I, created_at::date)', r.date_column) END);
        EXECUTE format('CREATE INDEX IF NOT EXISTS %I ON %I.%I (scope_id, period_id)',
                       'idx_' || r.table_name || '_period', r.schema_name, r.table_name);
        IF r.date_column IS NULL THEN
            EXECUTE format(
                'CREATE TRIGGER trg_stamp_period BEFORE INSERT ON %I.%I
                 FOR EACH ROW EXECUTE FUNCTION edutren_stamp_period()',
                r.schema_name, r.table_name);
        ELSE
            EXECUTE format(
                'CREATE TRIGGER trg_stamp_period BEFORE INSERT OR UPDATE OF %I ON %I.%I
                 FOR EACH ROW EXECUTE FUNCTION edutren_stamp_period(%L)',
                r.date_column, r.schema_name, r.table_name, r.date_column);
        END IF;
    END LOOP;
END $$;
