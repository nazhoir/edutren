CREATE TABLE mod_time_off_balances (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    employee_id UUID NOT NULL REFERENCES mod_employees(id),
    leave_type VARCHAR(30) NOT NULL,
    period VARCHAR(20) NOT NULL,
    quota_days INTEGER NOT NULL CHECK (quota_days >= 0),
    used_days INTEGER NOT NULL DEFAULT 0 CHECK (used_days >= 0),
    UNIQUE (scope_id, employee_id, leave_type, period)
);

CREATE TABLE mod_leave_requests (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    employee_id UUID NOT NULL REFERENCES mod_employees(id),
    leave_type VARCHAR(30) NOT NULL,
    start_date DATE NOT NULL,
    end_date DATE NOT NULL,
    reason TEXT,
    status VARCHAR(20) NOT NULL DEFAULT 'PENDING'
        CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED')),
    decided_by UUID REFERENCES core_users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (end_date >= start_date)
);

CREATE TABLE mod_substitute_triggers (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    leave_request_id UUID NOT NULL REFERENCES mod_leave_requests(id),
    employee_id UUID NOT NULL REFERENCES mod_employees(id),
    start_date DATE NOT NULL,
    end_date DATE NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'OPEN'
        CHECK (status IN ('OPEN', 'ASSIGNED', 'CLOSED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE mod_payroll_runs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    period VARCHAR(20) NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'DRAFT'
        CHECK (status IN ('DRAFT', 'POSTED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, period)
);

CREATE TABLE mod_payslips (
    id UUID PRIMARY KEY,
    run_id UUID NOT NULL REFERENCES mod_payroll_runs(id) ON DELETE CASCADE,
    employee_id UUID NOT NULL REFERENCES mod_employees(id),
    base_minor BIGINT NOT NULL CHECK (base_minor >= 0),
    teaching_hours INTEGER NOT NULL DEFAULT 0 CHECK (teaching_hours >= 0),
    substitute_hours INTEGER NOT NULL DEFAULT 0 CHECK (substitute_hours >= 0),
    expenses_minor BIGINT NOT NULL DEFAULT 0 CHECK (expenses_minor >= 0),
    employer_bpjs_minor BIGINT NOT NULL DEFAULT 0 CHECK (employer_bpjs_minor >= 0),
    pph21_minor BIGINT NOT NULL DEFAULT 0 CHECK (pph21_minor >= 0),
    gross_minor BIGINT NOT NULL CHECK (gross_minor >= 0),
    net_minor BIGINT NOT NULL CHECK (net_minor >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (run_id, employee_id)
);

CREATE TABLE mod_applicants (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    full_name VARCHAR(200) NOT NULL,
    email VARCHAR(200),
    phone VARCHAR(25),
    position VARCHAR(120) NOT NULL,
    nik VARCHAR(20),
    birth_date DATE,
    stage VARCHAR(30) NOT NULL DEFAULT 'APPLIED'
        CHECK (stage IN ('APPLIED', 'SCREENING', 'INTERVIEW', 'OFFER', 'HIRED', 'REJECTED')),
    source VARCHAR(60),
    converted_employee_id UUID REFERENCES mod_employees(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE mod_appraisal_cycles (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(120) NOT NULL,
    period VARCHAR(20) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, name, period)
);

CREATE TABLE mod_appraisals (
    id UUID PRIMARY KEY,
    cycle_id UUID NOT NULL REFERENCES mod_appraisal_cycles(id) ON DELETE CASCADE,
    employee_id UUID NOT NULL REFERENCES mod_employees(id),
    kpi_score INTEGER NOT NULL CHECK (kpi_score BETWEEN 0 AND 100),
    supervision_note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (cycle_id, employee_id)
);
