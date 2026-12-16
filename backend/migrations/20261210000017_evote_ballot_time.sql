-- WP-2.3 / T-051: E-Vote tanpa korelasi waktu.

-- T-051: waktu pemberian suara hanya presisi hari agar urutan suara tidak dapat
-- dikorelasikan dengan urutan penanda DPT.
UPDATE saf_evote_ballots SET cast_at = date_trunc('day', cast_at);
ALTER TABLE saf_evote_ballots ALTER COLUMN cast_at SET DEFAULT date_trunc('day', NOW());
