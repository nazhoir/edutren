-- T-222(a) tahap expand: tautan kernel `person_id` pada modul dengan ikatan
-- paling sedikit (industry, library, invoicing), plus T-222(b): tiga FK lunak
-- (`sign_document_id`, `item_id`, `evidence_standard_id`) menjadi referensi
-- lunak tanpa constraint.
--
-- Kolom `student_id` tetap ada sampai tahap contract: modul masih memakai ID
-- itu sebagai kunci API, tetapi identitas orang disimpan sekali di
-- `core_persons` dan divalidasi lewat port `people.assert_role`.

-- Isi `person_id` dari baris siswa pada ruang kerja yang sama. Trigger yang
-- sama dipasang pada setiap tabel di bawah, jadi penulisan lewat jalur generik
-- `/rows` pun mendapat tautan kernel. Saat `student_id` diganti, tautan ikut
-- dihitung ulang; nilai eksplisit hanya dipertahankan bila siswa belum punya
-- profil orang.
CREATE OR REPLACE FUNCTION postren_fill_person_from_student() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.student_id IS NOT NULL THEN
        NEW.person_id := COALESCE((
            SELECT s.person_id
            FROM mod_students s
            WHERE s.id = NEW.student_id
              AND s.scope_type = NEW.scope_type
              AND s.scope_id = NEW.scope_id
        ), NEW.person_id);
    END IF;
    RETURN NEW;
END $$;

ALTER TABLE ind_pkl_placements ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE ind_pkl_placements p
SET person_id = s.person_id
FROM mod_students s
WHERE s.id = p.student_id AND p.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_ind_pkl_person ON ind_pkl_placements (person_id);
CREATE TRIGGER trg_ind_pkl_person
    BEFORE INSERT OR UPDATE OF student_id ON ind_pkl_placements
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE lib_circulations ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE lib_circulations c
SET person_id = s.person_id
FROM mod_students s
WHERE s.id = c.student_id AND c.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_lib_circulations_person ON lib_circulations (person_id);
CREATE TRIGGER trg_lib_circulations_person
    BEFORE INSERT OR UPDATE OF student_id ON lib_circulations
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE lib_ebook_read_logs ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE lib_ebook_read_logs l
SET person_id = s.person_id
FROM mod_students s
WHERE s.id = l.student_id AND l.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_lib_read_logs_person ON lib_ebook_read_logs (person_id);
CREATE TRIGGER trg_lib_read_logs_person
    BEFORE INSERT OR UPDATE OF student_id ON lib_ebook_read_logs
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

ALTER TABLE mod_invoices ADD COLUMN IF NOT EXISTS person_id UUID REFERENCES core_persons (id);
UPDATE mod_invoices i
SET person_id = s.person_id
FROM mod_students s
WHERE s.id = i.student_id AND i.person_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_invoices_person ON mod_invoices (person_id);
CREATE TRIGGER trg_invoices_person
    BEFORE INSERT OR UPDATE OF student_id ON mod_invoices
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person_from_student();

-- T-222(b): referensi lunak. Dokumen tanda tangan, barang POS, dan standar
-- mutu dihapus tanpa memutus riwayat modul pemakai; validasi pindah ke lapisan
-- aplikasi/port.
ALTER TABLE mod_letters DROP CONSTRAINT IF EXISTS mod_letters_sign_document_id_fkey;
ALTER TABLE mod_pos_sale_items DROP CONSTRAINT IF EXISTS mod_pos_sale_items_item_id_fkey;
ALTER TABLE lppm_campus_activities
    DROP CONSTRAINT IF EXISTS lppm_campus_activities_evidence_standard_id_fkey;
