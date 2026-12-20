-- K-51 (P0-3): modul operasional lembaga hanya berlaku di skala lembaga.
-- Manifest `applies_to.scopes` kini membatasi modul ini ke `institution`; ruang kerja
-- yayasan tidak boleh mengaktifkannya lagi. Modul yang sempat aktif di scope yayasan
-- dinonaktifkan (bukan dihapus) agar status/riwayat tetap terbaca. Bila lembaga anak
-- membutuhkan modul yang sama, lembaga mengaktifkannya sendiri (tidak diwarisi hilang;
-- aktivasi lembaga tidak disentuh migrasi ini).

UPDATE core_workspace_modules
SET is_enabled = FALSE,
    state = 'INACTIVE',
    updated_at = NOW()
WHERE scope_type = 'FOUNDATION'
  AND is_enabled = TRUE
  AND module_code IN (
      'academic', 'attendance', 'boarding', 'cbt', 'counseling', 'courses',
      'elearning', 'evote', 'student_affairs', 'teaching_modules', 'library',
      'pos', 'inventory', 'assets', 'industry', 'id_cards'
  );
