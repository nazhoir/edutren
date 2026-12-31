-- Bank transfers are recorded at the counter like cash; the form offered them, the table did not.
ALTER TABLE m_invoicing.mod_invoice_payments
    DROP CONSTRAINT IF EXISTS mod_invoice_payments_channel_check;
ALTER TABLE m_invoicing.mod_invoice_payments
    ADD CONSTRAINT mod_invoice_payments_channel_check
    CHECK (channel IN ('CASH', 'TRANSFER', 'VA', 'QRIS', 'WALLET'));
