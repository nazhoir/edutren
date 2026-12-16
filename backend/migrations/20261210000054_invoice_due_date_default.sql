-- T-082: jalur tulis tagihan yang belum mengenal `due_date` tetap berjalan;
-- tenggat bawaan 30 hari (tanggal Jakarta) sama dengan backfill migrasi 52.
ALTER TABLE mod_invoices ALTER COLUMN due_date
    SET DEFAULT ((now() AT TIME ZONE 'Asia/Jakarta')::date + 30);
