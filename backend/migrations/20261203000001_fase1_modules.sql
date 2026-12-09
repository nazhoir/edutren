CREATE TABLE mod_approval_requests (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    module_code VARCHAR(50) NOT NULL,
    entity_id UUID NOT NULL,
    stage VARCHAR(60) NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'PENDING'
        CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED')),
    decision_note TEXT,
    requester_id UUID NOT NULL REFERENCES core_users(id),
    decided_by UUID REFERENCES core_users(id),
    decided_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_approval_requests_scope
    ON mod_approval_requests (scope_type, scope_id, status, created_at DESC);

CREATE TABLE mod_sign_documents (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    title VARCHAR(200) NOT NULL,
    sha256_hex VARCHAR(64) NOT NULL,
    verification_url TEXT NOT NULL,
    pdf_bytes BYTEA NOT NULL,
    signed_by UUID NOT NULL REFERENCES core_users(id),
    signed_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_sign_documents_scope
    ON mod_sign_documents (scope_type, scope_id, created_at DESC);

CREATE TABLE mod_letters (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    letter_number VARCHAR(80) NOT NULL,
    title VARCHAR(200) NOT NULL,
    body TEXT NOT NULL,
    sign_document_id UUID REFERENCES mod_sign_documents(id),
    created_by UUID NOT NULL REFERENCES core_users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, letter_number)
);

CREATE TABLE mod_employees (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    nik VARCHAR(20) NOT NULL,
    full_name VARCHAR(200) NOT NULL,
    birth_date DATE NOT NULL,
    education VARCHAR(120),
    position VARCHAR(120),
    status VARCHAR(20) NOT NULL DEFAULT 'ACTIVE',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, nik)
);

CREATE TABLE mod_students (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    nik VARCHAR(20) NOT NULL,
    full_name VARCHAR(200) NOT NULL,
    birth_date DATE NOT NULL,
    grade VARCHAR(40),
    status VARCHAR(20) NOT NULL DEFAULT 'ACTIVE',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, nik)
);

CREATE TABLE mod_attendance (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    person_id UUID NOT NULL,
    person_type VARCHAR(20) NOT NULL CHECK (person_type IN ('GTK', 'STUDENT')),
    attendance_date DATE NOT NULL,
    method VARCHAR(20) NOT NULL CHECK (method IN ('MANUAL', 'QR', 'RFID', 'GPS', 'FINGERPRINT')),
    check_in TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    latitude DOUBLE PRECISION,
    longitude DOUBLE PRECISION,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, person_id, attendance_date)
);

CREATE TABLE mod_invoices (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    invoice_number VARCHAR(80) NOT NULL,
    student_id UUID NOT NULL REFERENCES mod_students(id),
    total_minor BIGINT NOT NULL CHECK (total_minor >= 0),
    paid_minor BIGINT NOT NULL DEFAULT 0 CHECK (paid_minor >= 0),
    status VARCHAR(20) NOT NULL DEFAULT 'UNPAID'
        CHECK (status IN ('UNPAID', 'PARTIAL', 'PAID')),
    channel VARCHAR(20),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, invoice_number)
);

CREATE TABLE mod_invoice_ledgers (
    id UUID PRIMARY KEY,
    invoice_id UUID NOT NULL REFERENCES mod_invoices(id) ON DELETE CASCADE,
    label VARCHAR(120) NOT NULL,
    amount_minor BIGINT NOT NULL CHECK (amount_minor >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
