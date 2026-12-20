-- K-60: modul akademik kini berlaku juga di skala yayasan untuk data dasar
-- (tahun ajaran, semester, mapel, tingkat, peminatan, kurikulum, kalender).
-- Baris yang dinonaktifkan migrasi `20261210000086` (K-51) diaktifkan kembali
-- agar admin yayasan dapat mengelola data dasar akademik tanpa langkah manual.
-- Layar operasional akademik tetap hanya tampil di ruang kerja lembaga.
UPDATE core_workspace_modules
SET is_enabled = TRUE,
    state = 'ACTIVE',
    updated_at = NOW()
WHERE scope_type = 'FOUNDATION'
  AND module_code = 'academic'
  AND is_enabled = FALSE;
