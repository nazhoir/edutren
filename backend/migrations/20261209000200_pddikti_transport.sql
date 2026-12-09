-- Fase 5 lanjutan: transport feeder. Job menyimpan baris yang dikirim dan hasil
-- pengiriman HTTP terpisah dari pre-flight, sehingga sukses pre-flight tidak
-- otomatis dianggap terkirim ke Neo Feeder / EMIS.
ALTER TABLE pddikti_sync_jobs
    ADD COLUMN payload JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN transport_status VARCHAR(20) NOT NULL DEFAULT 'PENDING'
        CHECK (transport_status IN ('PENDING', 'SENT', 'FAILED')),
    ADD COLUMN transport_attempts INTEGER NOT NULL DEFAULT 0,
    ADD COLUMN last_error TEXT;
