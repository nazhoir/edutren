# Aturan ruang kerja, modul bebas, domain Cloudflare, dan NIK wajib

## Informasi Task
- ID: 1796956072
- WP: — (permintaan pemilik di luar WP; menutup celah M0–M2)
- Status: DONE (uji DB aturan ruang kerja: lihat catatan)
- Dibuat: 2026-12-11T06:07:52+07:00
- Agent/Pengembang: DeepSeek V4 (AI agent)

## Permintaan
1. Bila setup sudah membuat Yayasan, lembaga mandiri tidak boleh dibuat lagi.
2. Bila sudah ada Yayasan, Yayasan kedua ditolak.
3. Bila sudah ada lembaga mandiri, lembaga mandiri kedua ditolak.
4. Yayasan boleh membuat lembaga di bawahnya tanpa batas.
5. Semua modul boleh dipasang di semua jenis ruang kerja (hapus sisa pembatasan).
6. Panduan domain bila DNS dikelola Cloudflare.
7. Data yang tampil mengikuti modul aktif (mis. pilihan peran di halaman pengguna).
8. Daftar server modul memakai nama modul nyata dan hanya modul aktif.
9. Katalog modul dikelompokkan inti/plugin dan diurutkan per kategori.
10. NIK wajib untuk setiap pengguna; NIK menjadi kunci orang lintas modul sehingga
    modul tidak menanyakan ulang nama/NIK, dan admin dapat mencari pengguna lewat NIK.

## Solusi
- **Aturan ruang kerja** (`org/mod.rs`): satu invariant — instalasi hanya boleh berbentuk
  satu Yayasan **atau** satu lembaga mandiri. `pg_advisory_xact_lock(901_240_002)`
  menyerialkan pembuatan. Endpoint `GET /api/v1/workspace-options` memberi tahu UI opsi
  yang masih boleh; tombol di `/onboarding` dinonaktifkan dan alasannya ditampilkan.
- **Modul bebas**: filter audiens, kategori HigherEducation, kuota `ONE_APP_FREE`,
  auto-pasang prasyarat, blok nonaktif-modul-yang-dipakai, dan guard prasyarat dihapus
  dari `apps/mod.rs`, `registry.rs`, `middleware.rs`, `postren-shared/src/modules.rs`.
- **Peran ikut modul aktif**: katalog pindah ke `postren-shared/src/roles.rs`;
  `GET /api/v1/roles` hanya mengembalikan peran yang modulnya aktif; undang/ubah peran
  divalidasi dengan katalog yang sama. Halaman `pengguna` memakai endpoint ini.
- **Server modul**: `PlacementDto.name` diisi nama modul pertama yang dilayani; daftar
  disaring ke layanan yang modulnya aktif. Halaman `server` menampilkan nama modul dengan
  kode binary sebagai keterangan.
- **Katalog**: `ModuleTier` (core/plugin) + `ModuleCategory::rank()`; `GET /apps` diurutkan
  tier → kategori → nama. Halaman `apps` memisahkan bagian Modul Inti dan Plugin.
- **NIK wajib**: migrasi `20261210000023_user_nik.sql` menambah `core_users.nik`
  (unik, format 16 digit) dan fungsi `postren_person_name(nik)`. `setup`, `invite_user`,
  dan `ppdb_register` mewajibkan NIK. `list_users` mengembalikan NIK; halaman `pengguna`
  menampilkan kolom NIK dan pencarian nama/email/NIK. Modul `students` dan `employees`
  mengisi nama dari akun pemilik NIK bila `full_name` dikosongkan, dan menolak bila
  keduanya kosong.
- **Cloudflare**: blok panduan di `/domain` (A/CNAME proxied, SSL Full strict, batas
  wildcard di paket gratis, sertifikat Universal satu level, opsi Tunnel).

## Berkas
- `backend/crates/postren-core/src/{org/mod.rs,auth/mod.rs,apps/mod.rs,module_placement.rs,middleware.rs,registry.rs,lib.rs}`
- `backend/crates/postren-shared/src/{modules.rs,module_routes.rs,roles.rs,lib.rs}`
- `backend/crates/modules/mod-students/src/lib.rs`, `backend/crates/modules/mod-employees/src/lib.rs`
- `backend/migrations/20261210000023_user_nik.sql`
- `backend/tests/tenant/tests/workspace_rules.rs`
- `frontend/packages/api-client/src/index.ts`, `frontend/packages/schemas/src/index.ts`
- `frontend/apps/web/src/routes/{setup,pengguna,onboarding,apps,server,domain}/+page.svelte`
- `frontend/apps/web/src/routes/modules/[code]/+page.svelte`

## Gate
- `cargo fmt --all -- --check` lulus.
- `cargo clippy --workspace --all-targets -- -D warnings` lulus.
- `cargo check` (postren-shared, postren-core, mod-employees, mod-students) lulus.
- `cargo test -p postren-shared -p postren-core -p mod-employees -p mod-students` lulus
  (termasuk uji `validate_nik` dan uji katalog peran).
- `bun run check-types` 5/5 paket lulus.
- `workspace_rules.rs` hanya valid di database kosong dan mengubah data tingkat
  instalasi; dijalankan pada database sementara `postren_ws_test` (DATABASE_URL
  diarahkan ke sana, `--test-threads=1`, satu uji per database baru):
  `aturan_bentuk_instalasi_saling_mengunci` lulus dan
  `yayasan_satu_dan_lembaga_di_bawahnya_tanpa_batas` lulus. Database sementara
  dihapus setelah uji. Database dev berisi data sehingga uji ini melewati dirinya
  sendiri dengan pesan jelas (bukan gagal diam-diam).

## Catatan / Risiko
- Akun lama tanpa NIK tetap `NULL` sampai admin melengkapinya; endpoint pembuatan akun
  baru selalu mewajibkan NIK. NIK tidak dapat diubah dari UI.
- `subscription_tier` masih tersimpan sebagai label `ONE_APP_FREE` tetapi tidak lagi
  membatasi modul.
