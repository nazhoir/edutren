-- T-101: modul siswa perlu memeriksa nama tingkat kelas tanpa membaca tabel
-- modul akademik langsung (db_lint melarang SQL lintas modul). Pemeriksaan ini
-- milik inti dan dipakai `mod-students` untuk menolak kelas teks bebas.
CREATE OR REPLACE FUNCTION edutren_grade_level_known(
    p_scope_type TEXT,
    p_scope_id UUID,
    p_name TEXT
) RETURNS boolean
LANGUAGE sql
STABLE
AS $$
    SELECT EXISTS (
        SELECT 1 FROM edu_grade_levels
        WHERE scope_type = p_scope_type
          AND scope_id = p_scope_id
          AND name = p_name
    );
$$;
