-- Fase rapor: periode pengisian rapor per jenis (10 jenis) per tahun ajaran,
-- semester, dan kelas. `rpt_cards` tetap menyimpan rapor per siswa; tabel ini
-- mengelola jadwal/definisi pengisian yang dipakai admin dan guru.

CREATE TABLE rpt_report_periods (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(120) NOT NULL,
    report_type VARCHAR(30) NOT NULL CHECK (report_type IN (
        'HARIAN', 'MINGGUAN', 'BULANAN', 'PTS', 'PAS', 'PAT',
        'SEMESTER_GANJIL', 'SEMESTER_GENAP', 'KENAIKAN_KELAS', 'PROJEK'
    )),
    period_id UUID NOT NULL REFERENCES edu_academic_periods (id) ON DELETE RESTRICT,
    semester VARCHAR(10) NOT NULL CHECK (semester IN ('GANJIL', 'GENAP')),
    study_group_id UUID REFERENCES edu_study_groups (id) ON DELETE SET NULL,
    fill_starts_on DATE NOT NULL,
    fill_ends_on DATE NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'ACTIVE', 'COMPLETED')),
    note VARCHAR(500),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (fill_ends_on >= fill_starts_on),
    UNIQUE (scope_id, name)
);

CREATE INDEX idx_rpt_report_periods_period ON rpt_report_periods (scope_id, period_id);
CREATE INDEX idx_rpt_report_periods_type ON rpt_report_periods (scope_id, report_type);

ALTER TABLE rpt_report_periods ENABLE ROW LEVEL SECURITY;
ALTER TABLE rpt_report_periods FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_rpt_report_periods ON rpt_report_periods
    USING (postren_scope_allowed(scope_type, scope_id));
