# F1.04 — RLS untuk empat tabel inti ber-scope

- **Tugas:** F1.04
- **Status:** SEBAGIAN (keputusan pemilik diterima; refaktor jalur belum dikerjakan; migrasi belum dibuat)
- **Fase:** F1
- **Tanggal:** 2026-12-20 (sesi lanjutan)

## Keadaan di basis data

Di `edutren_dev` (dan `edutren_test`), keempat tabel belum punya RLS:
- `core_context_memberships`: kolom `scope_type`, `foundation_id`, `institution_id`; tidak ada `scope_id`.
  Hanya nilai `FOUNDATION` dan `INSTITUTION`.
- `core_mobile_brand_configs`: `scope_type`, `scope_id`.
- `core_workspace_domains`: `scope_type`, `scope_id`.
- `core_workspace_modules`: `scope_type`, `scope_id`.

Peran `edutren` memiliki `BYPASSRLS`; `edutren_app` tidak (`rolbypassrls = f`). Pengujian dengan peran `edutren`
tidak dapat membuktikan isolasi RLS.

## Temuan pemeriksaan kode

- **Login, MFA, SSO, dan pembacaan keanggotaan** (`auth/mod.rs`, `mfa.rs`, `sso.rs`) memakai `begin_system_tx`
  (`app.bypass_rls = on`). Aman bila kebijakan memakai `edutren_scope_allowed`.
- **Pembacaan modul aktif** (`registry.rs:68` `enabled_ids`) memakai `self.pool` tanpa transaksi konteks.
  Di bawah `edutren_app`, pembacaan tanpa konteks tenant akan mengembalikan kosong: modul tampak nonaktif.
  Harus dipastikan pemanggilnya selalu berada dalam konteks tenant atau sistem.
- **Pemuatan merek** (`mobile.rs:811` `load_brand`) dan konteks host (`domains.rs:475`) berjalan untuk permintaan
  publik tanpa token. Pemanggil dan konteks transaksinya belum diverifikasi untuk peran `edutren_app`.
- **Penulisan** (`registry.rs` INSERT/UPDATE modul, `domains.rs`, `mobile.rs`) berada dalam konteks tenant atau
  sistem; belum diverifikasi satu per satu.

## Keputusan yang diperlukan (kriteria F1.04: "pengecualian beralasan di DECISIONS")

1. Konteks untuk jalur publik (merek, host) dan pekerja latar belakang: `begin_system_tx` atau konteks tenant.
2. Kebijakan `core_context_memberships`: pengguna harus dapat membaca keanggotaannya lintas ruang kerja
   (saat ini dilakukan dalam transaksi sistem; apakah tetap demikian?).

## Yang belum

- Migrasi RLS (`ENABLE` dan `FORCE` plus kebijakan `edutren_scope_allowed`).
- Uji akses lintas tenant dengan `SET ROLE edutren_app` (dasar di `infra/dev/db-podman.sh`).
- `db_debt.json` `rls_missing` dan `rls_no_policy`: tidak diperiksa ulang.

## Keputusan pemilik (2026-12-20): disetujui

Pemilik menyetujui rekomendasi: jalur merek publik, konteks host, dan pekerja latar belakang memakai transaksi sistem
(dibatasi pada pembacaan lintas-yayasan, dicatat di DECISIONS.md); pembacaan keanggotaan milik pengguna memakai transaksi
sistem (seperti login), pembacaan per ruang kerja memakai kebijakan `edutren_scope_allowed`.

## Migrasi: belum dibuat (alasan)

Mengaktifkan FORCE RLS sekarang akan memutus jalur produksi di bawah `edutren_app`. Tempat yang harus diubah dulu:

- `registry.rs` (`core_workspace_modules`): pembacaan `enabled_ids` (baris 74 dan 147, lewat `self.pool`), pembacaan
  `fetch_all` di baris 258 dan 269, penulisan INSERT/UPDATE di baris 183, 199, 213, 231, 523, 562. Pembacaan dan penulisan
  ini tidak membawa konteks tenant, sehingga di bawah `edutren_app` hasilnya kosong atau ditolak. Perlu dipisah:
  pembacaan lintas-scope (pekerja, startup) memakai `begin_system_tx`; pembacaan dan penulisan per scope memakai
  `begin_tenant_tx(pool, foundation, institution)`.
- `apps/mod.rs` `update_mobile_branding` (UPSERT `core_mobile_brand_configs`): memakai `state.pool` tanpa konteks.
- `domains.rs` `host_context` (baris 503): pembacaan merek dengan `state.pool` tanpa konteks; perlu `begin_system_tx`.
- `mobile.rs` `load_brand` (baris 821): menerima `tx`; pemanggilnya perlu diperiksa.
- `core_workspace_domains`: tidak ada pembaca SQL di kode; aman diaktifkan RLS, atau dihapus bila pemilik setuju
  (tabel berisi data, penghapusan destruktif perlu persetujuan terpisah).
- `core_context_memberships`: pembacaan login dan MFA memakai `begin_system_tx` (aman); pembacaan lain perlu diperiksa.

Urutan yang disarankan: (1) refaktor registry dan `update_mobile_branding` ke konteks tenant/sistem dengan uji
(bukan migrasi); (2) migrasi RLS; (3) uji akses sebagai `edutren_app` (`SET ROLE` atau login peran).

## Langkah 1 (2026-12-20): baca enabled_ids dalam konteks tenant

- `registry.rs`: `enabled_ids` membaca `core_workspace_modules` dalam transaksi `scope_tx` (konteks tenant ruang kerja
  itu, lewat `begin_tenant_tx`). Belum mengubah pembacaan lain atau penulisan.
- Gerbang: `cargo clippy -p edutren-core --all-targets -- -D warnings` OK;
  `edutren-tenant-tests`: `module_registry` 4 lulus, `module_scope` 3 lulus, `crud_module_gate` 3 lulus,
  `invoicing_cross_tenant_http` 2 lulus.

## Sisa langkah

- `registry.rs`: `workspace_facts` dan fungsi tulis (`install_module`, `plan_install`, `install_many`,
  `inherit_from_foundation`, `disable_module`, `disable_many`) serta `sync_catalog` (jika menyentuh tabel ini).
- `apps/mod.rs` `update_mobile_branding`; `domains.rs` `host_context` (merek, sistem tx).
- Setelah itu: migrasi RLS, dan uji sebagai `edutren_app`.

## Langkah 2 (2026-12-20): migrasi 095 dan uji sebagai `edutren_app`

- Migrasi `20261210000095_rls_core_scoped_tables.sql` dibuat (RLS + FORCE + kebijakan `edutren_scope_allowed` untuk
  `core_workspace_modules`, `core_mobile_brand_configs`, `core_workspace_domains`, `core_context_memberships`).
  Diterapkan ke `edutren_test` lewat sqlx. Belum diterapkan ke `edutren_dev`.
- Verifikasi isolasi manual (psql sebagai `edutren_app`): tanpa konteks 0 baris; dengan konteks lembaga A hanya baris
  A; `app.bypass_rls=on` menampilkan semua. Isolasi berfungsi.
- Uji tenant sebagai `edutren_app` gagal, tetapi penyebabnya bukan RLS: `sqlx::migrate!` di 42 berkas uji dijalankan
  memakai `DATABASE_URL` yang sama dengan koneksi aplikasi. Peran `edutren_app` tidak punya `CREATE` pada skema
  `public` (`has_schema_privilege` = f) dan tidak dapat membaca `_sqlx_migrations`, sehingga setiap uji gagal pada
  langkah migrasi dengan `42501 permission denied for schema public`.
- Kegagalan yang sama tercatat pada `invoicing_cross_tenant_http`, `module_registry`, dan seluruh berkas uji lain
  yang memanggil `sqlx::migrate!`.
- Status: MENUNGGU keputusan harness uji (lihat PROGRESS). Migrasi 095 belum diverifikasi di bawah `edutren_app`,
  maka belum boleh diterapkan ke `edutren_dev`.

## Langkah 3 (2026-12-20): harness migrasi terpisah dan uji penuh sebagai `edutren_app`

- Keputusan pemilik: opsi 1 (rekomendasi). Dibuat `backend/tests/tenant/tests/common/mod.rs::migrate`, yang
  menjalankan migrasi lewat `EDUTREN_TEST_MIGRATE_URL` (peran pemilik) dan memakai `DATABASE_URL` bila tidak di-set.
  42 berkas uji memanggil helper ini.
- Uji sebagai peran pemilik: `mobile_bootstrap` 4/4, `module_registry` 5/5, `module_migrations` 4/4 lulus.
- Suite penuh sebagai `edutren_app` (`DATABASE_URL` = `edutren_app`, `EDUTREN_TEST_MIGRATE_URL` = pemilik):
  **104 lulus, 22 gagal** (15 target). Log: `/tmp/app_suite.log` (bukan bagian repo).
- Kelompok kegagalan (belum diperbaiki):
  1. Migrasi runner modul gagal `permission denied for schema public` (`runner_menerapkan_migrasi…`,
     `folder_modul_terpasang…`, `checksum_berubah_ditolak`): peran aplikasi tidak bisa membuat skema `m_<modul>`.
     Perlu keputusan desain: siapa pembuat skema modul.
  2. Fixture menulis tanpa bypass (WITH CHECK RLS): `core_workspace_modules` (`pasang_paket…`, `menu_web_paket…`),
     `mod_accounts` (`jurnal_otomatis…`), `core_institution_capabilities` (`install_follows…`). Perbaikan di uji.
  3. Kode produksi membaca tanpa konteks: `fetch_brand_slug` (`apps`/`middleware`) membaca
     `core_mobile_brand_configs` lewat `state.pool` → kosong di bawah RLS (`merek_baru_berlaku…`). Ini celah F1.04.
  4. Pembacaan lain kosong di bawah RLS atau salah peran: `patch_ditahan…`, `approval_notifies…`,
     `callback_tls…`, `domain_baru_otomatis…` (DATABASE_ERROR), `login_upstream_google…`, `klien_publik_mobile…`,
     `kunci_kedaluwarsa…`, `kebijakan_peran_memaksa…` (ROLE_NOT_ALLOWED), `akun_layanan…`, `core_jobs…`,
     `halaman_publik…` (`session_replication_role` butuh superuser), `arsip_*`, `manifest_setiap_modul…`.
- Status F1.04: SEBAGIAN. Migrasi 095 tetap tidak diterapkan ke `edutren_dev`.

## Langkah 4 (2026-12-20): perbaikan kode dan fixture

- Kode produksi: `middleware.rs::fetch_brand_slug` membaca merek dalam `begin_system_tx` (penentuan merek sebelum
  scope diketahui; konsisten dengan keputusan transaksi sistem untuk pembacaan lintas ruang kerja).
- Fixture (uji): sisipan `core_workspace_modules` (`module_packages` x2), `core_institution_capabilities`
  (`module_registry`), dan `mod_accounts` (`wp102_finance`) dibungkus `tenant::scope(bypass(), …)`.
  Sisipan `module_packages` untuk `replace` tetap utuh (dicek dengan git diff).
- Uji sebagai `edutren_app` pada berkas terdampak: `mobile_bootstrap`, `module_packages` (sebagian), `module_registry`,
  `wp102_finance` (sebagian), `public_pages`, `module_migrations`, `invoicing_cross_tenant_http`. Log: `/tmp/app_suite2.log`.
- Masih gagal (belum diperbaiki):
  - `module_migrations`/`module_packages` (`folder_modul_terpasang`, `checksum_berubah_ditolak`,
    `runner_menerapkan_migrasi`): skema modul (keputusan desain, lihat Langkah 3).
  - `menu_web_paket_dari_manifest_hanya_saat_aktif`: fixture membuat skema (`permission denied for database`).
    Perbaikan: pakai pool pemilik untuk fixture.
  - `halaman_publik_mengikuti_host_dan_modul_aktif`: bersih-bersih memakai `session_replication_role` (perlu
    superuser). Perbaikan: pakai pool pemilik untuk bersih-bersih.
  - `jurnal_otomatis_idempoten_dan_balik`: sisipan `mod_journal_account_mappings` tanpa bypass.
  - `install_follows_institution_applicability_and_capabilities`: assertion, belum diselidiki.
- Suite penuh sebagai `edutren_app` belum dijalankan ulang setelah perbaikan ini.
- Suite penuh sebagai `edutren_app` setelah Langkah 4: **106 lulus, 20 gagal** (sebelumnya 104/22). Log:
  `/tmp/app_suite3.log`. Gagal: `akun_layanan…`, `approval_notifies…`, `arsip_purge…`, `arsip_ruang_kerja_lain…`,
  `callback_tls…`, `checksum_berubah_ditolak`, `core_jobs…`, `domain_baru…`, `folder_modul_terpasang…`,
  `halaman_publik…`, `install_follows…`, `jurnal_otomatis…`, `kebijakan_peran…`, `klien_publik_mobile…`,
  `kunci_kedaluwarsa…`, `login_upstream_google…`, `manifest_setiap_modul…`, `menu_web_paket…`, `patch_ditahan…`,
  `runner_menerapkan…`.

## Langkah 5 (2026-12-20): keputusan skema modul (disetujui pemilik)

- Keputusan: runner migrasi modul berjalan sebagai peran migrasi, bukan peran aplikasi. Di produksi ini sudah
  berlaku: `bins/edutren-server/src/main.rs` memakai `migration_pool` (`MIGRATION_DATABASE_URL`, bawaan
  `DATABASE_URL`) untuk `backfill_legacy` dan `apply_installed`.
- Uji: `module_migrations.rs::setup` kini memakai `EDUTREN_TEST_MIGRATE_URL` (fallback `DATABASE_URL`).
  Dalam harness dev URL tersebut adalah peran pemilik. Peran `edutren_migrator` belum diuji sendiri.
- Gerbang: `module_migrations` 5/5 lulus sebagai `edutren_app` (dengan URL migrasi).
- Suite penuh sebagai `edutren_app`: **109 lulus, 17 gagal** (sebelumnya 106/20). Log: `/tmp/app_suite4.log`.
- Tindak lanjut (belum): (a) verifikasi `edutren_migrator` punya CREATE pada basis data test dan dokumentasikan
  `MIGRATION_DATABASE_URL` di runbook (`docs/07-deployment`). (b) 17 kegagalan sisa.

## Langkah 6 (2026-12-20): `halaman_publik` lulus sebagai `edutren_app`

- `public_pages.rs::cleanup` memakai URL migrasi (peran pemilik di harness dev) untuk `session_replication_role`.
  `halaman_publik_mengikuti_host_dan_modul_aktif`: lulus sebagai `edutren_app`. Sisa kegagalan suite penuh: 16 (dari 17).

## Langkah 7 (2026-12-20): peran migrasi `edutren_migrator` di basis data test

- Disetujui pemilik. Diberikan: `GRANT CREATE ON DATABASE edutren_test` dan `GRANT CREATE ON SCHEMA public` kepada
  `edutren_migrator` (basis data dev sudah memiliki keduanya).
- Probe manual sebagai `edutren_migrator` (`BEGIN; CREATE TABLE public.zz_probe …; ROLLBACK;`) berhasil.
- Namun suite penuh dengan `EDUTREN_TEST_MIGRATE_URL` = `edutren_migrator` gagal 125 uji dengan
  `42501 permission denied for schema public` pada `common::migrate` (posisi 29). Penyebab belum ditemukan.
- Harness dikembalikan ke URL pemilik (`EDUTREN_TEST_MIGRATE_URL` = pemilik) untuk uji. Hasil terakhir dengan
  harness itu: 109 lulus, 17 gagal (Langkah 5), ditambah `halaman_publik` yang kini lulus (Langkah 6).
- Tindak lanjut: cari statement yang gagal (log sqlx dengan `RUST_LOG`), lalu bandingkan dengan izin yang
  dibutuhkan migrasi inti. Hingga itu, `common::migrate` memakai peran pemilik.

## Langkah 8 (2026-12-20): sisa kegagalan `edutren_app` ditutup

Perbaikan kode produksi (celah RLS nyata):
- `auth/mod.rs::fetch_user_contexts`: keanggotaan milik pengguna dibaca dalam transaksi sistem (login, pilih
  konteks, SSO). Sebelumnya token terbit tanpa peran di bawah RLS (gejala: MFA `ROLE_NOT_ALLOWED`, SSO
  `institution_id` salah).
- `auth/mod.rs::setup_status` (`GET /api/v1/setup`): pemeriksaan admin lewat transaksi sistem. Sebelumnya dapat
  melaporkan `needs_setup: true` padahal admin ada. `POST /setup` sudah memakai transaksi sistem, jadi kunci setup
  tidak pernah dapat dilewati.
- `domains.rs::create_binding` (keunikan hostname) dan `update_domain_settings` (konflik dengan ruang kerja lain):
  transaksi sistem. Sebelumnya konteks tenant hanya melihat binding sendiri, sehingga konflik lintas ruang kerja
  tidak terdeteksi.
- `registry.rs::workspace_facts`: `core_institution_capabilities` dibaca lewat `scope_tx`.
- `migrate/mod.rs::grant_module_schema` (baru, `pub`): setelah migrasi modul, `edutren_app` mendapat USAGE dan DML
  atas `m_<modul>` (sama dengan skema bawaan migrasi `20261210000080`).

Perbaikan harness uji (meniru produksi):
- Router uji `sso_provider` (domain) dan `mfa_totp` memasang `tenant_scope`, seperti `/api/v1` di produksi.
- Pemanggilan langsung fungsi inti (`decide_request`, `archive::*`) dibungkus konteks lembaga pemanggil.
- Fixture dan verifikasi yang menulis/membaca tabel ber-RLS di luar request memakai `tenant::scope(bypass(), …)`;
  pemanggilan pekerja latar (`jobs::*`) sengaja tidak dibungkus.
- Fixture paket membuat skema lewat `common::owner_pool()` lalu memanggil `grant_module_schema`.

Gerbang:
- Suite tenant sebagai `edutren_app` (`EDUTREN_TEST_MIGRATE_URL` = pemilik): **126 lulus, 0 gagal**.
- Suite tenant sebagai pemilik (`infra/dev/test.sh`): **126 lulus, 0 gagal**.
- `cargo fmt --all -- --check`: exit 0 (setelah `rustfmt` pada 8 berkas yang diubah).
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0.
- `cargo test --workspace`: **berhenti karena rustc ICE** (`rustc_query_system/src/dep_graph/serialized.rs:70`,
  saat mengompilasi `edutren-authz-tests`). Sebelumnya di sesi yang sama object di `libedutren_core*.rlib` rusak
  ("neither ET_REL nor LLVM bitcode"), diatasi `cargo clean -p edutren-core`. Sesuai AGENTS.md, build dihentikan dan
  dilaporkan. Hasil 126/126 di atas perlu dikonfirmasi ulang setelah host dinyatakan stabil.

Belum:
- `cargo test --workspace` penuh setelah host stabil.
- Peran `edutren_migrator` sebagai URL migrasi harness: gagal 125 uji dengan `permission denied for schema public`
  pada `common::migrate` (Langkah 7), penyebab belum ditemukan.
- Migrasi 095 ke `edutren_dev` (perlu persetujuan pemilik; dev sudah disetujui hanya untuk 094).

## Langkah 9 (2026-12-20): konfirmasi workspace dan harness peran migrator

- `cargo test --workspace` (setelah `cargo clean -p edutren-authz-tests`): **506 lulus, 0 gagal**. F1.04 terkonfirmasi
  di level workspace.
- Penyebab kegagalan harness `edutren_migrator` (Langkah 7) ditemukan: bukan bug produk. Produksi
  (`infra/dev/bootstrap-linux.sh`) membuat basis data dengan pemilik `edutren_migrator`, sedangkan dev dan test dibuat
  dengan pemilik `edutren` (semua 278 tabel dan `_sqlx_migrations` milik `edutren`; `MIGRATION_DATABASE_URL` dev juga
  `edutren`). Migrator tidak dapat `SELECT` dari `_sqlx_migrations` milik `edutren`.
- `infra/dev/db-test.sh` mendapat mode `--prod-roles` (pemilik `edutren_migrator`, `GRANT ALL ON SCHEMA public`),
  meniru bootstrap produksi. Perilaku bawaan tidak berubah. `edutren_test` dibuat ulang dengan
  `--reset --prod-roles` (hanya basis data test).
- Uji suite penuh dalam mode itu **belum selesai**: build gagal dengan
  `LLVM error: st_name … past the end of the string table` saat menulis `libmod_wallet*.rlib`. Ini kerusakan artefak
  build ketiga di sesi ini (sebelumnya: object rusak di `libedutren_core*.rlib`, lalu rustc ICE di
  `dep_graph/serialized.rs`). Host tidak memiliki EDAC (kemungkinan RAM non-ECC) dan log kernel tidak menunjukkan
  galat. Sesuai AGENTS.md, build dihentikan dan dilaporkan ke pemilik.
- Catatan: `edutren_test` kini kosong dalam mode `--prod-roles`. Uji lewat `infra/dev/test.sh` (peran `edutren`,
  superuser) tetap bisa menjalankan migrasi sendiri. Untuk kembali ke mode lama: `infra/dev/db-test.sh --reset`.

## Langkah 10 (2026-12-20): harness peran migrator tuntas

- Host di-reboot pemilik (memtest86+); setelah itu build dengan `-j 2` berjalan tanpa kerusakan artefak
  (empat build penuh: tidak ada ICE, galat LLVM, atau SIGSEGV di log).
- Putaran pertama mode `--prod-roles` (`DATABASE_URL`=`edutren_app`, `EDUTREN_TEST_MIGRATE_URL`=`edutren_migrator`):
  125 lulus, 1 gagal. `public_pages.rs` cleanup memakai `SET LOCAL session_replication_role = replica`, yang hanya
  boleh superuser. Diganti `ALTER TABLE m_sign.mod_sign_documents DISABLE/ENABLE TRIGGER trg_sign_documents_immutable`
  di transaksi yang sama (cukup hak pemilik tabel; DDL transaksional sehingga sesi lain tidak melihat trigger mati).
- Uji flaky yang sudah ada sebelumnya: `membership_roles.rs::nik16` mengambil 15 digit awal UUIDv7 (timestamp),
  sehingga dua UUID berdekatan menghasilkan NIK sama (`23505 uq_core_users_nik`). Diganti 15 digit akhir (bit acak).
- Hasil (semua `cargo test -j 2`):
  - Mode prod-roles, tiga putaran: 126/0, 126/0, 127/0 (putaran ketiga termasuk uji F1.08 baru).
  - Mode pemilik `infra/dev/test.sh cargo test -p edutren-tenant-tests`: 127/0.
  - `infra/dev/test.sh cargo test --workspace`: **507 lulus, 0 gagal**.
  - `cargo fmt --all -- --check`: exit 0. `cargo clippy --workspace --all-targets -- -D warnings`: exit 0.
- Sisa F1.04: migrasi 095 ke `edutren_dev` (menunggu persetujuan pemilik).

## Koreksi (2026-12-20): 095 sudah ada di `edutren_dev`

- Saat pemilik meminta "terapkan semua", pemeriksaan `_sqlx_migrations` di `edutren_dev` menunjukkan 095 sudah
  terpasang sejak `2026-12-19 16:50:39 UTC` (23:50:39 WIB). Waktunya sama dengan pemasangan biner F1.05 dan restart
  `edutren.service`: gateway menjalankan migrasi tertanam saat start, sehingga 095 ikut diterapkan tanpa disadari.
  Catatan sebelumnya ("hanya di test", Langkah 8–10) keliru untuk dev.
- Keempat tabel di dev: `relrowsecurity` dan `relforcerowsecurity` = true.
- Pemilik menyetujui penerapan (2026-12-20, "terapkan semua"), jadi tidak ada rollback. Backup dev sebelum langkah
  ini: `~/.local/share/edutren/backup/edutren_dev_pre095_202612200630.dump` (berisi skema dengan 095 sudah terpasang).
- Pelajaran: memasang biner gateway baru ke dev = menerapkan semua migrasi baru di biner itu. Sebelum restart,
  bandingkan `max(version)` di `_sqlx_migrations` dengan berkas `backend/migrations/` terbaru.

## Penutupan (2026-12-20)

- `python3 tools/analysis/db_lint.py`: keempat tabel hilang dari `rls_missing` dan `rls_no_policy`. Baseline
  `tools/analysis/db_debt.json` diperbarui **hanya** untuk dua daftar itu (kini kosong); `db_lint.py` setelahnya:
  "Status: OK".
- `db_lint.py --write` sempat juga mengubah entri di luar lingkup (atribusi FK `saf_evote_voter_roll.student_id`
  dari `student_affairs` ke `evote`, dan `20261209000080_fase4_student_affairs.sql` masuk `mixed_migrations`).
  Perubahan itu dibatalkan (GUIDELINE §15) dan dicatat untuk F3.01/F3.04.
- `core_workspace_domains` diberi RLS, tidak dihapus (tidak ada pembaca SQL; penghapusan butuh keputusan terpisah).
- Gateway dev dipasang ulang dengan biner baru (lama disimpan `.prev`), `edutren.service` aktif, `/health/ready` 200,
  `max(version)` dev tetap `20261210000095`, tidak ada galat/panic di jurnal sejak restart.
- Status F1.04: **DONE** (kriteria `db_debt.json` terpenuhi).
