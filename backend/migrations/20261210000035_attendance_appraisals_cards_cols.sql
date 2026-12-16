-- ACT-15: kolom tambahan presensi & penilaian kinerja.

ALTER TABLE mod_attendance
    ADD COLUMN IF NOT EXISTS check_out TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS note VARCHAR(300),
    ADD COLUMN IF NOT EXISTS schedule_id UUID REFERENCES edu_schedules (id) ON DELETE SET NULL;

ALTER TABLE mod_appraisal_cycles
    ADD COLUMN IF NOT EXISTS status VARCHAR(16) NOT NULL DEFAULT 'OPEN'
        CHECK (status IN ('OPEN', 'CLOSED'));

ALTER TABLE mod_appraisals
    ADD COLUMN IF NOT EXISTS status VARCHAR(16) NOT NULL DEFAULT 'DRAFT'
        CHECK (status IN ('DRAFT', 'SUBMITTED', 'FINAL'));
