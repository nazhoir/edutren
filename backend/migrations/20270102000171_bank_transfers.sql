-- Bank accounts families transfer to, and the transfers they report with a picture as proof.
-- Until a payment provider is connected this is how a bill is paid from home.
CREATE TABLE m_invoicing.mod_payment_accounts (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    bank_name VARCHAR(60) NOT NULL,
    account_number VARCHAR(40) NOT NULL,
    account_holder VARCHAR(120) NOT NULL,
    note VARCHAR(300),
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id, bank_name, account_number)
);

CREATE TABLE m_invoicing.mod_payment_confirmations (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    invoice_id UUID NOT NULL REFERENCES m_invoicing.mod_invoices (id),
    account_id UUID REFERENCES m_invoicing.mod_payment_accounts (id) ON DELETE SET NULL,
    -- As the family saw it, so the record survives a change of account.
    account_label VARCHAR(240) NOT NULL,
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    paid_on DATE NOT NULL,
    sender_name VARCHAR(120) NOT NULL,
    proof_file_key VARCHAR(120) NOT NULL,
    note VARCHAR(300),
    status VARCHAR(20) NOT NULL DEFAULT 'PENDING' CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED')),
    submitted_by UUID NOT NULL REFERENCES core_users (id),
    reviewed_by UUID REFERENCES core_users (id),
    reviewed_at TIMESTAMPTZ,
    review_note VARCHAR(300),
    payment_id UUID REFERENCES m_invoicing.mod_invoice_payments (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_mod_payment_confirmations_scope
    ON m_invoicing.mod_payment_confirmations (scope_type, scope_id, created_at);
-- One transfer at a time waits for the treasurer, so a bill is not reported twice.
CREATE UNIQUE INDEX uq_mod_payment_confirmations_pending
    ON m_invoicing.mod_payment_confirmations (invoice_id) WHERE status = 'PENDING';

ALTER TABLE m_invoicing.mod_payment_accounts ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_invoicing.mod_payment_accounts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_payment_accounts ON m_invoicing.mod_payment_accounts
    USING (edutren_scope_allowed(scope_type::text, scope_id));
ALTER TABLE m_invoicing.mod_payment_confirmations ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_invoicing.mod_payment_confirmations FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_payment_confirmations ON m_invoicing.mod_payment_confirmations
    USING (edutren_scope_allowed(scope_type::text, scope_id));

-- A transfer written down by the school keeps its proof as well.
ALTER TABLE m_invoicing.mod_invoice_payments
    ADD COLUMN account_id UUID REFERENCES m_invoicing.mod_payment_accounts (id),
    ADD COLUMN proof_file_key VARCHAR(120);
ALTER TABLE m_installments.ins_schedules ADD COLUMN proof_file_key VARCHAR(120);

-- The fee of the admission form was shown to applicants, but nobody could pay it or see it paid.
ALTER TABLE m_students.ppdb_applications
    ADD COLUMN fee_status VARCHAR(20) NOT NULL DEFAULT 'UNPAID'
        CONSTRAINT ppdb_applications_fee_status_check
        CHECK (fee_status IN ('UNPAID', 'PENDING', 'PAID', 'REJECTED')),
    ADD COLUMN fee_minor BIGINT CHECK (fee_minor > 0),
    ADD COLUMN fee_channel VARCHAR(16)
        CONSTRAINT ppdb_applications_fee_channel_check CHECK (fee_channel IN ('CASH', 'TRANSFER')),
    ADD COLUMN fee_paid_on DATE,
    ADD COLUMN fee_account_label VARCHAR(240),
    ADD COLUMN fee_sender_name VARCHAR(120),
    ADD COLUMN fee_proof_key VARCHAR(120),
    ADD COLUMN fee_reason VARCHAR(300);

ALTER TABLE core_private_files DROP CONSTRAINT core_private_files_purpose_check;
ALTER TABLE core_private_files ADD CONSTRAINT core_private_files_purpose_check
    CHECK (purpose IN ('PERSON_DOCUMENT', 'EMPLOYEE_DOCUMENT', 'EXPENSE_RECEIPT',
                       'APPLICANT_ATTACHMENT', 'BUILDER_ASSET', 'ACADEMIC_ATTACHMENT',
                       'LETTER_ATTACHMENT', 'STUDENT_WORK', 'PAYMENT_PROOF'));

INSERT INTO core_notification_templates (code, title_template, body_template) VALUES
    ('invoicing.transfer.submitted', 'Bukti transfer masuk: {{student}}',
     '{{amount}} untuk {{title}}, pengirim {{sender}}. Cocokkan dengan mutasi rekening, lalu terima atau tolak.'),
    ('invoicing.transfer.approved', 'Transfer {{amount}} diterima',
     'Pembayaran {{title}} untuk {{student}} sudah tercatat. Kuitansinya bisa diunduh di daftar tagihan.'),
    ('invoicing.transfer.rejected', 'Bukti transfer {{title}} belum diterima',
     'Alasan: {{reason}} Buka daftar tagihan untuk mengirim bukti yang benar.'),
    ('admission.fee.submitted', 'Bukti biaya formulir: {{name}}',
     '{{amount}} untuk pendaftaran {{number}}. Cocokkan dengan mutasi rekening, lalu terima atau tolak.'),
    ('admission.fee.paid', 'Biaya formulir diterima',
     'Biaya formulir {{number}} sebesar {{amount}} sudah diterima.'),
    ('admission.fee.rejected', 'Bukti biaya formulir belum diterima',
     'Alasan: {{reason}} Buka halaman status pendaftaran untuk mengirim bukti yang benar.')
ON CONFLICT (code) DO NOTHING;
