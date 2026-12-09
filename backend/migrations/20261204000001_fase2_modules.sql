CREATE TABLE mod_id_card_templates (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(120) NOT NULL,
    size_code VARCHAR(10) NOT NULL DEFAULT 'CR80',
    front_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    back_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, name)
);

CREATE TABLE mod_id_cards (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    template_id UUID REFERENCES mod_id_card_templates(id),
    person_id UUID NOT NULL,
    holder_name VARCHAR(200) NOT NULL,
    card_uid VARCHAR(32),
    qr_payload TEXT NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'ACTIVE'
        CHECK (status IN ('ACTIVE', 'REVOKED', 'EXPIRED')),
    issued_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, card_uid)
);

CREATE TABLE mod_wallets (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    person_id UUID NOT NULL,
    person_type VARCHAR(20) NOT NULL CHECK (person_type IN ('GTK', 'STUDENT')),
    balance_minor BIGINT NOT NULL DEFAULT 0 CHECK (balance_minor >= 0),
    card_uid VARCHAR(32),
    fingerprint_hash VARCHAR(64),
    status VARCHAR(20) NOT NULL DEFAULT 'ACTIVE'
        CHECK (status IN ('ACTIVE', 'FROZEN')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, person_id, person_type)
);

CREATE TABLE mod_wallet_transactions (
    id UUID PRIMARY KEY,
    wallet_id UUID NOT NULL REFERENCES mod_wallets(id),
    tx_type VARCHAR(20) NOT NULL CHECK (tx_type IN ('TOPUP', 'DEBIT', 'TRANSFER_IN', 'TRANSFER_OUT')),
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    reference TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE mod_savings (
    id UUID PRIMARY KEY,
    wallet_id UUID NOT NULL REFERENCES mod_wallets(id),
    name VARCHAR(120) NOT NULL,
    target_minor BIGINT NOT NULL CHECK (target_minor > 0),
    saved_minor BIGINT NOT NULL DEFAULT 0 CHECK (saved_minor >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE mod_inventory_warehouses (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    code VARCHAR(40) NOT NULL,
    name VARCHAR(120) NOT NULL,
    UNIQUE (scope_id, code)
);

CREATE TABLE mod_inventory_items (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    warehouse_id UUID NOT NULL REFERENCES mod_inventory_warehouses(id),
    sku VARCHAR(60) NOT NULL,
    name VARCHAR(160) NOT NULL,
    unit VARCHAR(20) NOT NULL DEFAULT 'pcs',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, sku)
);

CREATE TABLE mod_inventory_stock (
    item_id UUID PRIMARY KEY REFERENCES mod_inventory_items(id) ON DELETE CASCADE,
    quantity BIGINT NOT NULL DEFAULT 0 CHECK (quantity >= 0),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE mod_pos_sales (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    sale_number VARCHAR(80) NOT NULL,
    payment_method VARCHAR(20) NOT NULL CHECK (payment_method IN ('CASH', 'QRIS', 'WALLET_CARD', 'WALLET_FINGERPRINT')),
    total_minor BIGINT NOT NULL CHECK (total_minor >= 0),
    client_nonce VARCHAR(120) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    synced_at TIMESTAMPTZ,
    UNIQUE (scope_id, client_nonce)
);

CREATE TABLE mod_pos_sale_items (
    id UUID PRIMARY KEY,
    sale_id UUID NOT NULL REFERENCES mod_pos_sales(id) ON DELETE CASCADE,
    item_id UUID NOT NULL REFERENCES mod_inventory_items(id),
    quantity BIGINT NOT NULL CHECK (quantity > 0),
    price_minor BIGINT NOT NULL CHECK (price_minor >= 0)
);

CREATE TABLE mod_expense_claims (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    employee_id UUID NOT NULL REFERENCES mod_employees(id),
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    receipt_key TEXT NOT NULL,
    note TEXT,
    status VARCHAR(20) NOT NULL DEFAULT 'PENDING'
        CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED', 'PAID')),
    approval_id UUID REFERENCES mod_approval_requests(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE mod_accounts (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    code VARCHAR(30) NOT NULL,
    name VARCHAR(160) NOT NULL,
    category VARCHAR(30) NOT NULL CHECK (category IN ('ASSET', 'LIABILITY', 'EQUITY', 'REVENUE', 'EXPENSE')),
    UNIQUE (scope_id, code)
);

CREATE TABLE mod_journals (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    journal_number VARCHAR(80) NOT NULL,
    description TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, journal_number)
);

CREATE TABLE mod_journal_lines (
    id UUID PRIMARY KEY,
    journal_id UUID NOT NULL REFERENCES mod_journals(id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES mod_accounts(id),
    debit_minor BIGINT NOT NULL DEFAULT 0 CHECK (debit_minor >= 0),
    credit_minor BIGINT NOT NULL DEFAULT 0 CHECK (credit_minor >= 0)
);

CREATE TABLE mod_budgets (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(120) NOT NULL,
    period VARCHAR(20) NOT NULL,
    amount_minor BIGINT NOT NULL CHECK (amount_minor >= 0),
    UNIQUE (scope_id, name, period)
);

CREATE TABLE mod_assets (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    asset_code VARCHAR(60) NOT NULL,
    name VARCHAR(160) NOT NULL,
    purchase_minor BIGINT NOT NULL CHECK (purchase_minor >= 0),
    useful_life_months INTEGER NOT NULL CHECK (useful_life_months > 0),
    acquired_at DATE NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'IN_USE'
        CHECK (status IN ('IN_USE', 'DAMAGED', 'DISPOSED')),
    UNIQUE (scope_id, asset_code)
);

CREATE TABLE mod_asset_tickets (
    id UUID PRIMARY KEY,
    asset_id UUID NOT NULL REFERENCES mod_assets(id),
    note TEXT NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'OPEN'
        CHECK (status IN ('OPEN', 'IN_PROGRESS', 'CLOSED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE mod_asset_loans (
    id UUID PRIMARY KEY,
    asset_id UUID NOT NULL REFERENCES mod_assets(id),
    borrower VARCHAR(160) NOT NULL,
    due_at DATE NOT NULL,
    returned_at DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
