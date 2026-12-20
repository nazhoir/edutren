-- F1.07: kebijakan autentikasi tingkat instalasi yang dapat diubah superadmin.
-- Satu instalasi = satu ruang kerja (K-67), dan login terjadi sebelum ruang kerja
-- diketahui, jadi setelan disimpan sebagai satu baris global (id = 1), bukan per scope.
-- Nilai bawaan sama dengan konstanta lama di kode (sandi minimal 8, lockout 5 per
-- akun / 20 per IP selama 15 menit), sehingga perilaku tidak berubah sampai diubah.
CREATE TABLE IF NOT EXISTS core_security_settings (
    id                          SMALLINT PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    password_min_length         INTEGER NOT NULL DEFAULT 8
        CHECK (password_min_length BETWEEN 8 AND 128),
    login_max_failures_account  INTEGER NOT NULL DEFAULT 5
        CHECK (login_max_failures_account BETWEEN 3 AND 50),
    login_max_failures_ip       INTEGER NOT NULL DEFAULT 20
        CHECK (login_max_failures_ip BETWEEN 5 AND 500),
    lockout_minutes             INTEGER NOT NULL DEFAULT 15
        CHECK (lockout_minutes BETWEEN 1 AND 1440),
    updated_by                  UUID REFERENCES core_users(id) ON DELETE SET NULL,
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO core_security_settings (id) VALUES (1) ON CONFLICT (id) DO NOTHING;
