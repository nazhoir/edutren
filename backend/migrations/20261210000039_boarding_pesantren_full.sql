-- ACT-19: fitur penuh pesantren/asrama (halaqah, ujian tahfidz, kitab, ibadah, pelanggaran, sambang, inspeksi kamar).

CREATE TABLE pst_halaqahs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(120) NOT NULL,
    teacher_employee_id UUID REFERENCES mod_employees (id) ON DELETE SET NULL,
    schedule_label VARCHAR(120),
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pst_halaqahs ENABLE ROW LEVEL SECURITY;
ALTER TABLE pst_halaqahs FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pst_halaqahs ON pst_halaqahs
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE pst_halaqah_members (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    halaqah_id UUID NOT NULL REFERENCES pst_halaqahs (id) ON DELETE CASCADE,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    joined_on DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (halaqah_id, student_id)
);

ALTER TABLE pst_halaqah_members ENABLE ROW LEVEL SECURITY;
ALTER TABLE pst_halaqah_members FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pst_halaqah_members ON pst_halaqah_members
    USING (edutren_scope_allowed(scope_type, scope_id));

ALTER TABLE edu_dorm_placements
    ADD COLUMN IF NOT EXISTS status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE'
        CHECK (status IN ('ACTIVE', 'ENDED'));

ALTER TABLE edu_leave_permits
    ADD COLUMN IF NOT EXISTS kind VARCHAR(20);

ALTER TABLE edu_tahfidz_logs
    ADD COLUMN IF NOT EXISTS kind VARCHAR(20),
    ADD COLUMN IF NOT EXISTS juz SMALLINT,
    ADD COLUMN IF NOT EXISTS halaqah_id UUID REFERENCES pst_halaqahs (id) ON DELETE SET NULL;

CREATE TABLE pst_tahfidz_exams (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    juz SMALLINT NOT NULL CHECK (juz BETWEEN 1 AND 30),
    examined_on DATE NOT NULL,
    fluency_score NUMERIC(5, 2),
    tajwid_score NUMERIC(5, 2),
    fashahah_score NUMERIC(5, 2),
    total_score NUMERIC(5, 2),
    result VARCHAR(16) NOT NULL DEFAULT 'PENDING' CHECK (result IN ('PENDING', 'PASSED', 'RETRY')),
    certificate_number VARCHAR(80),
    examiner_employee_id UUID REFERENCES mod_employees (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pst_tahfidz_exams ENABLE ROW LEVEL SECURITY;
ALTER TABLE pst_tahfidz_exams FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pst_tahfidz_exams ON pst_tahfidz_exams
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE pst_kitabs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    title VARCHAR(160) NOT NULL,
    author VARCHAR(160),
    fan VARCHAR(60),
    total_pages INTEGER,
    level_label VARCHAR(40),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pst_kitabs ENABLE ROW LEVEL SECURITY;
ALTER TABLE pst_kitabs FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pst_kitabs ON pst_kitabs
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE pst_kitab_progress (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    kitab_id UUID NOT NULL REFERENCES pst_kitabs (id) ON DELETE CASCADE,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    current_page INTEGER NOT NULL DEFAULT 0,
    status VARCHAR(16) NOT NULL DEFAULT 'LEARNING' CHECK (status IN ('LEARNING', 'COMPLETED')),
    note TEXT,
    recorded_on DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pst_kitab_progress ENABLE ROW LEVEL SECURITY;
ALTER TABLE pst_kitab_progress FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pst_kitab_progress ON pst_kitab_progress
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE pst_prayer_attendance (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    prayer_date DATE NOT NULL,
    prayer VARCHAR(16) NOT NULL CHECK (prayer IN ('SUBUH', 'DZUHUR', 'ASHAR', 'MAGHRIB', 'ISYA')),
    status VARCHAR(16) NOT NULL CHECK (status IN ('PRESENT', 'LATE', 'SICK', 'PERMIT', 'ABSENT')),
    note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (student_id, prayer_date, prayer)
);

ALTER TABLE pst_prayer_attendance ENABLE ROW LEVEL SECURITY;
ALTER TABLE pst_prayer_attendance FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pst_prayer_attendance ON pst_prayer_attendance
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE pst_violations (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    occurred_on DATE NOT NULL,
    category VARCHAR(40) NOT NULL,
    description TEXT NOT NULL,
    sanction TEXT,
    points INTEGER NOT NULL DEFAULT 0,
    status VARCHAR(16) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'PROCESSED', 'CLOSED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pst_violations ENABLE ROW LEVEL SECURITY;
ALTER TABLE pst_violations FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pst_violations ON pst_violations
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE pst_visits (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    visitor_name VARCHAR(160) NOT NULL,
    visit_date DATE NOT NULL,
    slot_label VARCHAR(60),
    qr_token VARCHAR(80),
    status VARCHAR(16) NOT NULL DEFAULT 'BOOKED' CHECK (status IN ('BOOKED', 'CHECKED_IN', 'DONE', 'CANCELLED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pst_visits ENABLE ROW LEVEL SECURITY;
ALTER TABLE pst_visits FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pst_visits ON pst_visits
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE pst_room_inspections (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    dormitory_id UUID NOT NULL REFERENCES edu_dormitories (id) ON DELETE CASCADE,
    inspected_on DATE NOT NULL,
    score INTEGER NOT NULL CHECK (score BETWEEN 0 AND 100),
    inspector_name VARCHAR(160),
    note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE pst_room_inspections ENABLE ROW LEVEL SECURITY;
ALTER TABLE pst_room_inspections FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_pst_room_inspections ON pst_room_inspections
    USING (edutren_scope_allowed(scope_type, scope_id));
