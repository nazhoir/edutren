-- Kelas kuliah dipilih di dalam KRS (K-112): butir KRS menunjuk ke KRS-nya, dan total SKS dihitung
-- dari kelas yang dipilih, jadi KRS baru mulai dari nol.
SELECT set_config('app.bypass_rls', 'on', true);

ALTER TABLE m_academic.pt_krs_entries
    DROP CONSTRAINT pt_krs_entries_total_sks_check,
    ADD CONSTRAINT pt_krs_entries_total_sks_check CHECK (total_sks BETWEEN 0 AND 30),
    ALTER COLUMN total_sks SET DEFAULT 0;

-- RESTRICT: KRS yang masih memuat kelas tidak boleh dihapus.
ALTER TABLE m_academic.pt_krs_items
    ADD COLUMN krs_id UUID REFERENCES m_academic.pt_krs_entries (id) ON DELETE RESTRICT;

UPDATE m_academic.pt_krs_items i
SET krs_id = e.id
FROM m_academic.pt_class_offerings o, m_academic.pt_krs_entries e
WHERE o.id = i.offering_id AND e.student_id = i.student_id AND e.period_id = o.period_id;

CREATE INDEX idx_pt_krs_items_krs ON m_academic.pt_krs_items (krs_id);
CREATE INDEX idx_pt_krs_items_offering ON m_academic.pt_krs_items (offering_id);
