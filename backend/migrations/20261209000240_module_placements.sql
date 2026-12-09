-- Penempatan proses modul per layanan (superadmin dashboard).
-- Tanpa baris, layanan berjalan lokal di 127.0.0.1:8100+; baris berarti
-- proses modul itu hidup di node lain dan inti hanya mem-proxy ke base_url.
CREATE TABLE IF NOT EXISTS core_module_placements (
    service TEXT PRIMARY KEY,
    base_url TEXT NOT NULL,
    updated_by UUID REFERENCES core_users(id) ON DELETE SET NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT chk_module_placement_url CHECK (base_url LIKE 'http%')
);
