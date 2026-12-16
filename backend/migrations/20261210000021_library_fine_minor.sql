-- WP-2.4 / T-100 (K-20): denda perpustakaan sebagai BIGINT minor.
-- Tahap EXPAND + MIGRATE: kolom baru diisi dari NUMERIC lama (×100, dibulatkan).
-- Kode menulis kedua kolom; kolom `fine_amount` dihapus di tugas CONTRACT terpisah
-- setelah tidak ada pembaca lama.
ALTER TABLE lib_circulations
    ADD COLUMN IF NOT EXISTS fine_amount_minor BIGINT NOT NULL DEFAULT 0
        CHECK (fine_amount_minor >= 0);
UPDATE lib_circulations
SET fine_amount_minor = ROUND(fine_amount * 100)::bigint
WHERE fine_amount_minor = 0 AND fine_amount <> 0;
