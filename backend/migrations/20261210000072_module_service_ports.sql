-- T-217: alokasi port sidecar dinamis per layanan modul. Baris dibuat saat
-- layanan dikenal (start/install); layanan modul baru mendapat port bebas
-- berikutnya sehingga gerbang tidak perlu konstanta offset.
CREATE TABLE core_module_ports (
    service VARCHAR(80) PRIMARY KEY,
    port INTEGER NOT NULL UNIQUE CHECK (port BETWEEN 1024 AND 65535),
    allocated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
