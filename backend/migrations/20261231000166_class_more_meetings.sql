-- Kelas kuliah dengan lebih dari satu pertemuan per pekan. Pertemuan pertama tetap di kolom hari
-- dan jam; yang berikutnya di `more_meetings`. Semua pemeriksaan bentrok membaca keduanya.
-- Non-destruktif.
SELECT set_config('app.bypass_rls', 'on', true);

ALTER TABLE m_academic.pt_class_offerings
    ADD COLUMN more_meetings JSONB NOT NULL DEFAULT '[]'::jsonb;
ALTER TABLE m_academic.pt_class_offerings
    ADD CONSTRAINT ck_pt_class_offerings_more_meetings CHECK (
        jsonb_typeof(more_meetings) = 'array'
        AND (more_meetings = '[]'::jsonb OR day_of_week IS NOT NULL));

-- Every weekly meeting of a class. One without a room of its own uses the room of the class.
CREATE FUNCTION m_academic.pt_meetings(
    first_day SMALLINT, first_starts SMALLINT, first_ends SMALLINT, class_room TEXT, more JSONB)
RETURNS TABLE (meeting_no INTEGER, day_of_week INTEGER, starts_minute INTEGER, ends_minute INTEGER, room TEXT)
LANGUAGE sql IMMUTABLE AS $$
    SELECT 1, first_day::int, first_starts::int, first_ends::int, class_room
    WHERE first_day IS NOT NULL
    UNION ALL
    SELECT further.place::int + 1, (further.one ->> 'day_of_week')::int,
           (further.one ->> 'starts_minute')::int, (further.one ->> 'ends_minute')::int,
           COALESCE(further.one ->> 'room', class_room)
    FROM jsonb_array_elements(more) WITH ORDINALITY AS further (one, place)
$$;

-- What a form or an import sent, with only the known parts; refuses what is not a day and a time.
CREATE FUNCTION m_academic.pt_clean_meetings(sent JSONB) RETURNS JSONB
LANGUAGE plpgsql IMMUTABLE AS $$
DECLARE
    one JSONB;
    part TEXT;
    room TEXT;
    cleaned JSONB := '[]'::jsonb;
BEGIN
    IF sent IS NULL THEN
        RETURN cleaned;
    END IF;
    IF jsonb_typeof(sent) <> 'array' OR jsonb_array_length(sent) > 6 THEN
        RAISE EXCEPTION 'Satu kelas paling banyak tujuh pertemuan per pekan.'
            USING ERRCODE = '23P01', CONSTRAINT = 'ex_pt_class_schedule';
    END IF;
    FOR one IN SELECT * FROM jsonb_array_elements(sent) LOOP
        FOREACH part IN ARRAY ARRAY['day_of_week', 'starts_minute', 'ends_minute'] LOOP
            IF COALESCE(one ->> part, '') !~ '^\d{1,4}$' THEN
                RAISE EXCEPTION 'Isi hari, jam mulai, dan jam selesai setiap pertemuan.'
                    USING ERRCODE = '23P01', CONSTRAINT = 'ex_pt_class_schedule';
            END IF;
        END LOOP;
        IF (one ->> 'day_of_week')::int NOT BETWEEN 1 AND 7 THEN
            RAISE EXCEPTION 'Pilih hari Senin sampai Minggu.'
                USING ERRCODE = '23P01', CONSTRAINT = 'ex_pt_class_schedule';
        END IF;
        IF (one ->> 'ends_minute')::int <= (one ->> 'starts_minute')::int
           OR (one ->> 'ends_minute')::int > 1440 THEN
            RAISE EXCEPTION 'Jam selesai harus setelah jam mulai.'
                USING ERRCODE = '23P01', CONSTRAINT = 'ex_pt_class_schedule';
        END IF;
        room := NULLIF(btrim(COALESCE(one ->> 'room', '')), '');
        IF length(room) > 60 THEN
            RAISE EXCEPTION 'Nama ruang paling panjang 60 huruf.'
                USING ERRCODE = '23P01', CONSTRAINT = 'ex_pt_class_schedule';
        END IF;
        cleaned := cleaned || jsonb_build_array(jsonb_strip_nulls(jsonb_build_object(
            'day_of_week', (one ->> 'day_of_week')::int,
            'starts_minute', (one ->> 'starts_minute')::int,
            'ends_minute', (one ->> 'ends_minute')::int,
            'room', room)));
    END LOOP;
    RETURN cleaned;
END $$;

-- A lecturer and a room hold one class at a time, and so does every student of the class.
CREATE OR REPLACE FUNCTION m_academic.pt_enforce_class_schedule() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE
    meeting RECORD;
    room_key TEXT;
    own RECORD;
    other RECORD;
    students BIGINT;
BEGIN
    NEW.more_meetings := m_academic.pt_clean_meetings(NEW.more_meetings);
    -- A form sends every column; only a new time, place, or lecturer can clash.
    IF TG_OP = 'UPDATE' AND (NEW.period_id, NEW.lecturer_employee_id, NEW.day_of_week,
                             NEW.starts_minute, NEW.ends_minute, NEW.room, NEW.room_shared,
                             NEW.more_meetings)
        IS NOT DISTINCT FROM (OLD.period_id, OLD.lecturer_employee_id, OLD.day_of_week,
                              OLD.starts_minute, OLD.ends_minute, OLD.room, OLD.room_shared,
                              OLD.more_meetings) THEN
        RETURN NEW;
    END IF;
    IF num_nulls(NEW.day_of_week, NEW.starts_minute, NEW.ends_minute) = 3 THEN
        IF NEW.more_meetings <> '[]'::jsonb THEN
            RAISE EXCEPTION 'Isi hari dan jam pertemuan pertama dulu, atau hapus pertemuan lainnya.'
                USING ERRCODE = '23P01', CONSTRAINT = 'ex_pt_class_schedule';
        END IF;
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
    SELECT a.day_of_week, a.starts_minute, a.ends_minute INTO other
    FROM m_academic.pt_meetings(NEW.day_of_week, NEW.starts_minute, NEW.ends_minute, NEW.room, NEW.more_meetings) a
    JOIN m_academic.pt_meetings(NEW.day_of_week, NEW.starts_minute, NEW.ends_minute, NEW.room, NEW.more_meetings) b
      ON a.meeting_no > b.meeting_no AND a.day_of_week = b.day_of_week
     AND a.starts_minute < b.ends_minute AND a.ends_minute > b.starts_minute
    LIMIT 1;
    IF FOUND THEN
        RAISE EXCEPTION 'Pertemuan % bertabrakan dengan pertemuan lain di kelas ini.',
            m_academic.pt_schedule_text(other.day_of_week, other.starts_minute, other.ends_minute)
            USING ERRCODE = '23P01', CONSTRAINT = 'ex_pt_class_schedule';
    END IF;
    PERFORM pg_advisory_xact_lock(hashtext('pt_class_schedule:' || NEW.scope_id::text));
    SELECT starts_on, ends_on INTO own FROM m_academic.edu_academic_periods WHERE id = NEW.period_id;

    FOR meeting IN SELECT * FROM m_academic.pt_meetings(NEW.day_of_week, NEW.starts_minute, NEW.ends_minute, NEW.room, NEW.more_meetings) ORDER BY meeting_no LOOP
        room_key := CASE WHEN NEW.room_shared THEN NULL ELSE m_academic.edu_room_key(meeting.room) END;
        IF m_academic.edu_room_is_open(NEW.scope_type, NEW.scope_id, room_key) THEN
            room_key := NULL;
        END IF;

        SELECT c.name, o.class_code, m.day_of_week, m.starts_minute, m.ends_minute,
               COALESCE(o.lecturer_employee_id = NEW.lecturer_employee_id, FALSE) AS same_lecturer
        INTO other
        FROM m_academic.pt_class_offerings o
        JOIN m_academic.pt_courses c ON c.id = o.course_id
        JOIN m_academic.edu_academic_periods p ON p.id = o.period_id
        CROSS JOIN LATERAL m_academic.pt_meetings(o.day_of_week, o.starts_minute, o.ends_minute, o.room, o.more_meetings) m
        WHERE o.id <> NEW.id AND o.scope_type = NEW.scope_type AND o.scope_id = NEW.scope_id
          AND m.day_of_week = meeting.day_of_week
          AND m.starts_minute < meeting.ends_minute AND m.ends_minute > meeting.starts_minute
          AND (o.period_id = NEW.period_id
               OR daterange(p.starts_on, p.ends_on, '[]') && daterange(own.starts_on, own.ends_on, '[]'))
          AND (o.lecturer_employee_id = NEW.lecturer_employee_id
               OR (NOT o.room_shared AND m_academic.edu_room_key(m.room) = room_key))
        ORDER BY same_lecturer DESC, o.id LIMIT 1;
        IF FOUND THEN
            RAISE EXCEPTION '% kelas % %, %. Pilih jam lain%',
                CASE WHEN other.same_lecturer THEN 'Dosen ini sudah mengajar'
                     ELSE 'Ruang ' || btrim(meeting.room) || ' sudah dipakai' END,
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
          AND s.starts_minute < meeting.ends_minute AND s.ends_minute > meeting.starts_minute
          AND (s.period_id = NEW.period_id
               OR daterange(p.starts_on, p.ends_on, '[]') && daterange(own.starts_on, own.ends_on, '[]'))
          AND (s.employee_id = NEW.lecturer_employee_id
               OR (NOT s.room_shared AND m_academic.edu_room_key(s.room) = room_key))
          AND edu_schedule_periods_overlap(
                meeting.day_of_week::smallint, 'EVERY_WEEK', 1::smallint, '[]'::jsonb, NULL, '[]'::jsonb,
                own.starts_on, s.day_of_week, s.schedule_mode, s.cycle_length, s.active_weeks,
                s.cycle_anchor_date, s.specific_dates, p.starts_on)
        ORDER BY same_lecturer DESC, s.id LIMIT 1;
        IF FOUND THEN
            RAISE EXCEPTION '% jadwal % (%), %. Pilih jam lain.',
                CASE WHEN other.same_lecturer THEN 'Dosen ini sudah mengajar'
                     ELSE 'Ruang ' || btrim(meeting.room) || ' sudah dipakai' END,
                other.name, other.subject,
                m_academic.pt_schedule_text(meeting.day_of_week, meeting.starts_minute, meeting.ends_minute)
                USING ERRCODE = '23P01', CONSTRAINT = 'ex_pt_class_schedule';
        END IF;

        SELECT COUNT(DISTINCT i.student_id) INTO students
        FROM m_academic.pt_krs_items i
        JOIN m_academic.pt_krs_items x ON x.krs_id = i.krs_id AND x.offering_id <> i.offering_id
        JOIN m_academic.pt_class_offerings o ON o.id = x.offering_id
        CROSS JOIN LATERAL m_academic.pt_meetings(o.day_of_week, o.starts_minute, o.ends_minute, o.room, o.more_meetings) m
        WHERE i.scope_type = NEW.scope_type AND i.scope_id = NEW.scope_id AND i.offering_id = NEW.id
          AND i.status <> 'DROPPED' AND x.status <> 'DROPPED'
          AND m.day_of_week = meeting.day_of_week
          AND m.starts_minute < meeting.ends_minute AND m.ends_minute > meeting.starts_minute;
        IF students > 0 THEN
            RAISE EXCEPTION '% mahasiswa di kelas ini sudah punya kelas lain pada %. Pilih jam lain.', students,
                m_academic.pt_schedule_text(meeting.day_of_week, meeting.starts_minute, meeting.ends_minute)
                USING ERRCODE = '23P01', CONSTRAINT = 'ex_pt_class_schedule';
        END IF;
    END LOOP;
    RETURN NEW;
END $$;

DROP TRIGGER trg_pt_class_offerings_schedule ON m_academic.pt_class_offerings;
CREATE TRIGGER trg_pt_class_offerings_schedule
    BEFORE INSERT OR UPDATE OF period_id, lecturer_employee_id, day_of_week, starts_minute,
        ends_minute, room, room_shared, more_meetings
    ON m_academic.pt_class_offerings
    FOR EACH ROW EXECUTE FUNCTION m_academic.pt_enforce_class_schedule();

-- The other way around: a class group may not take the hour of a university class.
CREATE OR REPLACE FUNCTION m_academic.edu_enforce_free_of_pt_classes() RETURNS trigger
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
    SELECT c.name, o.class_code, m.day_of_week, m.starts_minute, m.ends_minute,
           COALESCE(o.lecturer_employee_id = NEW.employee_id, FALSE) AS same_lecturer
    INTO other
    FROM m_academic.pt_class_offerings o
    JOIN m_academic.pt_courses c ON c.id = o.course_id
    JOIN m_academic.edu_academic_periods p ON p.id = o.period_id
    CROSS JOIN LATERAL m_academic.pt_meetings(o.day_of_week, o.starts_minute, o.ends_minute, o.room, o.more_meetings) m
    WHERE o.scope_type = NEW.scope_type AND o.scope_id = NEW.scope_id
      AND m.starts_minute < NEW.ends_minute AND m.ends_minute > NEW.starts_minute
      AND (o.period_id = NEW.period_id
           OR daterange(p.starts_on, p.ends_on, '[]') && daterange(own.starts_on, own.ends_on, '[]'))
      AND (o.lecturer_employee_id = NEW.employee_id
           OR (NOT o.room_shared AND m_academic.edu_room_key(m.room) = room_key))
      AND edu_schedule_periods_overlap(
            m.day_of_week::smallint, 'EVERY_WEEK', 1::smallint, '[]'::jsonb, NULL, '[]'::jsonb, p.starts_on,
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
