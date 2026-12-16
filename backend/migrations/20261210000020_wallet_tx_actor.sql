-- WP-2.4 / T-070: pelaku setiap mutasi saldo dompet. Baris lama tetap NULL
-- (pelakunya tidak diketahui); kode baru selalu mengisi.
ALTER TABLE mod_wallet_transactions
    ADD COLUMN IF NOT EXISTS actor_user_id UUID REFERENCES core_users (id);
CREATE INDEX IF NOT EXISTS idx_wallet_tx_actor ON mod_wallet_transactions (actor_user_id);
