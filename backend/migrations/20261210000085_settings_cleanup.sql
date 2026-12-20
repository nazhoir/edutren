-- K-51: bersihkan kunci `core_settings` yang tidak punya pembaca di backend.
-- Lima kunci lama (`identitas`, `penomoran`, `mobile`, `pembayaran`, `keamanan`)
-- diduplikasi halaman lain (`/onboarding`, `/numbering`, `/mobile`, modul invoicing,
-- `/auth/mfa/policy`). Pola penomoran lama dari tab "Penomoran dokumen" dipakai
-- sintaks berbeda sehingga tidak dipindahkan otomatis; admin mengatur ulang di
-- `/numbering` (pesan migrasi hanya log).

DELETE FROM core_settings
WHERE setting_key IN ('identitas', 'penomoran', 'mobile', 'pembayaran', 'keamanan');
