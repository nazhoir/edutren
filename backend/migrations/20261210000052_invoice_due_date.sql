-- T-082: tanggal jatuh tempo tagihan untuk job pengingat. Tagihan lama
-- mendapat tenggat 30 hari sejak dibuat agar kolom dapat NOT NULL tanpa
-- menghentikan migrasi pada data yang sudah ada.

ALTER TABLE mod_invoices ADD COLUMN due_date DATE;
UPDATE mod_invoices
    SET due_date = (created_at AT TIME ZONE 'Asia/Jakarta')::date + 30
    WHERE due_date IS NULL;
ALTER TABLE mod_invoices ALTER COLUMN due_date SET NOT NULL;
CREATE INDEX idx_invoices_due ON mod_invoices (scope_id, due_date)
    WHERE status IN ('UNPAID', 'PARTIAL');
