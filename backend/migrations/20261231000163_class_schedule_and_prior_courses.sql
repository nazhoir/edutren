-- Jadwal kelas kuliah per hari dan jam beserta pemeriksaan bentroknya, dan mata kuliah yang
-- sudah lulus sebelum tercatat di Edutren. Non-destruktif.
SELECT set_config('app.bypass_rls', 'on', true);

-- ------------------------------------------------------------------ jadwal kelas kuliah
ALTER TABLE m_academic.pt_class_offerings
    ADD COLUMN day_of_week SMALLINT,
    ADD COLUMN starts_minute SMALLINT,
    ADD COLUMN ends_minute SMALLINT,
    ADD COLUMN room_shared BOOLEAN NOT NULL DEFAULT FALSE;

-- "Senin 08.00–09.40" typed so far becomes a day and a time; other texts stay as a note.
WITH typed AS (
    SELECT id, regexp_match(
        lower(schedule_label),
        '^\s*(senin|selasa|rabu|kamis|jum[''’]?at|sabtu|ahad|minggu)\s*,?\s*([01]?\d|2[0-3])[.:]([0-5]\d)\s*[-–—]\s*([01]?\d|2[0-3])[.:]([0-5]\d)\s*$'
    ) AS part
    FROM m_academic.pt_class_offerings
), parsed AS (
    SELECT id,
           CASE WHEN part[1] LIKE 'jum%' THEN 5 WHEN part[1] IN ('ahad', 'minggu') THEN 7
                ELSE array_position(ARRAY['senin', 'selasa', 'rabu', 'kamis', '', 'sabtu'], part[1])
           END AS day,
           part[2]::int * 60 + part[3]::int AS starts,
           part[4]::int * 60 + part[5]::int AS ends
    FROM typed WHERE part IS NOT NULL
)
UPDATE m_academic.pt_class_offerings o
SET day_of_week = p.day, starts_minute = p.starts, ends_minute = p.ends, schedule_label = NULL
FROM parsed p WHERE p.id = o.id AND p.ends > p.starts;

ALTER TABLE m_academic.pt_class_offerings
    ADD CONSTRAINT ck_pt_class_offerings_schedule CHECK (
        (day_of_week IS NULL AND starts_minute IS NULL AND ends_minute IS NULL)
        OR (day_of_week IS NOT NULL AND starts_minute IS NOT NULL AND ends_minute IS NOT NULL
            AND day_of_week BETWEEN 1 AND 7 AND starts_minute >= 0
            AND ends_minute > starts_minute AND ends_minute <= 1440)
    );

-- Classes that already share a room at the same hour keep doing so.
UPDATE m_academic.pt_class_offerings c SET room_shared = TRUE
WHERE EXISTS (
    SELECT 1 FROM m_academic.pt_class_offerings o
    WHERE o.id <> c.id AND o.scope_type = c.scope_type AND o.scope_id = c.scope_id
      AND o.period_id = c.period_id AND o.day_of_week = c.day_of_week
      AND m_academic.edu_room_key(o.room) = m_academic.edu_room_key(c.room)
      AND o.starts_minute < c.ends_minute AND o.ends_minute > c.starts_minute
);

CREATE INDEX idx_pt_class_offerings_schedule
    ON m_academic.pt_class_offerings (scope_id, day_of_week) WHERE day_of_week IS NOT NULL;

-- "Senin 08.00–09.40", for messages.
CREATE FUNCTION m_academic.pt_schedule_text(day INTEGER, starts INTEGER, ends INTEGER) RETURNS TEXT
LANGUAGE sql IMMUTABLE AS $$
    SELECT (ARRAY['Senin', 'Selasa', 'Rabu', 'Kamis', 'Jumat', 'Sabtu', 'Minggu'])[day] || ' '
        || lpad((starts / 60)::text, 2, '0') || '.' || lpad((starts % 60)::text, 2, '0') || '–'
        || lpad((ends / 60)::text, 2, '0') || '.' || lpad((ends % 60)::text, 2, '0')
$$;

-- Halls that hold several classes at once, registered in edu_rooms.
CREATE FUNCTION m_academic.edu_room_is_open(for_scope_type TEXT, for_scope_id UUID, room_key TEXT)
RETURNS BOOLEAN LANGUAGE sql STABLE AS $$
    SELECT EXISTS (
        SELECT 1 FROM m_academic.edu_rooms r
        WHERE r.scope_type = for_scope_type AND r.scope_id = for_scope_id
          AND m_academic.edu_room_key(left(r.name, 60)) = room_key
          AND r.kind IN ('LAPANGAN', 'MASJID'))
$$;

-- A lecturer and a room hold one class at a time, and so does every student of the class.
CREATE FUNCTION m_academic.pt_enforce_class_schedule() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE
    room_key TEXT := CASE WHEN NEW.room_shared THEN NULL
                          ELSE m_academic.edu_room_key(NEW.room) END;
    own RECORD;
    other RECORD;
    students BIGINT;
BEGIN
    -- A form sends every column; only a new time, place, or lecturer can clash.
    IF TG_OP = 'UPDATE' AND (NEW.period_id, NEW.lecturer_employee_id, NEW.day_of_week,
                             NEW.starts_minute, NEW.ends_minute, NEW.room, NEW.room_shared)
        IS NOT DISTINCT FROM (OLD.period_id, OLD.lecturer_employee_id, OLD.day_of_week,
                              OLD.starts_minute, OLD.ends_minute, OLD.room, OLD.room_shared) THEN
        RETURN NEW;
    END IF;
    IF num_nulls(NEW.day_of_week, NEW.starts_minute, NEW.ends_minute) = 3 THEN
        RETURN NEW;
    END IF;
    IF num_nulls(NEW.day_of_week, NEW.starts_minute, NEW.ends_minute) > 0 THEN
        RAISE EXCEPTION 'Isi hari, jam mulai, dan jam selesai bersamaan, atau kosongkan ketiganya.'
            USING ERRCODE = '23P01', CONSTRAINT = 'ex_pt_class_schedule';
    END IF;
    IF NEW.ends_minute <= NEW.starts_minute THEN
        RAISE EXCEPTION 'Jam selesai harus setelah jam mulai.'
            USING ERRCODE = '23P01', CONSTRAINT = 'ex_pt_class_schedule';
    END IF;
    PERFORM pg_advisory_xact_lock(hashtext('pt_class_schedule:' || NEW.scope_id::text));
    IF m_academic.edu_room_is_open(NEW.scope_type, NEW.scope_id, room_key) THEN
        room_key := NULL;
    END IF;
    SELECT starts_on, ends_on INTO own FROM m_academic.edu_academic_periods WHERE id = NEW.period_id;

    SELECT c.name, o.class_code, o.day_of_week, o.starts_minute, o.ends_minute,
           COALESCE(o.lecturer_employee_id = NEW.lecturer_employee_id, FALSE) AS same_lecturer
    INTO other
    FROM m_academic.pt_class_offerings o
    JOIN m_academic.pt_courses c ON c.id = o.course_id
    JOIN m_academic.edu_academic_periods p ON p.id = o.period_id
    WHERE o.id <> NEW.id AND o.scope_type = NEW.scope_type AND o.scope_id = NEW.scope_id
      AND o.day_of_week = NEW.day_of_week
      AND o.starts_minute < NEW.ends_minute AND o.ends_minute > NEW.starts_minute
      AND (o.period_id = NEW.period_id
           OR daterange(p.starts_on, p.ends_on, '[]') && daterange(own.starts_on, own.ends_on, '[]'))
      AND (o.lecturer_employee_id = NEW.lecturer_employee_id
           OR (NOT o.room_shared AND m_academic.edu_room_key(o.room) = room_key))
    ORDER BY same_lecturer DESC, o.id LIMIT 1;
    IF FOUND THEN
        RAISE EXCEPTION '% kelas % %, %. Pilih jam lain%',
            CASE WHEN other.same_lecturer THEN 'Dosen ini sudah mengajar'
                 ELSE 'Ruang ' || btrim(NEW.room) || ' sudah dipakai' END,
            other.name, other.class_code,
            m_academic.pt_schedule_text(other.day_of_week, other.starts_minute, other.ends_minute),
            CASE WHEN other.same_lecturer THEN ' atau dosen lain.'
                 ELSE ', ruang lain, atau tandai ruang dipakai bersama.' END
            USING ERRCODE = '23P01', CONSTRAINT = 'ex_pt_class_schedule';
    END IF;

    -- The timetable of class groups uses the same people and rooms.
    SELECT s.subject, g.name, COALESCE(s.employee_id = NEW.lecturer_employee_id, FALSE) AS same_lecturer
    INTO other
    FROM m_academic.edu_schedules s
    JOIN m_academic.edu_study_groups g ON g.id = s.study_group_id
    JOIN m_academic.edu_academic_periods p ON p.id = s.period_id
    WHERE s.scope_type = NEW.scope_type AND s.scope_id = NEW.scope_id
      AND s.starts_minute < NEW.ends_minute AND s.ends_minute > NEW.starts_minute
      AND (s.period_id = NEW.period_id
           OR daterange(p.starts_on, p.ends_on, '[]') && daterange(own.starts_on, own.ends_on, '[]'))
      AND (s.employee_id = NEW.lecturer_employee_id
           OR (NOT s.room_shared AND m_academic.edu_room_key(s.room) = room_key))
      AND edu_schedule_periods_overlap(
            NEW.day_of_week, 'EVERY_WEEK', 1::smallint, '[]'::jsonb, NULL, '[]'::jsonb, own.starts_on,
            s.day_of_week, s.schedule_mode, s.cycle_length, s.active_weeks,
            s.cycle_anchor_date, s.specific_dates, p.starts_on)
    ORDER BY same_lecturer DESC, s.id LIMIT 1;
    IF FOUND THEN
        RAISE EXCEPTION '% jadwal % (%) pada jam yang sama. Pilih jam lain.',
            CASE WHEN other.same_lecturer THEN 'Dosen ini sudah mengajar'
                 ELSE 'Ruang ' || btrim(NEW.room) || ' sudah dipakai' END,
            other.name, other.subject
            USING ERRCODE = '23P01', CONSTRAINT = 'ex_pt_class_schedule';
    END IF;

    SELECT COUNT(DISTINCT i.student_id) INTO students
    FROM m_academic.pt_krs_items i
    JOIN m_academic.pt_krs_items x ON x.krs_id = i.krs_id AND x.offering_id <> i.offering_id
    JOIN m_academic.pt_class_offerings o ON o.id = x.offering_id
    WHERE i.scope_type = NEW.scope_type AND i.scope_id = NEW.scope_id AND i.offering_id = NEW.id
      AND i.status <> 'DROPPED' AND x.status <> 'DROPPED'
      AND o.day_of_week = NEW.day_of_week
      AND o.starts_minute < NEW.ends_minute AND o.ends_minute > NEW.starts_minute;
    IF students > 0 THEN
        RAISE EXCEPTION '% mahasiswa di kelas ini sudah punya kelas lain pada jam itu. Pilih jam lain.', students
            USING ERRCODE = '23P01', CONSTRAINT = 'ex_pt_class_schedule';
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER trg_pt_class_offerings_schedule
    BEFORE INSERT OR UPDATE OF period_id, lecturer_employee_id, day_of_week, starts_minute,
        ends_minute, room, room_shared
    ON m_academic.pt_class_offerings
    FOR EACH ROW EXECUTE FUNCTION m_academic.pt_enforce_class_schedule();

-- The other way around: a class group may not take the hour of a university class.
CREATE FUNCTION m_academic.edu_enforce_free_of_pt_classes() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE
    room_key TEXT := CASE WHEN NEW.room_shared THEN NULL
                          ELSE m_academic.edu_room_key(NEW.room) END;
    own RECORD;
    other RECORD;
BEGIN
    -- Schools have no university classes; their timetable is not held up by the lock.
    IF NOT EXISTS (
        SELECT 1 FROM m_academic.pt_class_offerings o
        WHERE o.scope_type = NEW.scope_type AND o.scope_id = NEW.scope_id
          AND o.day_of_week IS NOT NULL
    ) THEN
        RETURN NEW;
    END IF;
    PERFORM pg_advisory_xact_lock(hashtext('pt_class_schedule:' || NEW.scope_id::text));
    IF m_academic.edu_room_is_open(NEW.scope_type, NEW.scope_id, room_key) THEN
        room_key := NULL;
    END IF;
    SELECT starts_on, ends_on INTO own FROM m_academic.edu_academic_periods WHERE id = NEW.period_id;
    SELECT c.name, o.class_code, o.day_of_week, o.starts_minute, o.ends_minute,
           COALESCE(o.lecturer_employee_id = NEW.employee_id, FALSE) AS same_lecturer
    INTO other
    FROM m_academic.pt_class_offerings o
    JOIN m_academic.pt_courses c ON c.id = o.course_id
    JOIN m_academic.edu_academic_periods p ON p.id = o.period_id
    WHERE o.scope_type = NEW.scope_type AND o.scope_id = NEW.scope_id
      AND o.day_of_week IS NOT NULL
      AND o.starts_minute < NEW.ends_minute AND o.ends_minute > NEW.starts_minute
      AND (o.period_id = NEW.period_id
           OR daterange(p.starts_on, p.ends_on, '[]') && daterange(own.starts_on, own.ends_on, '[]'))
      AND (o.lecturer_employee_id = NEW.employee_id
           OR (NOT o.room_shared AND m_academic.edu_room_key(o.room) = room_key))
      AND edu_schedule_periods_overlap(
            o.day_of_week, 'EVERY_WEEK', 1::smallint, '[]'::jsonb, NULL, '[]'::jsonb, p.starts_on,
            NEW.day_of_week, NEW.schedule_mode, NEW.cycle_length, NEW.active_weeks,
            NEW.cycle_anchor_date, NEW.specific_dates, own.starts_on)
    ORDER BY same_lecturer DESC, o.id LIMIT 1;
    IF FOUND THEN
        RAISE EXCEPTION '% kelas kuliah % %, %. Pilih jam lain.',
            CASE WHEN other.same_lecturer THEN 'Pengajar ini sudah mengajar'
                 ELSE 'Ruang ' || btrim(NEW.room) || ' sudah dipakai' END,
            other.name, other.class_code,
            m_academic.pt_schedule_text(other.day_of_week, other.starts_minute, other.ends_minute)
            USING ERRCODE = '23P01', CONSTRAINT = 'ex_pt_class_schedule';
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER trg_edu_schedules_pt_classes
    BEFORE INSERT OR UPDATE OF employee_id, room, room_shared, period_id, day_of_week,
        starts_minute, ends_minute, schedule_mode, cycle_length, active_weeks, cycle_anchor_date,
        specific_dates
    ON m_academic.edu_schedules
    FOR EACH ROW EXECUTE FUNCTION m_academic.edu_enforce_free_of_pt_classes();

-- ------------------------------------------------------------------ mata kuliah sebelum Edutren
CREATE TABLE m_academic.pt_prior_courses (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES m_students.mod_students (id) ON DELETE CASCADE,
    course_id UUID NOT NULL REFERENCES m_academic.pt_courses (id) ON DELETE RESTRICT,
    letter_grade VARCHAR(2) NOT NULL CHECK (letter_grade IN ('A', 'B', 'C', 'D')),
    grade_point NUMERIC(3, 2) NOT NULL CHECK (grade_point BETWEEN 1 AND 4),
    origin VARCHAR(16) NOT NULL DEFAULT 'EARLIER' CHECK (origin IN ('EARLIER', 'TRANSFER', 'RPL')),
    note VARCHAR(200),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (student_id, course_id)
);
CREATE INDEX idx_pt_prior_courses_scope ON m_academic.pt_prior_courses (scope_type, scope_id, created_at);
CREATE INDEX idx_pt_prior_courses_course ON m_academic.pt_prior_courses (course_id);

ALTER TABLE m_academic.pt_prior_courses ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_academic.pt_prior_courses FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pt_prior_courses ON m_academic.pt_prior_courses
    USING (edutren_scope_allowed(scope_type::text, scope_id));

CREATE INDEX idx_mod_students_advisor
    ON m_students.mod_students (scope_id, advisor_employee_id) WHERE advisor_employee_id IS NOT NULL;
