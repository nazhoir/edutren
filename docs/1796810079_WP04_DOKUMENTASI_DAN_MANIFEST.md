# WP-0.4 — Sinkronisasi Dokumentasi Akar dan Manifest Modul v1

## Informasi Task
- ID: 1796810079
- WP: WP-0.4
- Tugas: T-104, T-124, T-200
- Status: DONE
- Dibuat: 2026-12-09T16:54:40+07:00
- Agent/Pengembang: AI agent (OpenCode)

## Deskripsi Permasalahan
Terverifikasi sebelum perubahan:
- `GLOSARIUM.md:15` menyebut tenant sebagai tabel `core_tenants`; tabel itu tidak ada (migrasi bernama itu hanya membuat `core_foundations`/`core_institutions`).
- Sembilan klaim "19 modul" tersisa di `docs/02-product/prd.md`, `docs/03-requirements/srs.md`, `docs/04-architecture/{api-design,database-design,system-architecture}.md`, dan `docs/06-testing/test-plan.md`, padahal kode punya 34 kode modul dalam 33 crate.
- `docs/01-business/brd.md` menyebut "lima rumpun" padahal katalognya tujuh rumpun, dan penomoran modulnya salah (dua nomor 6, nomor 11 hilang).
- Indeks `docs/README.md` masih menyebut brd/prd/api-design sebagai "19 modul".
- `docs/01 Task.md` tidak memuat status fase.
- `docs/system-analysis/specs/` belum punya README yang menetapkan lokasi tetap skema, kebijakan versi, dan perintah validasi untuk CI.

## Fitur/Target
- [x] Grep `19 modul|19 crate|core_tenants` hanya menyisakan konteks historis yang disebut sebagai demikian.
- [x] GLOSARIUM, BRD, PRD, SRS, test-plan, dan tiga dokumen `04-architecture` sesuai kode.
- [x] Indeks dokumentasi menautkan task file WP dan menyebut spesifikasi manifest.
- [x] `docs/01 Task.md` menyatakan status fase.
- [x] Skema manifest v1 punya lokasi tetap, kebijakan versi, dan validator yang dijalankan CI.

## Solusi & Rencana
1. Perbaiki entri tenant di GLOSARIUM ke `core_foundations`/`core_institutions` + `scope_type`/`scope_id`.
2. Ganti klaim jumlah modul menjadi 34 kode modul; tambah catatan aktualisasi di tiga dokumen `04-architecture` dengan tautan ke `docs/system-analysis/`.
3. Renumber katalog BRD 1-30 dan sebutkan 30 entri rancangan vs 34 kode modul.
4. Tambah header status fase di `docs/01 Task.md`.
5. Tambah `docs/system-analysis/specs/README.md`: lokasi tetap, perintah, kebijakan versi (perubahan tidak kompatibel wajib generasi skema baru + catatan migrasi).
6. Kompatibilitas: hanya dokumentasi; tidak ada perubahan API/skema.
7. Pembatalan: `git checkout` berkas dokumentasi.

## Progress
### Sudah Dikerjakan
- Semua target di atas.
- Validator manifest dijalankan lokal: 6 contoh OK, 1 peringatan (sha256 biner placeholder pada `pddikti_connector`).

### Belum Dikerjakan
- Peringatan sha256 placeholder tetap ada sampai artefak biner nyata tersedia (bukan penghalang; validator tidak gagal karena peringatan).
- Tinjauan pemilik produk atas skema: D-01/D-02/D-04 sudah `DIPUTUSKAN`, skema mengikuti keputusan itu; perubahan isi skema tetap harus lewat kebijakan versi di `specs/README.md`.

## Riwayat Pengerjaan
- 2026-12-09T16:54:40+07:00 — `GLOSARIUM.md` tenant diperbaiki; `grep -rn "19 crate|19 modul|core_tenants"` → sisa hanya konteks historis (`docs/README.md:36`, `docs/system-analysis/03-data-model.md`, `05-gap-and-recommendations.md`, teks tugas `TASKS.md`) dan definisi baru GLOSARIUM.
- 2026-12-09T16:54:40+07:00 — `docs/04-architecture/{system-architecture,api-design,database-design}.md`: jumlah modul 34, catatan aktualisasi + tautan bukti. `prd.md`, `srs.md`, `test-plan.md`: klaim 19 → 34 kode modul. `brd.md`: tujuh rumpun, katalog dinomori ulang 1-30.
- 2026-12-09T16:54:40+07:00 — `docs/01 Task.md`: header status fase (Fase 0-5 selesai, Fase 6 berjalan). `docs/README.md`: deskripsi indeks tidak lagi menyebut 19 modul; task file WP ditautkan.
- 2026-12-09T16:54:40+07:00 — `pip install jsonschema` (4.26.0); `python docs/system-analysis/specs/validate_manifests.py` → exit 0, 6 OK, 1 peringatan placeholder.
