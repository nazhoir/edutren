-- Modul Kartu Non-Tunai & Uang Saku. Kartu punya saldo uang saku sendiri dan
-- batas belanja harian dari wali; setiap mutasi tercatat di buku transaksi.

CREATE SCHEMA IF NOT EXISTS m_cashless_card;

-- Kartu, gelang, atau QR non-tunai.
CREATE TABLE m_cashless_card.csl_cards (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    card_uid VARCHAR(64) NOT NULL,
    holder_person_id UUID REFERENCES core_persons(id) ON DELETE SET NULL,
    holder_name VARCHAR(160) NOT NULL,
    daily_limit_minor BIGINT NOT NULL DEFAULT 0 CHECK (daily_limit_minor >= 0),
    balance_minor BIGINT NOT NULL DEFAULT 0 CHECK (balance_minor >= 0),
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'BLOCKED', 'LOST')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id, card_uid)
);

ALTER TABLE m_cashless_card.csl_cards ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_cashless_card.csl_cards FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_csl_cards ON m_cashless_card.csl_cards
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_csl_cards_scope ON m_cashless_card.csl_cards (scope_type, scope_id, created_at DESC, id DESC);

-- Mutasi saldo kartu: isi ulang dan belanja.
CREATE TABLE m_cashless_card.csl_transactions (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    card_id UUID NOT NULL REFERENCES m_cashless_card.csl_cards(id) ON DELETE CASCADE,
    kind VARCHAR(10) NOT NULL CHECK (kind IN ('TOPUP', 'PURCHASE', 'REFUND')),
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    merchant VARCHAR(120),
    client_nonce VARCHAR(64),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (card_id, client_nonce)
);

ALTER TABLE m_cashless_card.csl_transactions ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_cashless_card.csl_transactions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_csl_transactions ON m_cashless_card.csl_transactions
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_csl_transactions_scope ON m_cashless_card.csl_transactions (scope_type, scope_id, created_at DESC, id DESC);
CREATE INDEX idx_csl_transactions_card ON m_cashless_card.csl_transactions (card_id, created_at DESC);


-- Hak pakai skema setara skema modul lain (migrasi 000080/000082).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_cashless_card TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_cashless_card TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_cashless_card TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_cashless_card
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_cashless_card
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_cashless_card TO edutren_migrator;
    END IF;
END $$;
