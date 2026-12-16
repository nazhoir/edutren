-- WP-10.3 (T-053, BR-GRD-01): jejak nilai asli/percobaan remedial dan asal nilai
-- eksternal (CBT/LMS) pada log remedial.

ALTER TABLE grd_remedial_logs
    ADD COLUMN IF NOT EXISTS raw_score NUMERIC(6, 2),
    ADD COLUMN IF NOT EXISTS source_type VARCHAR(20) NOT NULL DEFAULT 'MANUAL',
    ADD COLUMN IF NOT EXISTS source_id UUID;

UPDATE grd_remedial_logs SET raw_score = new_score WHERE raw_score IS NULL;

ALTER TABLE grd_remedial_logs
    ALTER COLUMN raw_score SET NOT NULL,
    ADD CONSTRAINT grd_remedial_logs_raw_score_check CHECK (raw_score BETWEEN 0 AND 100),
    ADD CONSTRAINT grd_remedial_logs_source_type_check
        CHECK (source_type IN ('MANUAL', 'CBT', 'LMS'));

CREATE UNIQUE INDEX IF NOT EXISTS uq_grd_remedial_logs_source
    ON grd_remedial_logs (score_id, source_type, source_id)
    WHERE source_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_grd_remedial_logs_score
    ON grd_remedial_logs (score_id, created_at);
