-- T-292: driver runner per layanan modul. Tanpa baris = `PROCESS` di mode
-- sidecar (`EMBEDDED` di mode embedded); baris `REMOTE` menyimpan `base_url`.
ALTER TABLE core_module_placements
    ALTER COLUMN base_url DROP NOT NULL,
    ADD COLUMN runner VARCHAR(16) NOT NULL DEFAULT 'REMOTE'
        CHECK (runner IN ('EMBEDDED', 'PROCESS', 'CONTAINER', 'REMOTE')),
    ADD COLUMN unit VARCHAR(120),
    -- Dipakai driver `CONTAINER` (batas CPU/memori) saat T-295 dipasang.
    ADD COLUMN resources JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN status VARCHAR(16) NOT NULL DEFAULT 'UNKNOWN'
        CHECK (status IN ('STOPPED', 'STARTING', 'RUNNING', 'FAILED', 'UNKNOWN')),
    ADD COLUMN status_reason TEXT,
    ADD CONSTRAINT chk_module_placement_target CHECK (
        (runner = 'REMOTE' AND base_url IS NOT NULL)
        OR (runner <> 'REMOTE' AND base_url IS NULL)
    );
