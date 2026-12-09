-- Instalasi open-source tanpa admin: penanda admin global (instance owner) dan
-- undangan aktivasi akun. Pendaftaran mandiri dihapus; akun dibuat admin lalu
-- diaktifkan pemiliknya lewat token sekali pakai.
ALTER TABLE core_users ADD COLUMN IF NOT EXISTS is_superadmin BOOLEAN NOT NULL DEFAULT FALSE;

CREATE TABLE core_activation_tokens (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES core_users(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ,
    created_by_user_id UUID REFERENCES core_users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_activation_tokens_pending
    ON core_activation_tokens (user_id)
    WHERE used_at IS NULL;
