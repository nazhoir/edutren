-- Fase 4: Kepesantrenan (FR-EDU-13) — asrama putra/putri, penempatan santri,
-- tahfidz, izin keluar ber-QR gerbang, dan poskestren.

CREATE TABLE edu_dormitories (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(80) NOT NULL,
    gender VARCHAR(10) NOT NULL CHECK (gender IN ('PUTRA', 'PUTRI')),
    capacity SMALLINT NOT NULL CHECK (capacity BETWEEN 1 AND 500),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, name)
);

CREATE TABLE edu_dorm_placements (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    dormitory_id UUID NOT NULL REFERENCES edu_dormitories (id) ON DELETE RESTRICT,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    room VARCHAR(40),
    starts_on DATE NOT NULL DEFAULT CURRENT_DATE,
    ends_on DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (ends_on IS NULL OR ends_on >= starts_on)
);

-- Satu santri hanya menempati satu kamar aktif.
CREATE UNIQUE INDEX uq_edu_dorm_active_placement ON edu_dorm_placements (student_id)
    WHERE ends_on IS NULL;

CREATE TABLE edu_tahfidz_logs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    surah VARCHAR(60) NOT NULL,
    ayah_from SMALLINT NOT NULL CHECK (ayah_from > 0),
    ayah_to SMALLINT NOT NULL CHECK (ayah_to > 0),
    grade VARCHAR(10) NOT NULL CHECK (grade IN ('A', 'B', 'C', 'D')),
    note VARCHAR(200),
    recorded_on DATE NOT NULL DEFAULT CURRENT_DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (ayah_to >= ayah_from)
);

CREATE TABLE edu_leave_permits (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    purpose VARCHAR(200) NOT NULL,
    starts_at TIMESTAMPTZ NOT NULL,
    ends_at TIMESTAMPTZ NOT NULL,
    qr_token VARCHAR(32) NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'REQUESTED'
        CHECK (status IN ('REQUESTED', 'APPROVED', 'REJECTED', 'RETURNED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (ends_at > starts_at)
);

CREATE UNIQUE INDEX uq_edu_leave_qr ON edu_leave_permits (scope_id, qr_token);

CREATE TABLE edu_health_visits (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    complaint VARCHAR(200) NOT NULL,
    treatment VARCHAR(200),
    referred BOOLEAN NOT NULL DEFAULT FALSE,
    visited_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_edu_dorm_students ON edu_dorm_placements (dormitory_id);
CREATE INDEX idx_edu_tahfidz_student ON edu_tahfidz_logs (scope_id, student_id);
CREATE INDEX idx_edu_health_student ON edu_health_visits (scope_id, student_id);

DO $$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'edu_dormitories',
        'edu_dorm_placements',
        'edu_tahfidz_logs',
        'edu_leave_permits',
        'edu_health_visits'
    ]
    LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', table_name);
        EXECUTE format(
            'CREATE POLICY tenant_isolation_%I ON %I USING (postren_scope_allowed(scope_type, scope_id))',
            table_name,
            table_name
        );
    END LOOP;
END $$;