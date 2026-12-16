-- ACT-16: pengaturan akademik (tahun ajaran, mapel, penugasan mengajar, jam pelajaran, ruang, kalender).

CREATE TABLE edu_academic_years (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(40) NOT NULL,
    starts_on DATE NOT NULL,
    ends_on DATE NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'PLANNED' CHECK (status IN ('PLANNED', 'ACTIVE', 'ARCHIVED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (ends_on >= starts_on),
    UNIQUE (scope_id, name)
);

ALTER TABLE edu_academic_years ENABLE ROW LEVEL SECURITY;
ALTER TABLE edu_academic_years FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_edu_academic_years ON edu_academic_years
    USING (edutren_scope_allowed(scope_type, scope_id));

ALTER TABLE edu_academic_periods
    ADD COLUMN IF NOT EXISTS academic_year_id UUID REFERENCES edu_academic_years (id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS semester VARCHAR(12) CHECK (semester IS NULL OR semester IN ('GANJIL', 'GENAP'));

CREATE TABLE edu_subjects (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    code VARCHAR(30) NOT NULL,
    name VARCHAR(120) NOT NULL,
    category VARCHAR(20) NOT NULL CHECK (category IN ('UMUM', 'PILIHAN', 'MULOK', 'KEJURUAN', 'DINIYAH', 'KITAB')),
    weekly_hours INTEGER NOT NULL DEFAULT 2 CHECK (weekly_hours >= 0),
    kktp_default INTEGER NOT NULL DEFAULT 75 CHECK (kktp_default BETWEEN 0 AND 100),
    report_order INTEGER,
    levels TEXT,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, code)
);

ALTER TABLE edu_subjects ENABLE ROW LEVEL SECURITY;
ALTER TABLE edu_subjects FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_edu_subjects ON edu_subjects
    USING (edutren_scope_allowed(scope_type, scope_id));

ALTER TABLE edu_schedules
    ADD COLUMN IF NOT EXISTS subject_id UUID REFERENCES edu_subjects (id) ON DELETE SET NULL;

CREATE TABLE edu_teaching_assignments (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    period_id UUID NOT NULL REFERENCES edu_academic_periods (id) ON DELETE RESTRICT,
    employee_id UUID NOT NULL REFERENCES mod_employees (id) ON DELETE RESTRICT,
    subject_id UUID NOT NULL REFERENCES edu_subjects (id) ON DELETE RESTRICT,
    study_group_id UUID NOT NULL REFERENCES edu_study_groups (id) ON DELETE RESTRICT,
    weekly_hours INTEGER NOT NULL CHECK (weekly_hours >= 0),
    sk_number VARCHAR(80),
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'ENDED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE edu_teaching_assignments ENABLE ROW LEVEL SECURITY;
ALTER TABLE edu_teaching_assignments FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_edu_teaching_assignments ON edu_teaching_assignments
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE edu_time_slots (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    sequence INTEGER NOT NULL,
    label VARCHAR(60) NOT NULL,
    day_group VARCHAR(16) NOT NULL CHECK (day_group IN ('REGULER', 'JUMAT')),
    starts_minute INTEGER NOT NULL CHECK (starts_minute BETWEEN 0 AND 1439),
    ends_minute INTEGER NOT NULL CHECK (ends_minute BETWEEN 1 AND 1440),
    kind VARCHAR(20) NOT NULL CHECK (kind IN ('PELAJARAN', 'ISTIRAHAT', 'UPACARA', 'SHOLAT', 'NGAJI')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (ends_minute > starts_minute)
);

ALTER TABLE edu_time_slots ENABLE ROW LEVEL SECURITY;
ALTER TABLE edu_time_slots FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_edu_time_slots ON edu_time_slots
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE edu_rooms (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    code VARCHAR(30) NOT NULL,
    name VARCHAR(120) NOT NULL,
    kind VARCHAR(20) NOT NULL CHECK (kind IN ('KELAS', 'LAB', 'AULA', 'MASJID', 'LAPANGAN', 'PERPUSTAKAAN', 'KAMAR')),
    capacity INTEGER,
    building VARCHAR(80),
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'MAINTENANCE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, code)
);

ALTER TABLE edu_rooms ENABLE ROW LEVEL SECURITY;
ALTER TABLE edu_rooms FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_edu_rooms ON edu_rooms
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE edu_calendar_events (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    title VARCHAR(200) NOT NULL,
    kind VARCHAR(20) NOT NULL CHECK (kind IN ('LIBUR', 'UJIAN', 'KEGIATAN', 'RAPAT', 'RAPOR', 'MPLS')),
    starts_on DATE NOT NULL,
    ends_on DATE NOT NULL,
    audience VARCHAR(16) NOT NULL DEFAULT 'SEMUA' CHECK (audience IN ('SEMUA', 'SISWA', 'GURU', 'WALI')),
    is_effective_day BOOLEAN NOT NULL DEFAULT FALSE,
    note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (ends_on >= starts_on)
);

ALTER TABLE edu_calendar_events ENABLE ROW LEVEL SECURITY;
ALTER TABLE edu_calendar_events FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_edu_calendar_events ON edu_calendar_events
    USING (edutren_scope_allowed(scope_type, scope_id));
