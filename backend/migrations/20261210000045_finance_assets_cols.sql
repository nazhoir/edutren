-- ACT-25: kolom tambahan tagihan, jurnal, dan peminjaman aset.

ALTER TABLE mod_invoices
    ADD COLUMN IF NOT EXISTS title VARCHAR(200),
    ADD COLUMN IF NOT EXISTS due_on DATE;

ALTER TABLE mod_journals
    ADD COLUMN IF NOT EXISTS journal_date DATE;

ALTER TABLE mod_asset_loans
    ADD COLUMN IF NOT EXISTS status VARCHAR(16) NOT NULL DEFAULT 'LOANED'
        CHECK (status IN ('LOANED', 'RETURNED', 'OVERDUE'));
