-- K-62: jenis GTK (Guru / Tenaga Kependidikan) pada direktori pegawai.
-- Sebelumnya pegawai hanya punya `position` bebas teks, sehingga admin tidak
-- dapat menandai apakah seseorang guru atau tenaga kependidikan. Kolom opsional
-- agar data lama tetap sah; formulir pegawai mewajibkannya untuk data baru.
ALTER TABLE mod_employees
    ADD COLUMN IF NOT EXISTS gtk_type VARCHAR(10);

ALTER TABLE mod_employees
    ADD CONSTRAINT mod_employees_gtk_type_check
    CHECK (gtk_type IS NULL OR gtk_type IN ('GURU', 'TENDIK'));
