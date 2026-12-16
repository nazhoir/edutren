-- Dukungan 1 mapel dalam 1 kelas dengan pembagian siswa per guru (rapor & peringkat tetap 1 kelas)
-- serta jadwal bergantian / siklus fleksibel (mingguan, siklus N pekan, atau tanggal spesifik).

-- 1) Pembagian kelompok siswa di dalam 1 rombel per penugasan mengajar (guru + mapel + rombel).
ALTER TABLE edu_teaching_assignments
    ADD COLUMN IF NOT EXISTS group_label VARCHAR(40);

CREATE TABLE IF NOT EXISTS edu_teaching_group_members (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    assignment_id UUID NOT NULL REFERENCES edu_teaching_assignments (id) ON DELETE CASCADE,
    -- Rujukan logis ke mod_students.id (divalidasi lewat keanggotaan rombel / mod-academic).
    student_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (assignment_id, student_id)
);

CREATE INDEX IF NOT EXISTS idx_edu_teaching_group_members_assignment
    ON edu_teaching_group_members (assignment_id);
CREATE INDEX IF NOT EXISTS idx_edu_teaching_group_members_student
    ON edu_teaching_group_members (student_id);

ALTER TABLE edu_teaching_group_members ENABLE ROW LEVEL SECURITY;
ALTER TABLE edu_teaching_group_members FORCE ROW LEVEL SECURITY;
DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies
        WHERE schemaname = 'public'
          AND tablename = 'edu_teaching_group_members'
          AND policyname = 'tenant_isolation_edu_teaching_group_members'
    ) THEN
        CREATE POLICY tenant_isolation_edu_teaching_group_members ON edu_teaching_group_members
            USING (postren_scope_allowed(scope_type, scope_id));
    END IF;
END $$;

-- 2) Keterkaitan jadwal dengan penugasan & pola jadwal fleksibel (setiap pekan, siklus N pekan, atau tanggal tertentu).
ALTER TABLE edu_schedules
    ADD COLUMN IF NOT EXISTS assignment_id UUID REFERENCES edu_teaching_assignments (id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS schedule_mode VARCHAR(16) NOT NULL DEFAULT 'EVERY_WEEK'
        CHECK (schedule_mode IN ('EVERY_WEEK', 'CYCLE', 'CUSTOM_DATES')),
    ADD COLUMN IF NOT EXISTS cycle_length SMALLINT NOT NULL DEFAULT 1
        CHECK (cycle_length BETWEEN 1 AND 52),
    ADD COLUMN IF NOT EXISTS active_weeks JSONB NOT NULL DEFAULT '[1]'::jsonb,
    ADD COLUMN IF NOT EXISTS cycle_anchor_date DATE,
    ADD COLUMN IF NOT EXISTS specific_dates JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN IF NOT EXISTS week_label VARCHAR(60);

ALTER TABLE edu_schedules
    DROP CONSTRAINT IF EXISTS chk_edu_schedules_active_weeks_array,
    ADD CONSTRAINT chk_edu_schedules_active_weeks_array
        CHECK (jsonb_typeof(active_weeks) = 'array'),
    DROP CONSTRAINT IF EXISTS chk_edu_schedules_specific_dates_array,
    ADD CONSTRAINT chk_edu_schedules_specific_dates_array
        CHECK (jsonb_typeof(specific_dates) = 'array');

CREATE INDEX IF NOT EXISTS idx_edu_schedules_assignment ON edu_schedules (assignment_id);

-- Ganti constraint EXCLUDE lama agar mendukung:
--   - Kasus 1: dua guru di jam & kelas yang sama selama anggota siswanya di edu_teaching_group_members saling lepas
--   - Kasus 2: dua mapel (atau satu guru beda kelas) di jam yang sama selama pola pekan / tanggal aktifnya saling lepas
ALTER TABLE edu_schedules DROP CONSTRAINT IF EXISTS ex_edu_schedule_teacher;
ALTER TABLE edu_schedules DROP CONSTRAINT IF EXISTS ex_edu_schedule_group;

CREATE OR REPLACE FUNCTION edu_gcd(a INTEGER, b INTEGER) RETURNS INTEGER
LANGUAGE plpgsql IMMUTABLE AS $$
DECLARE
    x INTEGER := ABS(COALESCE(a, 1));
    y INTEGER := ABS(COALESCE(b, 1));
    t INTEGER;
BEGIN
    IF x = 0 THEN RETURN GREATEST(y, 1); END IF;
    IF y = 0 THEN RETURN GREATEST(x, 1); END IF;
    WHILE y <> 0 LOOP
        t := x % y;
        x := y;
        y := t;
    END LOOP;
    RETURN GREATEST(x, 1);
END $$;

CREATE OR REPLACE FUNCTION edu_schedule_active_week_nums(weeks JSONB, cycle_len INTEGER) RETURNS INTEGER[]
LANGUAGE sql IMMUTABLE AS $$
    SELECT COALESCE(
        array_agg(DISTINCT w ORDER BY w),
        ARRAY[1]
    )
    FROM (
        SELECT (val::INTEGER) AS w
        FROM jsonb_array_elements_text(
            CASE WHEN jsonb_typeof(weeks) = 'array' AND jsonb_array_length(weeks) > 0
                 THEN weeks
                 ELSE '[1]'::jsonb
            END
        ) AS val
        WHERE val ~ '^[0-9]+$'
          AND val::INTEGER BETWEEN 1 AND GREATEST(cycle_len, 1)
    ) parsed;
$$;

CREATE OR REPLACE FUNCTION edu_schedule_specific_date_vals(dates JSONB) RETURNS DATE[]
LANGUAGE sql IMMUTABLE AS $$
    SELECT COALESCE(array_agg(DISTINCT d ORDER BY d), ARRAY[]::DATE[])
    FROM (
        SELECT val::DATE AS d
        FROM jsonb_array_elements_text(
            CASE WHEN jsonb_typeof(dates) = 'array' THEN dates ELSE '[]'::jsonb END
        ) AS val
        WHERE val ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}$'
    ) parsed;
$$;

CREATE OR REPLACE FUNCTION edu_schedule_matches_date(
    target_date DATE,
    day_of_week SMALLINT,
    mode VARCHAR,
    cycle_len SMALLINT,
    active_weeks JSONB,
    anchor_date DATE,
    specific_dates JSONB,
    period_start DATE
) RETURNS BOOLEAN
LANGUAGE plpgsql IMMUTABLE AS $$
DECLARE
    base_date DATE := COALESCE(anchor_date, period_start, DATE '2026-01-05');
    weeks INTEGER[];
    dates_arr DATE[];
    week_diff INTEGER;
    slot_num INTEGER;
    cyc INTEGER := GREATEST(COALESCE(cycle_len, 1)::INTEGER, 1);
BEGIN
    IF mode = 'CUSTOM_DATES' THEN
        dates_arr := edu_schedule_specific_date_vals(specific_dates);
        RETURN target_date = ANY(dates_arr);
    END IF;

    IF EXTRACT(ISODOW FROM target_date)::SMALLINT <> day_of_week THEN
        RETURN FALSE;
    END IF;

    IF mode = 'EVERY_WEEK' OR cyc = 1 THEN
        RETURN TRUE;
    END IF;

    weeks := edu_schedule_active_week_nums(active_weeks, cyc);
    week_diff := FLOOR((target_date - base_date)::NUMERIC / 7.0)::INTEGER;
    slot_num := (((week_diff % cyc) + cyc) % cyc) + 1;
    RETURN slot_num = ANY(weeks);
END $$;

CREATE OR REPLACE FUNCTION edu_schedule_periods_overlap(
    day1 SMALLINT, mode1 VARCHAR, cyc1 SMALLINT, weeks1 JSONB, anchor1 DATE, dates1 JSONB, p1_start DATE,
    day2 SMALLINT, mode2 VARCHAR, cyc2 SMALLINT, weeks2 JSONB, anchor2 DATE, dates2 JSONB, p2_start DATE
) RETURNS BOOLEAN
LANGUAGE plpgsql IMMUTABLE AS $$
DECLARE
    c1 INTEGER := GREATEST(COALESCE(cyc1, 1)::INTEGER, 1);
    c2 INTEGER := GREATEST(COALESCE(cyc2, 1)::INTEGER, 1);
    w1 INTEGER[];
    w2 INTEGER[];
    d1 DATE[];
    d2 DATE[];
    dt DATE;
    base1 DATE := COALESCE(anchor1, p1_start, DATE '2026-01-05');
    base2 DATE := COALESCE(anchor2, p2_start, DATE '2026-01-05');
    ref_base DATE;
    off1 INTEGER;
    off2 INTEGER;
    lcm_val INTEGER;
    k INTEGER;
    s1 INTEGER;
    s2 INTEGER;
BEGIN
    -- Jika kedua jadwal memakai daftar tanggal spesifik, cek irisan tanggal + hari yang sama.
    IF mode1 = 'CUSTOM_DATES' AND mode2 = 'CUSTOM_DATES' THEN
        d1 := edu_schedule_specific_date_vals(dates1);
        d2 := edu_schedule_specific_date_vals(dates2);
        RETURN d1 && d2;
    END IF;

    IF mode1 = 'CUSTOM_DATES' THEN
        d1 := edu_schedule_specific_date_vals(dates1);
        FOREACH dt IN ARRAY d1 LOOP
            IF edu_schedule_matches_date(dt, day2, mode2, cyc2, weeks2, anchor2, dates2, p2_start) THEN
                RETURN TRUE;
            END IF;
        END LOOP;
        RETURN FALSE;
    END IF;

    IF mode2 = 'CUSTOM_DATES' THEN
        d2 := edu_schedule_specific_date_vals(dates2);
        FOREACH dt IN ARRAY d2 LOOP
            IF edu_schedule_matches_date(dt, day1, mode1, cyc1, weeks1, anchor1, dates1, p1_start) THEN
                RETURN TRUE;
            END IF;
        END LOOP;
        RETURN FALSE;
    END IF;

    IF day1 <> day2 THEN
        RETURN FALSE;
    END IF;

    IF mode1 = 'EVERY_WEEK' OR mode2 = 'EVERY_WEEK' OR c1 = 1 OR c2 = 1 THEN
        RETURN TRUE;
    END IF;

    w1 := edu_schedule_active_week_nums(weeks1, c1);
    w2 := edu_schedule_active_week_nums(weeks2, c2);
    ref_base := LEAST(base1, base2);
    off1 := FLOOR((ref_base - base1)::NUMERIC / 7.0)::INTEGER;
    off2 := FLOOR((ref_base - base2)::NUMERIC / 7.0)::INTEGER;
    lcm_val := LEAST((c1 * c2) / edu_gcd(c1, c2), 260);

    FOR k IN 0 .. (lcm_val - 1) LOOP
        s1 := ((((k + off1) % c1) + c1) % c1) + 1;
        s2 := ((((k + off2) % c2) + c2) % c2) + 1;
        IF (s1 = ANY(w1)) AND (s2 = ANY(w2)) THEN
            RETURN TRUE;
        END IF;
    END LOOP;
    RETURN FALSE;
END $$;

CREATE OR REPLACE FUNCTION edu_schedule_students_overlap(a1 UUID, a2 UUID) RETURNS BOOLEAN
LANGUAGE plpgsql STABLE AS $$
DECLARE
    has1 BOOLEAN;
    has2 BOOLEAN;
BEGIN
    IF a1 IS NULL OR a2 IS NULL THEN
        RETURN TRUE;
    END IF;
    IF a1 = a2 THEN
        RETURN TRUE;
    END IF;

    SELECT EXISTS (SELECT 1 FROM edu_teaching_group_members WHERE assignment_id = a1) INTO has1;
    SELECT EXISTS (SELECT 1 FROM edu_teaching_group_members WHERE assignment_id = a2) INTO has2;
    -- Penugasan tanpa daftar anggota khusus berarti mencakup seluruh siswa di rombel.
    IF NOT has1 OR NOT has2 THEN
        RETURN TRUE;
    END IF;

    RETURN EXISTS (
        SELECT 1
        FROM edu_teaching_group_members m1
        JOIN edu_teaching_group_members m2 ON m2.student_id = m1.student_id
        WHERE m1.assignment_id = a1
          AND m2.assignment_id = a2
    );
END $$;

CREATE OR REPLACE FUNCTION edu_enforce_schedule_no_conflict() RETURNS TRIGGER
LANGUAGE plpgsql AS $$
DECLARE
    new_period_start DATE;
    other RECORD;
BEGIN
    IF NEW.schedule_mode IN ('EVERY_WEEK', 'CYCLE') THEN
        IF cardinality(edu_schedule_active_week_nums(NEW.active_weeks, NEW.cycle_length)) = 0 THEN
            RAISE EXCEPTION 'active_weeks minimal berisi 1 nomor pekan valid (1..%).', NEW.cycle_length
                USING ERRCODE = '23514';
        END IF;
    END IF;

    PERFORM pg_advisory_xact_lock(hashtext('edu_schedule_group:' || NEW.study_group_id::text));
    IF NEW.employee_id IS NOT NULL THEN
        PERFORM pg_advisory_xact_lock(hashtext('edu_schedule_emp:' || NEW.employee_id::text));
    END IF;

    SELECT starts_on INTO new_period_start FROM edu_academic_periods WHERE id = NEW.period_id;

    -- 1. Cek bentrok guru pada jam & pekan/tanggal aktif yang beririsan.
    IF NEW.employee_id IS NOT NULL THEN
        FOR other IN
            SELECT s.id, s.day_of_week, s.schedule_mode, s.cycle_length, s.active_weeks,
                   s.cycle_anchor_date, s.specific_dates, p.starts_on AS period_start
            FROM edu_schedules s
            JOIN edu_academic_periods p ON p.id = s.period_id
            WHERE s.id <> NEW.id
              AND s.employee_id = NEW.employee_id
              AND int4range(s.starts_minute, s.ends_minute) && int4range(NEW.starts_minute, NEW.ends_minute)
              AND (s.day_of_week = NEW.day_of_week OR s.schedule_mode = 'CUSTOM_DATES' OR NEW.schedule_mode = 'CUSTOM_DATES')
        LOOP
            IF edu_schedule_periods_overlap(
                NEW.day_of_week, NEW.schedule_mode, NEW.cycle_length, NEW.active_weeks, NEW.cycle_anchor_date, NEW.specific_dates, new_period_start,
                other.day_of_week, other.schedule_mode, other.cycle_length, other.active_weeks, other.cycle_anchor_date, other.specific_dates, other.period_start
            ) THEN
                RAISE EXCEPTION 'Jadwal bentrok dengan slot mengajar lain guru ini pada jam dan pekan yang sama.'
                    USING ERRCODE = '23P01', CONSTRAINT = 'ex_edu_schedule_teacher';
            END IF;
        END LOOP;
    END IF;

    -- 2. Cek bentrok rombel pada jam, pekan/tanggal aktif, dan irisan siswa yang sama.
    FOR other IN
        SELECT s.id, s.assignment_id, s.day_of_week, s.schedule_mode, s.cycle_length, s.active_weeks,
               s.cycle_anchor_date, s.specific_dates, p.starts_on AS period_start
        FROM edu_schedules s
        JOIN edu_academic_periods p ON p.id = s.period_id
        WHERE s.id <> NEW.id
          AND s.study_group_id = NEW.study_group_id
          AND int4range(s.starts_minute, s.ends_minute) && int4range(NEW.starts_minute, NEW.ends_minute)
          AND (s.day_of_week = NEW.day_of_week OR s.schedule_mode = 'CUSTOM_DATES' OR NEW.schedule_mode = 'CUSTOM_DATES')
    LOOP
        IF edu_schedule_periods_overlap(
            NEW.day_of_week, NEW.schedule_mode, NEW.cycle_length, NEW.active_weeks, NEW.cycle_anchor_date, NEW.specific_dates, new_period_start,
            other.day_of_week, other.schedule_mode, other.cycle_length, other.active_weeks, other.cycle_anchor_date, other.specific_dates, other.period_start
        ) AND edu_schedule_students_overlap(NEW.assignment_id, other.assignment_id) THEN
            RAISE EXCEPTION 'Jadwal bentrok dengan jadwal rombel yang sama pada jam, pekan, dan kelompok siswa yang beririsan.'
                USING ERRCODE = '23P01', CONSTRAINT = 'ex_edu_schedule_group';
        END IF;
    END LOOP;

    RETURN NEW;
END $$;

DROP TRIGGER IF EXISTS trg_edu_schedules_no_conflict ON edu_schedules;
CREATE TRIGGER trg_edu_schedules_no_conflict
    BEFORE INSERT OR UPDATE ON edu_schedules
    FOR EACH ROW EXECUTE FUNCTION edu_enforce_schedule_no_conflict();

-- Pastikan seorang siswa hanya berada pada 1 kelompok untuk (periode, rombel, mapel) yang sama
-- serta tidak membentrokkan dua jadwal aktifnya sendiri.
CREATE OR REPLACE FUNCTION edu_enforce_group_member_disjoint() RETURNS TRIGGER
LANGUAGE plpgsql AS $$
DECLARE
    a_rec RECORD;
    clash_schedule BOOLEAN;
BEGIN
    SELECT period_id, study_group_id, subject_id
    INTO a_rec
    FROM edu_teaching_assignments
    WHERE id = NEW.assignment_id;

    IF a_rec IS NULL THEN
        RAISE EXCEPTION 'Penugasan mengajar tidak ditemukan.' USING ERRCODE = '23503';
    END IF;

    PERFORM pg_advisory_xact_lock(hashtext('edu_group_member:' || a_rec.study_group_id::text || ':' || NEW.student_id::text));

    IF EXISTS (
        SELECT 1
        FROM edu_teaching_group_members m
        JOIN edu_teaching_assignments a ON a.id = m.assignment_id
        WHERE m.student_id = NEW.student_id
          AND m.assignment_id <> NEW.assignment_id
          AND a.period_id = a_rec.period_id
          AND a.study_group_id = a_rec.study_group_id
          AND a.subject_id = a_rec.subject_id
          AND a.status = 'ACTIVE'
    ) THEN
        RAISE EXCEPTION 'Siswa sudah tergabung di kelompok lain pada mapel dan rombel ini.'
            USING ERRCODE = '23P01', CONSTRAINT = 'uq_edu_teaching_group_member_subject';
    END IF;

    -- Pastikan penambahan siswa ini tidak menimbulkan bentrok antar-jadwal paralel yg sdh ada di rombel ini.
    SELECT EXISTS (
        SELECT 1
        FROM edu_schedules s1
        JOIN edu_academic_periods p1 ON p1.id = s1.period_id
        JOIN edu_schedules s2 ON s2.study_group_id = s1.study_group_id AND s2.id <> s1.id
        JOIN edu_academic_periods p2 ON p2.id = s2.period_id
        JOIN edu_teaching_group_members m2 ON m2.assignment_id = s2.assignment_id
        WHERE s1.assignment_id = NEW.assignment_id
          AND m2.student_id = NEW.student_id
          AND int4range(s1.starts_minute, s1.ends_minute) && int4range(s2.starts_minute, s2.ends_minute)
          AND (s1.day_of_week = s2.day_of_week OR s1.schedule_mode = 'CUSTOM_DATES' OR s2.schedule_mode = 'CUSTOM_DATES')
          AND edu_schedule_periods_overlap(
                s1.day_of_week, s1.schedule_mode, s1.cycle_length, s1.active_weeks, s1.cycle_anchor_date, s1.specific_dates, p1.starts_on,
                s2.day_of_week, s2.schedule_mode, s2.cycle_length, s2.active_weeks, s2.cycle_anchor_date, s2.specific_dates, p2.starts_on
              )
    ) INTO clash_schedule;

    IF clash_schedule THEN
        RAISE EXCEPTION 'Penempatan siswa menimbulkan bentrok jadwal pada jam yang sama.'
            USING ERRCODE = '23P01', CONSTRAINT = 'ex_edu_schedule_group';
    END IF;

    RETURN NEW;
END $$;

DROP TRIGGER IF EXISTS trg_edu_teaching_group_members_disjoint ON edu_teaching_group_members;
CREATE TRIGGER trg_edu_teaching_group_members_disjoint
    BEFORE INSERT OR UPDATE ON edu_teaching_group_members
    FOR EACH ROW EXECUTE FUNCTION edu_enforce_group_member_disjoint();
