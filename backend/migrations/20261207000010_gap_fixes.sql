-- Gap-closing migration for the Phase 1-3 audit.
-- Each block names the requirement it serves.

-- BR-OPS-01 / TC-OPS-02: POS must sell without Inventory, so a sale line cannot
-- hard-depend on mod_inventory_items.
ALTER TABLE mod_pos_sale_items
    ALTER COLUMN item_id DROP NOT NULL,
    ADD COLUMN item_name VARCHAR(160),
    ADD CONSTRAINT chk_pos_item_identity CHECK (item_id IS NOT NULL OR item_name IS NOT NULL);

-- BR-IDN-01: shared parent profile. Employees, Students and Applicants point at
-- core_persons; biodata columns that students do not have become optional.
ALTER TABLE core_persons
    ALTER COLUMN birth_place DROP NOT NULL,
    ALTER COLUMN gender DROP NOT NULL;
ALTER TABLE mod_employees ADD COLUMN person_id UUID REFERENCES core_persons(id);
ALTER TABLE mod_students ADD COLUMN person_id UUID REFERENCES core_persons(id);
ALTER TABLE mod_applicants ADD COLUMN person_id UUID REFERENCES core_persons(id);
CREATE INDEX idx_employees_person ON mod_employees (person_id);
CREATE INDEX idx_students_person ON mod_students (person_id);

-- BR-FIN-04 / TC-FIN-02: duplicate receipt detection by file hash and receipt number.
ALTER TABLE mod_expense_claims
    ADD COLUMN receipt_sha256 VARCHAR(64),
    ADD COLUMN receipt_number VARCHAR(80),
    ADD COLUMN duplicate_of_claim_id UUID REFERENCES mod_expense_claims(id);
CREATE INDEX idx_expense_claims_receipt_sha ON mod_expense_claims (scope_id, receipt_sha256)
    WHERE receipt_sha256 IS NOT NULL;
CREATE INDEX idx_expense_claims_receipt_number ON mod_expense_claims (scope_id, receipt_number)
    WHERE receipt_number IS NOT NULL;

-- BR-HR-04: approved leave is written to Attendance as CUTI_RESMI so it is never
-- counted as Alpa, and payroll gets a cut-off date.
ALTER TABLE mod_attendance
    ADD COLUMN status VARCHAR(20) NOT NULL DEFAULT 'PRESENT'
        CHECK (status IN ('PRESENT', 'CUTI_RESMI', 'ALPA'));
ALTER TABLE mod_attendance DROP CONSTRAINT mod_attendance_method_check;
ALTER TABLE mod_attendance
    ADD CONSTRAINT mod_attendance_method_check
        CHECK (method IN ('MANUAL', 'QR', 'RFID', 'GPS', 'FINGERPRINT', 'LEAVE'));
ALTER TABLE mod_payroll_runs ADD COLUMN cutoff_date DATE;

-- BR-GOV-02 / TC-GOV-02: sealed documents are immutable. Revocation is a status
-- change that records a Berita Acara; content, hash and file can never change.
ALTER TABLE mod_sign_documents
    ADD COLUMN status VARCHAR(20) NOT NULL DEFAULT 'SEALED'
        CHECK (status IN ('SEALED', 'REVOKED')),
    ADD COLUMN ip_address VARCHAR(64),
    ADD COLUMN user_agent TEXT,
    ADD COLUMN revoked_at TIMESTAMPTZ,
    ADD COLUMN revoked_by UUID REFERENCES core_users(id),
    ADD COLUMN revocation_note TEXT;

CREATE OR REPLACE FUNCTION postren_block_sealed_change() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Dokumen tersegel tidak boleh dihapus (BR-GOV-02)';
    END IF;
    IF NEW.sha256_hex IS DISTINCT FROM OLD.sha256_hex
        OR NEW.pdf_bytes IS DISTINCT FROM OLD.pdf_bytes
        OR NEW.title IS DISTINCT FROM OLD.title
        OR NEW.signed_by IS DISTINCT FROM OLD.signed_by
        OR NEW.signed_at IS DISTINCT FROM OLD.signed_at THEN
        RAISE EXCEPTION 'Isi dokumen tersegel tidak boleh diubah (BR-GOV-02)';
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER trg_sign_documents_immutable
    BEFORE UPDATE OR DELETE ON mod_sign_documents
    FOR EACH ROW EXECUTE FUNCTION postren_block_sealed_change();

-- BR-CARD-01 / BR-CARD-02: card versioning, public QR token, validity.
ALTER TABLE mod_id_cards
    ADD COLUMN card_version INTEGER NOT NULL DEFAULT 1,
    ADD COLUMN qr_token VARCHAR(64),
    ADD COLUMN valid_until DATE;
UPDATE mod_id_cards SET qr_token = replace(gen_random_uuid()::text, '-', '') || replace(gen_random_uuid()::text, '-', '')
    WHERE qr_token IS NULL;
ALTER TABLE mod_id_cards ALTER COLUMN qr_token SET NOT NULL;
CREATE UNIQUE INDEX uq_id_cards_qr_token ON mod_id_cards (qr_token);

-- BR-FIN-01: posted journals are append-only. A correction is a reversing journal.
ALTER TABLE mod_journals
    ADD COLUMN status VARCHAR(20) NOT NULL DEFAULT 'POSTED'
        CHECK (status IN ('POSTED', 'REVERSED')),
    ADD COLUMN reverses_journal_id UUID REFERENCES mod_journals(id),
    ADD COLUMN reversed_by_journal_id UUID REFERENCES mod_journals(id);

CREATE OR REPLACE FUNCTION postren_journal_append_only() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF TG_TABLE_NAME = 'mod_journals' AND TG_OP = 'UPDATE'
        AND NEW.journal_number = OLD.journal_number
        AND NEW.description = OLD.description
        AND NEW.scope_id = OLD.scope_id
        AND OLD.status = 'POSTED' AND NEW.status = 'REVERSED' THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'Jurnal terposting tidak boleh diubah atau dihapus, buat jurnal balik (BR-FIN-01)';
END $$;

CREATE TRIGGER trg_journals_append_only
    BEFORE UPDATE OR DELETE ON mod_journals
    FOR EACH ROW EXECUTE FUNCTION postren_journal_append_only();
CREATE TRIGGER trg_journal_lines_append_only
    BEFORE UPDATE OR DELETE ON mod_journal_lines
    FOR EACH ROW EXECUTE FUNCTION postren_journal_append_only();

ALTER TABLE mod_wallet_transactions DROP CONSTRAINT mod_wallet_transactions_tx_type_check;
ALTER TABLE mod_wallet_transactions
    ADD CONSTRAINT mod_wallet_transactions_tx_type_check
        CHECK (tx_type IN ('TOPUP', 'DEBIT', 'TRANSFER_IN', 'TRANSFER_OUT', 'REVERSAL'));

-- NFR-INT-04: the audit trail is append-only.
CREATE OR REPLACE FUNCTION postren_audit_append_only() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'core_audit_logs bersifat append-only (NFR-INT-04)';
END $$;

CREATE TRIGGER trg_audit_logs_append_only
    BEFORE UPDATE OR DELETE ON core_audit_logs
    FOR EACH ROW EXECUTE FUNCTION postren_audit_append_only();

-- NFR-INT-03: Idempotency-Key replay store.
CREATE TABLE core_idempotency_keys (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL,
    idem_key VARCHAR(120) NOT NULL,
    method VARCHAR(10) NOT NULL,
    path TEXT NOT NULL,
    request_hash VARCHAR(64) NOT NULL,
    response_status SMALLINT,
    response_body BYTEA,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (user_id, idem_key, method, path)
);
CREATE INDEX idx_idempotency_created ON core_idempotency_keys (created_at);

-- NFR-SEC-01: tables the first RLS pass missed.
ALTER TABLE mod_inventory_warehouses ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_inventory_warehouses ON mod_inventory_warehouses
    USING (postren_scope_allowed(scope_type, scope_id));

ALTER TABLE mod_inventory_items ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_inventory_items ON mod_inventory_items
    USING (postren_scope_allowed(scope_type, scope_id));

ALTER TABLE mod_inventory_stock ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_child_inventory_stock ON mod_inventory_stock
    USING (EXISTS (SELECT 1 FROM mod_inventory_items p
                   WHERE p.id = mod_inventory_stock.item_id
                     AND postren_scope_allowed(p.scope_type, p.scope_id)));

ALTER TABLE mod_savings_withdrawals ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_child_savings_withdrawals ON mod_savings_withdrawals
    USING (EXISTS (SELECT 1 FROM mod_wallets p
                   WHERE p.id = mod_savings_withdrawals.wallet_id
                     AND postren_scope_allowed(p.scope_type, p.scope_id)));
