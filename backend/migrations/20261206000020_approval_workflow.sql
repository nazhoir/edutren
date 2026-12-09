CREATE TABLE mod_approval_categories (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    code VARCHAR(50) NOT NULL,
    name VARCHAR(120) NOT NULL,
    min_amount_minor BIGINT NOT NULL DEFAULT 0 CHECK (min_amount_minor >= 0),
    UNIQUE (scope_id, code)
);

CREATE TABLE mod_approval_steps (
    id UUID PRIMARY KEY,
    category_id UUID NOT NULL REFERENCES mod_approval_categories(id) ON DELETE CASCADE,
    step_order INTEGER NOT NULL CHECK (step_order >= 1),
    approver_role VARCHAR(60) NOT NULL,
    UNIQUE (category_id, step_order)
);

ALTER TABLE mod_approval_requests
    ADD COLUMN category_id UUID REFERENCES mod_approval_categories(id),
    ADD COLUMN current_step INTEGER NOT NULL DEFAULT 1 CHECK (current_step >= 1);
