-- Sesi: versi token untuk revokasi, pencatatan percobaan login, dan kunci PIN dompet.
-- Semua objek dibuat oleh migrator sehingga ALTER DEFAULT PRIVILEGES
-- (20261210000011) otomatis memberi DML ke postren_app.

ALTER TABLE core_users
    ADD COLUMN IF NOT EXISTS token_version BIGINT NOT NULL DEFAULT 0;

CREATE TABLE IF NOT EXISTS core_login_attempts (
    key_kind TEXT NOT NULL CHECK (key_kind IN ('ACCOUNT', 'IP')),
    key_value TEXT NOT NULL,
    failed_count INTEGER NOT NULL DEFAULT 0,
    locked_until TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (key_kind, key_value)
);

CREATE INDEX IF NOT EXISTS idx_core_login_attempts_locked
    ON core_login_attempts (locked_until)
    WHERE locked_until IS NOT NULL;

ALTER TABLE mod_wallets
    ADD COLUMN IF NOT EXISTS pin_failed_count INTEGER NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS pin_locked_until TIMESTAMPTZ;
