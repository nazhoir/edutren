# F2.11 — Lembaga mandiri bergabung ke Yayasan lewat impor arsip

- **Status**: DONE.
- **Waktu**: 2026-12-20T21:30:24+07:00
- **Pelaksana**: Claude (AI agent)
- **Dependensi**: F2.03–F2.04 (DONE), F1.03 (DONE).
- **Keputusan pemilik yang dipakai**: pemadanan NIK tepat; impor dibatalkan utuh bila ada konflik yang belum
  diselesaikan.

## Yang dikerjakan
- `edutren-core/src/org_join.rs` (baru):
  - `plan`: memeriksa arsip terhadap yayasan tujuan tanpa menulis apa pun. Konflik yang dihitung:
    `institution_code` (kode unik global, `core_institutions.code UNIQUE`), `institution_name` (unik per yayasan),
    `institution_id` (ID sudah ada), `module_unavailable` (modul arsip tidak ada di katalog), `person_id` (ID orang
    dipakai profil lain).
  - Pemadanan orang: NIK yang sudah ada di `core_persons` milik yayasan dipadankan ke profil itu; ID orang arsip tidak
    disisipkan. Referensi `*person_id` di seluruh bagian diarahkan ke profil induk.
  - `join_archive`: bila ada konflik, mengembalikan `JOIN_CONFLICT` (409) sebelum tulisan pertama. Bila tidak, menulis
    semua bagian dalam satu transaksi (`begin_system_tx`), lalu berkas privat setelah commit.
  - Lembaga menjadi `MANAGED` dengan `foundation_id` = yayasan tujuan; ID dipertahankan. Orang baru menjadi
    `owner_foundation_id` = yayasan (`owner_institution_id` kosong), sesuai K-67.
  - Operator menyelesaikan konflik kode atau nama dengan `code` / `name` pada body permintaan.
  - Audit `ARCHIVE_JOIN` (ringkasan saja).
- `edutren-core/src/org_archive.rs`: `CORE_SECTIONS` jadi `pub(crate)`; `write_private_blobs` diekstrak dan dipakai
  dua jalur impor; rute `POST /api/v1/org-archive/join` dan `/join/preview`.
- Endpoint hanya untuk Admin Yayasan pada konteks yayasannya (`FOUNDATION_CONTEXT_REQUIRED`, `ROLE_NOT_ALLOWED`).

## Uji (dua database)
- `backend/tests/tenant/tests/org_join_two_db.rs`: `DATABASE_URL` = instalasi mandiri, `EDUTREN_TEST_JOIN_URL` =
  instalasi yayasan. Setup: `EDUTREN_TEST_DB_NAME=edutren_test_join infra/dev-db-test.sh --reset`.
- Hasil: 2/2 lulus.
  - `lembaga_mandiri_bergabung_dan_nik_dipadankan_tanpa_duplikasi`: pratinjau tanpa tulisan; NIK sama dipadankan
    (1 profil, tidak diduplikasi); peran orang menunjuk profil yayasan; jumlah baris per bagian = arsip (dikurangi
    orang yang dipadankan); lembaga `MANAGED` dengan `foundation_id` yayasan.
  - `konflik_membatalkan_impor_tanpa_perubahan_lalu_dapat_diselesaikan`: kode bentrok → `JOIN_CONFLICT`, jumlah
    lembaga/orang/peran/siswa di yayasan tidak berubah; dengan kode baru, impor berhasil.

## Batasan
- Modul yang tidak ada di katalog tidak bisa diselesaikan dari operator (sengaja: konflik ini harus diselesaikan di
  instalasi tujuan).
- Uji memanggil layanan langsung, bukan lewat HTTP; rute baru belum punya uji HTTP.
- Nama lembaga unik per yayasan adalah aturan dari pemeriksaan ini, bukan batasan basis data.
- Pemadanan hanya lewat NIK tepat (keputusan pemilik). Data pribadi lain yang berbeda tidak dicek.
