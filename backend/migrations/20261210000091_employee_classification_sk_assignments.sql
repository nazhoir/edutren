-- K-66: fondasi sistem informasi kepegawaian (aditif, tanpa mengubah data).
--
-- Tahap ini hanya menambah tabel/kolom nullable dan indeks. Tidak ada UPDATE,
-- backfill, atau penghapusan data lama. Kolom baru diisi bertahap oleh API
-- kepegawaian pada tahap berikutnya; baris lama tetap sah dan ditandai
-- `UNVERIFIED` agar tidak dianggap terverifikasi.
--
-- Pemisahan atribut (lihat docs/1797673274_AUDIT_SISTEM_INFORMASI_KEPEGAWAIAN_DAN_RENCANA_TAHAP.md):
--   * jenis pegawai        -> mod_employees.employee_class
--   * kategori tenaga kerja -> mod_employees.workforce_category + functional_role
--   * status kepegawaian   -> mod_employees.employment_status (master hr_employment_statuses)
--                             (kolom legacy `employment_type` tidak diubah)
--   * status hidup         -> mod_employees.status (lifecycle, sudah ada)
--   * unit kerja/Satminkal -> mod_employees.satminkal_* (+ core_org_units bila dipilih)
--   * tempat penugasan     -> hr_position_assignments.unit_* (bukan scope tenancy)

-- ---------------------------------------------------------------------------
-- 1. Master data per ruang kerja
-- ---------------------------------------------------------------------------

CREATE TABLE m_employees.hr_functional_roles (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    code VARCHAR(40) NOT NULL,
    label VARCHAR(120) NOT NULL,
    workforce_category VARCHAR(30) NOT NULL
        CHECK (workforce_category IN ('PENDIDIK', 'TENAGA_KEPENDIDIKAN')),
    sort_order INTEGER NOT NULL DEFAULT 0,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, code)
);

ALTER TABLE m_employees.hr_functional_roles ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_employees.hr_functional_roles FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_hr_functional_roles ON m_employees.hr_functional_roles
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE TABLE m_employees.hr_employment_statuses (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    code VARCHAR(24) NOT NULL,
    label VARCHAR(120) NOT NULL,
    category VARCHAR(24) NOT NULL
        CHECK (category IN ('TETAP', 'TIDAK_TETAP', 'PENUGASAN', 'LAINNYA')),
    sort_order INTEGER NOT NULL DEFAULT 0,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, code)
);

ALTER TABLE m_employees.hr_employment_statuses ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_employees.hr_employment_statuses FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_hr_employment_statuses ON m_employees.hr_employment_statuses
    USING (edutren_scope_allowed(scope_type, scope_id));

-- ---------------------------------------------------------------------------
-- 2. Registri SK (keputusan kepegawaian maupun penugasan operasional)
-- ---------------------------------------------------------------------------

CREATE TABLE m_employees.hr_sk_documents (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    employee_id UUID NOT NULL REFERENCES m_employees.mod_employees (id) ON DELETE RESTRICT,
    purpose VARCHAR(24) NOT NULL
        CHECK (purpose IN ('APPOINTMENT', 'ASSIGNMENT', 'TRANSFER', 'PROMOTION', 'TERMINATION', 'OTHER')),
    decree_kind VARCHAR(32) NOT NULL
        CHECK (decree_kind IN ('SK_YAYASAN', 'SK_LEMBAGA', 'SK_PNS', 'SK_KEMENAG', 'SK_DINAS', 'SK_PT', 'LAINNYA')),
    issuer_type VARCHAR(16) NOT NULL
        CHECK (issuer_type IN ('FOUNDATION', 'INSTITUTION', 'EXTERNAL')),
    -- `issuer_id` menunjuk core_foundations/core_institutions bila internal;
    -- sengaja tanpa FK karena satu kolom dapat merujuk dua tabel berbeda.
    issuer_id UUID,
    issuer_name VARCHAR(200),
    number VARCHAR(80),
    issued_on DATE,
    effective_on DATE,
    ends_on DATE,
    title VARCHAR(200) NOT NULL,
    notes TEXT,
    -- Jalur terbit sistem (letters/sign) atau jalur unggah (file_*). Keduanya
    -- referensi lunak agar modul letters/sign dapat dicopot tanpa memutus SK.
    letter_id UUID,
    sign_document_id UUID,
    file_key TEXT,
    file_name VARCHAR(255),
    mime_type VARCHAR(100),
    size_bytes BIGINT CHECK (size_bytes IS NULL OR size_bytes > 0),
    status VARCHAR(20) NOT NULL DEFAULT 'DRAFT'
        CHECK (status IN ('DRAFT', 'SUBMITTED', 'APPROVED', 'ISSUED', 'REVOKED', 'SUPERSEDED')),
    approval_request_id UUID,
    supersedes_id UUID REFERENCES m_employees.hr_sk_documents (id) ON DELETE SET NULL,
    revoked_at TIMESTAMPTZ,
    revocation_reason TEXT,
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_by UUID,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE m_employees.hr_sk_documents ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_employees.hr_sk_documents FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_hr_sk_documents ON m_employees.hr_sk_documents
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE INDEX IF NOT EXISTS idx_sk_documents_employee
    ON m_employees.hr_sk_documents (scope_type, scope_id, employee_id);
CREATE INDEX IF NOT EXISTS idx_sk_documents_employee_status
    ON m_employees.hr_sk_documents (employee_id, status);
CREATE INDEX IF NOT EXISTS idx_sk_documents_number
    ON m_employees.hr_sk_documents (scope_id, number)
    WHERE number IS NOT NULL;

-- ---------------------------------------------------------------------------
-- 3. Riwayat status hidup/kepegawaian (append-only dari API modul)
-- ---------------------------------------------------------------------------

CREATE TABLE m_employees.hr_employment_status_history (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    employee_id UUID NOT NULL REFERENCES m_employees.mod_employees (id) ON DELETE RESTRICT,
    status VARCHAR(20) NOT NULL
        CHECK (status IN ('PENDING_SK', 'ACTIVE', 'INACTIVE', 'LEAVE', 'SUSPENDED', 'RETIRED', 'TERMINATED', 'DECEASED', 'REJECTED_SK')),
    effective_on DATE NOT NULL,
    ends_on DATE,
    reason TEXT,
    sk_id UUID REFERENCES m_employees.hr_sk_documents (id) ON DELETE SET NULL,
    created_by UUID,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE m_employees.hr_employment_status_history ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_employees.hr_employment_status_history FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_hr_employment_status_history ON m_employees.hr_employment_status_history
    USING (edutren_scope_allowed(scope_type, scope_id));

CREATE INDEX IF NOT EXISTS idx_employment_status_history_employee
    ON m_employees.hr_employment_status_history (employee_id, effective_on DESC);

-- ---------------------------------------------------------------------------
-- 4. Kolom klasifikasi & histori tanggal pada pegawai
-- ---------------------------------------------------------------------------

ALTER TABLE mod_employees
    ADD COLUMN IF NOT EXISTS employee_class VARCHAR(24),
    ADD COLUMN IF NOT EXISTS workforce_category VARCHAR(30),
    ADD COLUMN IF NOT EXISTS employment_status VARCHAR(24),
    ADD COLUMN IF NOT EXISTS functional_role VARCHAR(40),
    ADD COLUMN IF NOT EXISTS nidk VARCHAR(30),
    ADD COLUMN IF NOT EXISTS nup VARCHAR(30),
    ADD COLUMN IF NOT EXISTS started_on DATE,
    ADD COLUMN IF NOT EXISTS appointed_on DATE,
    ADD COLUMN IF NOT EXISTS satminkal_type VARCHAR(16),
    ADD COLUMN IF NOT EXISTS satminkal_id UUID,
    ADD COLUMN IF NOT EXISTS satminkal_name VARCHAR(200),
    ADD COLUMN IF NOT EXISTS data_verification_status VARCHAR(16)
        NOT NULL DEFAULT 'UNVERIFIED';

ALTER TABLE m_employees.mod_employees
    ADD CONSTRAINT mod_employees_employee_class_check
        CHECK (employee_class IS NULL OR employee_class IN ('YAYASAN', 'SATUAN_PENDIDIKAN', 'PERGURUAN_TINGGI', 'LAINNYA'));
ALTER TABLE m_employees.mod_employees
    ADD CONSTRAINT mod_employees_workforce_category_check
        CHECK (workforce_category IS NULL OR workforce_category IN ('PENDIDIK', 'TENAGA_KEPENDIDIKAN'));
ALTER TABLE m_employees.mod_employees
    ADD CONSTRAINT mod_employees_satminkal_type_check
        CHECK (satminkal_type IS NULL OR satminkal_type IN ('FOUNDATION', 'INSTITUTION', 'EXTERNAL'));
ALTER TABLE m_employees.mod_employees
    ADD CONSTRAINT mod_employees_verification_status_check
        CHECK (data_verification_status IN ('UNVERIFIED', 'NEEDS_REVIEW', 'VERIFIED'));

-- Kolom lama: batasi nilai tanpa memvalidasi data historis lebih dulu. Data
-- lama (khususnya 3.779 NIK non-16-digit di dev) dibersihkan terpisah, bukan
-- oleh migrasi ini; constraint divalidasi setelah data bersih.
ALTER TABLE mod_employees
    ADD CONSTRAINT mod_employees_lifecycle_status_check
        CHECK (status IN ('PENDING_SK', 'ACTIVE', 'INACTIVE', 'LEAVE', 'SUSPENDED', 'RETIRED', 'TERMINATED', 'DECEASED', 'REJECTED_SK'))
        NOT VALID;
ALTER TABLE mod_employees
    ADD CONSTRAINT mod_employees_gender_check
        CHECK (gender IS NULL OR gender IN ('L', 'P'))
        NOT VALID;

CREATE INDEX IF NOT EXISTS idx_employees_scope_name
    ON m_employees.mod_employees (scope_type, scope_id, lower(full_name));
CREATE INDEX IF NOT EXISTS idx_employees_scope_nip
    ON m_employees.mod_employees (scope_type, scope_id, nip) WHERE nip IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_employees_scope_nuptk
    ON m_employees.mod_employees (scope_type, scope_id, nuptk) WHERE nuptk IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_employees_scope_nidn
    ON m_employees.mod_employees (scope_type, scope_id, nidn) WHERE nidn IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_employees_scope_nidk
    ON m_employees.mod_employees (scope_type, scope_id, nidk) WHERE nidk IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_employees_scope_nup
    ON m_employees.mod_employees (scope_type, scope_id, nup) WHERE nup IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_employees_scope_member_number
    ON m_employees.mod_employees (scope_type, scope_id, member_number) WHERE member_number IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_employees_scope_employment_status
    ON m_employees.mod_employees (scope_type, scope_id, employment_status) WHERE employment_status IS NOT NULL;

-- ---------------------------------------------------------------------------
-- 5. Penugasan: unit tempat tugas, snapshot status, dan SK
-- ---------------------------------------------------------------------------

ALTER TABLE hr_position_assignments
    ADD COLUMN IF NOT EXISTS assignment_kind VARCHAR(16),
    ADD COLUMN IF NOT EXISTS unit_type VARCHAR(16),
    ADD COLUMN IF NOT EXISTS unit_id UUID,
    ADD COLUMN IF NOT EXISTS unit_label VARCHAR(200),
    ADD COLUMN IF NOT EXISTS workforce_category VARCHAR(30),
    ADD COLUMN IF NOT EXISTS employment_status VARCHAR(24),
    ADD COLUMN IF NOT EXISTS sk_id UUID REFERENCES m_employees.hr_sk_documents (id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS tmt DATE,
    ADD COLUMN IF NOT EXISTS decided_on DATE,
    ADD COLUMN IF NOT EXISTS notes TEXT;

ALTER TABLE m_employees.hr_position_assignments
    ADD CONSTRAINT hr_position_assignments_kind_check
        CHECK (assignment_kind IS NULL OR assignment_kind IN ('UTAMA', 'TAMBAHAN', 'RANGKAP', 'SEMENTARA'));
ALTER TABLE m_employees.hr_position_assignments
    ADD CONSTRAINT hr_position_assignments_unit_type_check
        CHECK (unit_type IS NULL OR unit_type IN ('FOUNDATION', 'INSTITUTION', 'UNIT'));
ALTER TABLE m_employees.hr_position_assignments
    ADD CONSTRAINT hr_position_assignments_workforce_check
        CHECK (workforce_category IS NULL OR workforce_category IN ('PENDIDIK', 'TENAGA_KEPENDIDIKAN'));

CREATE INDEX IF NOT EXISTS idx_position_assignments_employee_status
    ON m_employees.hr_position_assignments (employee_id, status);
CREATE INDEX IF NOT EXISTS idx_position_assignments_unit
    ON m_employees.hr_position_assignments (unit_type, unit_id)
    WHERE unit_id IS NOT NULL;
