-- T-091 (K-21): tarif payroll berlaku-tanggal sebagai data, bukan konstanta kode.
-- Honor mengajar/pengganti, BPJS (Kesehatan, JHT, JP, JKK, JKM), dan PPh 21 TER
-- (PP 58/2023, PMK 168/2023) diatur admin per ruang kerja dengan sumber regulasi.

CREATE TABLE mod_payroll_rate_configs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    effective_from DATE NOT NULL,
    effective_to DATE,
    source VARCHAR(200) NOT NULL,
    teaching_rate_minor BIGINT NOT NULL CHECK (teaching_rate_minor >= 0),
    substitute_rate_minor BIGINT NOT NULL CHECK (substitute_rate_minor >= 0),
    bpjs_kesehatan_employee_bp INTEGER NOT NULL CHECK (bpjs_kesehatan_employee_bp >= 0),
    bpjs_kesehatan_employer_bp INTEGER NOT NULL CHECK (bpjs_kesehatan_employer_bp >= 0),
    bpjs_kesehatan_cap_minor BIGINT NOT NULL CHECK (bpjs_kesehatan_cap_minor >= 0),
    bpjs_jht_employee_bp INTEGER NOT NULL CHECK (bpjs_jht_employee_bp >= 0),
    bpjs_jht_employer_bp INTEGER NOT NULL CHECK (bpjs_jht_employer_bp >= 0),
    bpjs_jp_employee_bp INTEGER NOT NULL CHECK (bpjs_jp_employee_bp >= 0),
    bpjs_jp_employer_bp INTEGER NOT NULL CHECK (bpjs_jp_employer_bp >= 0),
    bpjs_jp_cap_minor BIGINT NOT NULL CHECK (bpjs_jp_cap_minor >= 0),
    bpjs_jkk_employer_bp INTEGER NOT NULL CHECK (bpjs_jkk_employer_bp >= 0),
    bpjs_jkm_employer_bp INTEGER NOT NULL CHECK (bpjs_jkm_employer_bp >= 0),
    default_ter_category VARCHAR(1) NOT NULL DEFAULT 'A'
        CHECK (default_ter_category IN ('A', 'B', 'C')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (effective_to IS NULL OR effective_to >= effective_from),
    UNIQUE (scope_id, effective_from)
);

ALTER TABLE mod_payroll_rate_configs ENABLE ROW LEVEL SECURITY;
ALTER TABLE mod_payroll_rate_configs FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_payroll_rate_configs ON mod_payroll_rate_configs
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE mod_payroll_ter_brackets (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    config_id UUID NOT NULL REFERENCES mod_payroll_rate_configs (id) ON DELETE CASCADE,
    category VARCHAR(1) NOT NULL CHECK (category IN ('A', 'B', 'C')),
    lower_minor BIGINT NOT NULL CHECK (lower_minor >= 0),
    upper_minor BIGINT CHECK (upper_minor IS NULL OR upper_minor >= lower_minor),
    rate_bp INTEGER NOT NULL CHECK (rate_bp >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (config_id, category, lower_minor)
);

ALTER TABLE mod_payroll_ter_brackets ENABLE ROW LEVEL SECURITY;
ALTER TABLE mod_payroll_ter_brackets FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_payroll_ter_brackets ON mod_payroll_ter_brackets
    USING (postren_scope_allowed(scope_type, scope_id));

-- Salinan tarif, potongan BPJS pegawai, dan hari alpa disimpan di slip agar histori tetap.
ALTER TABLE mod_payslips
    ADD COLUMN IF NOT EXISTS employee_bpjs_minor BIGINT NOT NULL DEFAULT 0
        CHECK (employee_bpjs_minor >= 0),
    ADD COLUMN IF NOT EXISTS alpha_days INTEGER NOT NULL DEFAULT 0 CHECK (alpha_days >= 0),
    ADD COLUMN IF NOT EXISTS rate_snapshot JSONB;

-- Gaji pokok dan kategori TER pegawai untuk hitung massal (B-01).
ALTER TABLE mod_employees
    ADD COLUMN IF NOT EXISTS base_salary_minor BIGINT NOT NULL DEFAULT 0
        CHECK (base_salary_minor >= 0),
    ADD COLUMN IF NOT EXISTS ter_category VARCHAR(1)
        CHECK (ter_category IS NULL OR ter_category IN ('A', 'B', 'C'));
