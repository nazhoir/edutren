-- A room takes one class at a time. `room_shared` records that sharing was meant, and fields
-- and prayer halls registered in edu_rooms always hold several classes.
SELECT set_config('app.bypass_rls', 'on', true);

ALTER TABLE m_academic.edu_schedules
    ADD COLUMN room_shared BOOLEAN NOT NULL DEFAULT FALSE;

-- Rooms are typed by hand, so "Lab  IPA" and "lab ipa" are the same place.
CREATE FUNCTION m_academic.edu_room_key(room TEXT) RETURNS TEXT
LANGUAGE sql IMMUTABLE AS $$
    SELECT NULLIF(lower(btrim(regexp_replace(room, '\s+', ' ', 'g'))), '')
$$;

CREATE INDEX idx_edu_schedules_room
    ON m_academic.edu_schedules (scope_id, m_academic.edu_room_key(room))
    WHERE room IS NOT NULL;

-- Timetables made before this check keep working: rooms already used twice count as shared.
UPDATE m_academic.edu_schedules s SET room_shared = TRUE
WHERE m_academic.edu_room_key(s.room) IS NOT NULL
  AND EXISTS (
      SELECT 1 FROM m_academic.edu_schedules o
      WHERE o.id <> s.id AND o.scope_type = s.scope_type AND o.scope_id = s.scope_id
        AND m_academic.edu_room_key(o.room) = m_academic.edu_room_key(s.room)
        AND (o.day_of_week = s.day_of_week
             OR o.schedule_mode = 'CUSTOM_DATES' OR s.schedule_mode = 'CUSTOM_DATES')
        AND o.starts_minute < s.ends_minute AND o.ends_minute > s.starts_minute
  );

CREATE FUNCTION m_academic.edu_enforce_room_free() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE
    room_key TEXT := m_academic.edu_room_key(NEW.room);
    own RECORD;
    other RECORD;
BEGIN
    IF room_key IS NULL OR EXISTS (
        SELECT 1 FROM m_academic.edu_rooms r
        WHERE r.scope_type = NEW.scope_type AND r.scope_id = NEW.scope_id
          AND m_academic.edu_room_key(left(r.name, 60)) = room_key
          AND r.kind IN ('LAPANGAN', 'MASJID')
    ) THEN
        RETURN NEW;
    END IF;
    PERFORM pg_advisory_xact_lock(hashtext('edu_schedule_room:' || NEW.scope_id::text || room_key));
    SELECT starts_on, ends_on INTO own FROM m_academic.edu_academic_periods WHERE id = NEW.period_id;
    SELECT s.subject, g.name AS group_name INTO other
    FROM m_academic.edu_schedules s
    JOIN m_academic.edu_academic_periods p ON p.id = s.period_id
    JOIN m_academic.edu_study_groups g ON g.id = s.study_group_id
    WHERE s.id <> NEW.id AND s.scope_type = NEW.scope_type AND s.scope_id = NEW.scope_id
      AND NOT s.room_shared
      AND m_academic.edu_room_key(s.room) = room_key
      AND s.starts_minute < NEW.ends_minute AND s.ends_minute > NEW.starts_minute
      AND (s.period_id = NEW.period_id
           OR daterange(p.starts_on, p.ends_on, '[]') && daterange(own.starts_on, own.ends_on, '[]'))
      AND edu_schedule_periods_overlap(
            NEW.day_of_week, NEW.schedule_mode, NEW.cycle_length, NEW.active_weeks,
            NEW.cycle_anchor_date, NEW.specific_dates, own.starts_on,
            s.day_of_week, s.schedule_mode, s.cycle_length, s.active_weeks,
            s.cycle_anchor_date, s.specific_dates, p.starts_on)
    ORDER BY s.id LIMIT 1;
    IF FOUND THEN
        RAISE EXCEPTION '% sudah dipakai % (%) pada jam yang sama. Pilih ruang lain, atau tandai ruang dipakai bersama.',
            btrim(NEW.room), other.group_name, other.subject
            USING ERRCODE = '23P01', CONSTRAINT = 'ex_edu_schedule_room';
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER trg_edu_schedules_room_free
    BEFORE INSERT OR UPDATE OF room, room_shared, period_id, day_of_week, starts_minute, ends_minute,
        schedule_mode, cycle_length, active_weeks, cycle_anchor_date, specific_dates
    ON m_academic.edu_schedules
    FOR EACH ROW WHEN (NEW.room IS NOT NULL AND NOT NEW.room_shared)
    EXECUTE FUNCTION m_academic.edu_enforce_room_free();
