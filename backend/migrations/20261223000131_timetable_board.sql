-- Timetable board: school days, teacher presence days, and bell times per weekday.
CREATE TABLE m_academic.edu_timetable_settings (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    -- ISO weekdays, 1 = Monday.
    school_days SMALLINT[] NOT NULL DEFAULT '{1,2,3,4,5,6}'
        CHECK (cardinality(school_days) > 0 AND school_days <@ '{1,2,3,4,5,6,7}'::smallint[]),
    -- {employee_id: [weekdays]}; a teacher without an entry is present every school day.
    teacher_days JSONB NOT NULL DEFAULT '{}'::jsonb CHECK (jsonb_typeof(teacher_days) = 'object'),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id)
);

ALTER TABLE m_academic.edu_timetable_settings ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_academic.edu_timetable_settings FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_edu_timetable_settings ON m_academic.edu_timetable_settings
    USING (edutren_scope_allowed(scope_type, scope_id));

-- REGULER is the default bell pattern; a weekday with its own rows uses those instead.
ALTER TABLE m_academic.edu_time_slots
    DROP CONSTRAINT edu_time_slots_day_group_check,
    ADD CONSTRAINT edu_time_slots_day_group_check CHECK (day_group IN
        ('REGULER', 'SENIN', 'SELASA', 'RABU', 'KAMIS', 'JUMAT', 'SABTU', 'MINGGU'));

-- The teacher check compared schedules of every semester, so last semester's timetable
-- blocked the next one.
CREATE OR REPLACE FUNCTION edu_enforce_schedule_no_conflict()
 RETURNS trigger
 LANGUAGE plpgsql
AS $function$
DECLARE
    new_period_start DATE;
    new_period_end DATE;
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

    SELECT starts_on, ends_on INTO new_period_start, new_period_end FROM edu_academic_periods WHERE id = NEW.period_id;

    -- 1. Teacher clash: same time in overlapping weeks or dates.
    IF NEW.employee_id IS NOT NULL THEN
        FOR other IN
            SELECT s.id, s.day_of_week, s.schedule_mode, s.cycle_length, s.active_weeks,
                   s.cycle_anchor_date, s.specific_dates, p.starts_on AS period_start
            FROM edu_schedules s
            JOIN edu_academic_periods p ON p.id = s.period_id
            WHERE s.id <> NEW.id
              AND s.employee_id = NEW.employee_id
              -- Schedules of a semester that does not run at the same time never clash.
              AND (s.period_id = NEW.period_id
                   OR daterange(p.starts_on, p.ends_on, '[]') && daterange(new_period_start, new_period_end, '[]'))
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

    -- 2. Class clash: same time in overlapping weeks or dates with shared students.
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
END $function$;
