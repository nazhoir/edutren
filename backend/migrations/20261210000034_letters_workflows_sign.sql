-- ACT-14: templat surat, ajuan surat portal, surat masuk, dan disposisi.

CREATE TABLE ltr_templates (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(160) NOT NULL,
    category VARCHAR(24) NOT NULL CHECK (category IN (
        'KETERANGAN', 'REKOMENDASI', 'TUGAS', 'UNDANGAN', 'KEPUTUSAN',
        'PANGGILAN', 'PEMBERITAHUAN', 'IZIN', 'MUTASI', 'EDARAN'
    )),
    classification_code VARCHAR(20) NOT NULL,
    body TEXT NOT NULL,
    signer_role VARCHAR(100) NOT NULL,
    requestable BOOLEAN NOT NULL DEFAULT FALSE,
    requires_approval BOOLEAN NOT NULL DEFAULT TRUE,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE ltr_templates ENABLE ROW LEVEL SECURITY;
ALTER TABLE ltr_templates FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_ltr_templates ON ltr_templates
    USING (postren_scope_allowed(scope_type, scope_id));

ALTER TABLE mod_letters
    ADD COLUMN IF NOT EXISTS status VARCHAR(20) NOT NULL DEFAULT 'DRAFT'
        CHECK (status IN ('DRAFT', 'PENDING', 'APPROVED', 'SIGNED', 'REVOKED')),
    ADD COLUMN IF NOT EXISTS template_id UUID REFERENCES ltr_templates (id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS recipient VARCHAR(200),
    ADD COLUMN IF NOT EXISTS classification_code VARCHAR(20),
    ADD COLUMN IF NOT EXISTS letter_date DATE;

CREATE TABLE ltr_requests (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    request_number VARCHAR(50),
    template_id UUID NOT NULL REFERENCES ltr_templates (id) ON DELETE RESTRICT,
    requester_kind VARCHAR(16) NOT NULL CHECK (requester_kind IN ('SISWA', 'WALI', 'GURU', 'PEGAWAI')),
    requester_name VARCHAR(200) NOT NULL,
    requester_user_id UUID REFERENCES core_users (id) ON DELETE SET NULL,
    student_id UUID REFERENCES mod_students (id) ON DELETE SET NULL,
    purpose TEXT NOT NULL,
    needed_by DATE,
    letter_id UUID REFERENCES mod_letters (id) ON DELETE SET NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'SUBMITTED' CHECK (status IN (
        'SUBMITTED', 'PROCESSING', 'APPROVED', 'SIGNED', 'DONE', 'REJECTED'
    )),
    note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE ltr_requests ENABLE ROW LEVEL SECURITY;
ALTER TABLE ltr_requests FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_ltr_requests ON ltr_requests
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE ltr_incoming (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    agenda_number VARCHAR(50),
    received_on DATE NOT NULL,
    letter_number VARCHAR(100) NOT NULL,
    letter_date DATE,
    sender VARCHAR(200) NOT NULL,
    subject VARCHAR(300) NOT NULL,
    nature VARCHAR(16) NOT NULL DEFAULT 'BIASA' CHECK (nature IN ('BIASA', 'PENTING', 'SEGERA', 'RAHASIA')),
    attachment_key TEXT,
    status VARCHAR(16) NOT NULL DEFAULT 'NEW' CHECK (status IN ('NEW', 'DISPOSED', 'DONE', 'ARCHIVED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE ltr_incoming ENABLE ROW LEVEL SECURITY;
ALTER TABLE ltr_incoming FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_ltr_incoming ON ltr_incoming
    USING (postren_scope_allowed(scope_type, scope_id));

CREATE TABLE ltr_dispositions (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    incoming_id UUID NOT NULL REFERENCES ltr_incoming (id) ON DELETE CASCADE,
    to_employee_id UUID NOT NULL REFERENCES mod_employees (id) ON DELETE RESTRICT,
    instruction VARCHAR(24) NOT NULL CHECK (instruction IN (
        'TINDAK_LANJUTI', 'PELAJARI', 'HADIRI', 'ARSIPKAN', 'SIAPKAN_JAWABAN'
    )),
    note TEXT,
    due_on DATE,
    status VARCHAR(16) NOT NULL DEFAULT 'SENT' CHECK (status IN ('SENT', 'READ', 'DONE')),
    response TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE ltr_dispositions ENABLE ROW LEVEL SECURITY;
ALTER TABLE ltr_dispositions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_ltr_dispositions ON ltr_dispositions
    USING (postren_scope_allowed(scope_type, scope_id));
