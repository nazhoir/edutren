CREATE TABLE mod_employee_educations (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    employee_id UUID NOT NULL REFERENCES mod_employees(id),
    level VARCHAR(40) NOT NULL,
    year_in INTEGER,
    year_out INTEGER NOT NULL,
    diploma_number TEXT,
    diploma_key TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (employee_id, level)
);

ALTER TABLE mod_employees ADD COLUMN IF NOT EXISTS birth_place VARCHAR(100);
ALTER TABLE mod_employees ADD COLUMN IF NOT EXISTS gender CHAR(1);
ALTER TABLE mod_employees ADD COLUMN IF NOT EXISTS marital_status VARCHAR(20);
ALTER TABLE mod_employees ADD COLUMN IF NOT EXISTS spouse_name VARCHAR(200);

ALTER TABLE mod_applicants ADD COLUMN IF NOT EXISTS birth_place VARCHAR(100);
ALTER TABLE mod_applicants ADD COLUMN IF NOT EXISTS gender CHAR(1);
ALTER TABLE mod_applicants ADD COLUMN IF NOT EXISTS marital_status VARCHAR(20);
ALTER TABLE mod_applicants ADD COLUMN IF NOT EXISTS spouse_name VARCHAR(200);
ALTER TABLE mod_applicants ADD COLUMN IF NOT EXISTS highest_education VARCHAR(40);
ALTER TABLE mod_applicants ADD COLUMN IF NOT EXISTS diploma_number TEXT;
ALTER TABLE mod_applicants ADD COLUMN IF NOT EXISTS diploma_key TEXT;
ALTER TABLE mod_applicants ADD COLUMN IF NOT EXISTS sd_diploma_key TEXT;
