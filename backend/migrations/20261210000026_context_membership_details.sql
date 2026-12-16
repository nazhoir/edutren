-- ACT-05: rincian penugasan akun lintas lembaga pada core_context_memberships.

ALTER TABLE core_context_memberships
    ADD COLUMN IF NOT EXISTS member_number VARCHAR(40),
    ADD COLUMN IF NOT EXISTS position_label VARCHAR(120),
    ADD COLUMN IF NOT EXISTS starts_on DATE,
    ADD COLUMN IF NOT EXISTS ends_on DATE,
    ADD COLUMN IF NOT EXISTS is_primary BOOLEAN NOT NULL DEFAULT FALSE;
