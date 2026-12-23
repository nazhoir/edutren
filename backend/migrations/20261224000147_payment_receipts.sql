-- Every payment of a bill has its own receipt number, installments included.
SELECT set_config('app.bypass_rls', 'on', true);

ALTER TABLE m_invoicing.mod_invoice_payments ADD COLUMN receipt_number VARCHAR(160);

-- Payments from before receipts existed: numbered per workspace and month, oldest first.
WITH numbered AS (
    SELECT p.id,
           to_char(p.paid_at AT TIME ZONE 'UTC', 'YYYY/MM') AS month,
           ROW_NUMBER() OVER (
               PARTITION BY i.scope_type, i.scope_id, to_char(p.paid_at AT TIME ZONE 'UTC', 'YYYY-MM')
               ORDER BY p.paid_at, p.id
           ) AS seq
    FROM m_invoicing.mod_invoice_payments p
    JOIN m_invoicing.mod_invoices i ON i.id = p.invoice_id
)
UPDATE m_invoicing.mod_invoice_payments p
SET receipt_number = 'KW/' || n.month || '/' || lpad(n.seq::text, GREATEST(5, length(n.seq::text)), '0')
FROM numbered n
WHERE n.id = p.id;

-- The next receipt continues after them.
INSERT INTO core_sequences (id, scope_id, sequence_key, period_key, current_value)
SELECT gen_random_uuid(), i.scope_id, 'receipt', to_char(p.paid_at AT TIME ZONE 'UTC', 'YYYY-MM'), COUNT(*)
FROM m_invoicing.mod_invoice_payments p
JOIN m_invoicing.mod_invoices i ON i.id = p.invoice_id
GROUP BY i.scope_id, to_char(p.paid_at AT TIME ZONE 'UTC', 'YYYY-MM');

ALTER TABLE m_invoicing.mod_invoice_payments ALTER COLUMN receipt_number SET NOT NULL;
CREATE INDEX idx_invoice_payments_receipt ON m_invoicing.mod_invoice_payments (receipt_number);

ALTER TABLE core_number_formats DROP CONSTRAINT core_number_formats_subject_check;
ALTER TABLE core_number_formats
    ADD CONSTRAINT core_number_formats_subject_check CHECK (subject IN (
        'FOUNDATION_PERSON', 'STUDENT', 'EMPLOYEE', 'LETTER', 'CERTIFICATE', 'TRANSFER',
        'INVOICE', 'RECEIPT', 'JOURNAL', 'POS_SALE'
    ));
