# F4.08 — Audit administrasi, persetujuan, dan publikasi (letters, sign, approvals, website)

- **Status**: SEBAGIAN. Audit kurasi tingkat nama, rute, slug, dan kode galat. Kriteria selesai (surat bertanda tangan dengan QR terverifikasi publik; persetujuan berjenjang teruji) belum diuji end-to-end.
- **Waktu**: 2026-12-20T23:29:34+07:00
- **Dasar**: `docs/implementation-plan/TASKS.md` F4.08.

## Pemeriksaan
- Rute API: 10 temuan `reverse_check.py` tersisa, semuanya rute target yang sudah berlabel target/Belum (letters PATCH & templates, approvals PATCH categories, website PATCH/DELETE & reorder), atau rute inti (`GET /roles`).
- Prefiks publik `sign`: rute nyata `/api/v1/public/verify/{id}` dan `/api/v1/public/verify/{id}/check-file` (`mod-sign/src/lib.rs`, di-mount `/public` di `bins/edutren-server/src/main.rs`). Dokumen menulis `/public/sign/verify/…` di tiga tempat; diperbaiki.
- Kode galat yang disebut: semua ada di `backend/crates`.
- Nama tabel: `core_integration_outbox` adalah tabel inti (ada).

## Perbaikan
- `sign.md`: prefiks API publik diperbaiki. Halaman verifikasi: rute web nyata `/verify/{id}` (tercetak di QR), bukan `/verifikasi/{id}`. F-08 dan H-03 diubah dari "Belum" menjadi "Sebagian": halaman status dan pencocokan `?sha256=` ada di `routes/(public)/verify`; formulir cek berkas (`check-file`) belum ada di web.
- `letters.md`: `templat` → `templates` (view kanonik).
- `approvals.md`: `kategori` → `categories`.
- `website.md`: rute publik `/situs/{slug}` tidak ada di web app. Render publik berbasis Host (`public_website_for_host`): `/` dan `/news/{slug}`. API publik `/api/v1/public/websites/{slug}` dan `…/posts/{post_slug}`. `halaman` → `pages`.
- Gerbang `gen_module_specs.py --check` OK; `check_plan.py` OK.

## Belum / catatan
- Kriteria selesai F4.08: uji QR surat (cetak → pindai → halaman verifikasi) dan persetujuan berjenjang (approval chain) belum dijalankan.
- `website.md` status "UI admin: **belum ada**" perlu verifikasi: modul `website` punya UI generik di `/modules/website`.
- `approvals`: `matching_approval_policy` belum dipanggil dari jalur CRUD (sudah dicatat dokumen, §14). Tidak diubah di sini.
- Outbox: `letters` belum punya produsen event (sudah dicatat dokumen).
- Status "Belum"/"Sebagian" di bagian 5 selain `sign` F-08/H-03 tidak diverifikasi dari perilaku.
