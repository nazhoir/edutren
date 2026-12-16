-- T-221: catatan migrasi per modul. Migrasi inti tetap memakai
-- `_sqlx_migrations`; tabel ini mencatat migrasi milik modul (dari folder
-- `migrations/<modul>/` saat runtime) dan memetakan migrasi lama sebagai
-- `legacy` (diisi runner saat start, lihat `edutren-core::migrate`).
--
-- Tanpa kolom scope: baris metadata platform, tidak ada data tenant di sini.

CREATE TABLE core_module_migrations (
    module_id VARCHAR(40) NOT NULL,
    version BIGINT NOT NULL,
    name TEXT NOT NULL,
    checksum BYTEA NOT NULL,
    legacy BOOLEAN NOT NULL DEFAULT FALSE,
    applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    execution_ms INTEGER,
    PRIMARY KEY (module_id, version),
    CHECK (version > 0)
);

CREATE INDEX idx_module_migrations_applied ON core_module_migrations (applied_at DESC);
