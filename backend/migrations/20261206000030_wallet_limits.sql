ALTER TABLE mod_wallets
    ADD COLUMN pin_hash TEXT,
    ADD COLUMN daily_limit_minor BIGINT NOT NULL DEFAULT 0 CHECK (daily_limit_minor >= 0),
    ADD COLUMN spent_today_minor BIGINT NOT NULL DEFAULT 0 CHECK (spent_today_minor >= 0),
    ADD COLUMN spending_date DATE;

CREATE TABLE mod_savings_withdrawals (
    id UUID PRIMARY KEY,
    savings_id UUID NOT NULL REFERENCES mod_savings(id),
    wallet_id UUID NOT NULL REFERENCES mod_wallets(id),
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    status VARCHAR(20) NOT NULL DEFAULT 'PENDING'
        CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED')),
    authorized_by UUID NOT NULL REFERENCES core_users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
