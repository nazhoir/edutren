# F4.04 — Audit kesiswaan dan layanan siswa (sisa: student_affairs, evote, industry, library)

- **Status**: SEBAGIAN. Audit kurasi tingkat nama, rute, dan kode galat. Aturan bisnis dan izin belum diverifikasi.
- **Waktu**: 2026-12-20T23:19:26+07:00
- **Lanjutan dari**: `docs/tasks/1797783294_AUDIT_KURASI_KESISWAAN_F0_10.md` (counseling, boarding, id_cards, students).

## Pemeriksaan
- Nama tabel di bagian kurasi: semua ada di migrasi (`reverse_check.py`).
- Kode galat yang disebut: semua ada di `backend/crates`.
- Rute API: 3 rute target tercatat (`POST /industry/placements/{id}/status`, `PATCH /library/books/{id}`, `POST /library/copies/{id}/status`), semua berlabel target/Belum.
- Rute web: dicocokkan ke `frontend/apps/web/src/lib/shared/modules/*.ts`, `lib/app/viewSlugs.ts`, `lib/app/portalRoutes.ts`, dan rute `routes/modules/[code]/[view]`.

## Temuan dan perbaikan
Dokumen memakai key Indonesia di URL. Slug kanonik di `viewSlugs.ts` berbahasa Inggris. Key lama tetap diterima (`matchView`), jadi URL lama tidak rusak, tetapi dokumen sekarang menulis slug kanonik. Rute portal juga salah: kode memakai `/student/...` dan `/guardian/...`, bukan `/portal/...`.

- `student_affairs.md`: H-02–H-05 memakai slug `points`, `warning-letters`, `extracurriculars`, `organizations`. Rute portal siswa dan wali diperbaiki.
- `evote.md`: H-02 `/modules/evote/elections`; H-03 `/student/evote` (ada).
- `industry.md`: H-01–H-04 memakai `partners`, `internships`, `internships/{id}`, `job-board`. H-05 `/validasi-pkl/{token}` dan H-06 `/student/industry` diberi label target (rute tidak ada di kode).
- `library.md`: `catalog`, `circulation`, `loans` (ada). `ebook` dan `reports` diberi label target (view tidak ada). H-05 `/student/library` ada; sebelumnya ditulis target.

## Belum / catatan
- Baris "Semua **Belum**" di bagian 5 untuk student_affairs, industry, dan library tidak saya ubah. Beberapa halaman itu sudah ada di kode (mis. `poin`, `sp`, `mitra`, `pkl`, `katalog`). Status "Belum" perlu verifikasi perilaku, bukan hanya rute.
- Aturan bisnis, izin, dan mesin status pada bagian 10–12 belum diverifikasi.
- Modul `courses`, `teaching_modules`, dan lainnya di luar F4.04 tidak disentuh.
- Gerbang: `gen_module_specs.py --check` 36/36 OK; `check_plan.py` OK.
