# F4.05 — Audit kursus/LKP (modul `courses`)

- **Status**: SEBAGIAN. Audit kurasi tingkat nama, rute, dan kode galat. Kriteria selesai F4.05 ("sertifikat tercetak dan terverifikasi") belum diuji.
- **Waktu**: 2026-12-20T23:20:04+07:00
- **Dasar**: `docs/implementation-plan/TASKS.md` F4.05.

## Pemeriksaan
- Nama tabel di kurasi: semua ada di migrasi (`reverse_check.py`, tanpa temuan).
- Rute API: tanpa temuan. Kode galat yang disebut: semua ada di `backend/crates`.
- Rute web: dicocokkan ke `frontend/apps/web/src/lib/shared/modules/courses.ts` dan `viewSlugs.ts`.

## Perbaikan
- `courses.md` bagian 5: URL memakai key Indonesia. Diganti slug kanonik (`programs`, `cohorts`, `participants`, `sessions`, `assessments`, `competency-summary`, `certificates`, `placement`, `evaluations`, `board`). Key lama tetap diterima oleh `matchView`.
- H-13 portal peserta: `/portal/courses` tidak ada. Rute nyata `/student/competencies` (memanggil `/api/v1/portal/courses/assessments`).
- Referensi berkas konfigurasi `lib/demo/modules/courses.ts` tidak ada. Diganti `frontend/apps/web/src/lib/shared/modules/courses.ts`.
- Gerbang `gen_module_specs.py --check` OK; `check_plan.py` OK.

## Belum / catatan
- View `presensi` (key ada di konfigurasi) belum tercatat di tabel H-01…H-13. Perlu ditambah setelah verifikasi tabel dan izinnya.
- Aturan bisnis (sertifikat, penilaian unit, rekap kompetensi) dan izin belum diverifikasi terhadap kode.
- Kriteria selesai F4.05 (sertifikat tercetak dan terverifikasi) memerlukan uji fungsi cetak dan verifikasi QR; belum dijalankan.
- G-06 (hapus program) sudah ditutup sebelumnya (`af004b2`).
