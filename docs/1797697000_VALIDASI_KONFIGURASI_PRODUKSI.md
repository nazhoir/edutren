# F1.01 — Validasi konfigurasi produksi saat start

- **Tugas:** F1.01
- **Status:** DONE
- **Fase:** F1
- **Tanggal:** 2026-12-19 (sesi lanjutan)

## Yang dikerjakan

`backend/crates/edutren-core/src/config.rs`:
- `production_config_issues(get)` memeriksa, hanya saat `APP_ENV=production`:
  - `JWT_ACCESS_SECRET` dan `JWT_REFRESH_SECRET`: kosong, memakai awalan bawaan `dev_only_`, atau kurang dari 32 byte.
  - `EDUTREN_LICENSE_PUBLIC_KEY`, `EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY`, dan `PUBLIC_APP_URL` wajib ada.
  - `DATABASE_URL` wajib ada dan tidak memakai pengguna `postgres`.
  - `CORS_ALLOWED_ORIGINS` wajib ada dan tidak memuat `localhost` atau `127.0.0.1`.
- `AppConfig::from_env` menolak start dengan daftar galat berbahasa Indonesia. Galat hanya menyebut nama variabel.

## Gerbang yang dijalankan

- `infra/dev-rust.sh cargo test -p edutren-core production_` → 4 lulus (`production_accepts_complete_config`,
  `production_rejects_default_or_short_jwt_secret`, `production_requires_public_keys_and_public_url`,
  `production_rejects_superuser_database_and_localhost_cors`).
- `infra/dev-rust.sh cargo test -p edutren-core` → 152 lulus, 0 gagal.
- `infra/dev-rust.sh cargo clippy -p edutren-core --all-targets -- -D warnings` → OK.
- `infra/dev-rust.sh cargo fmt --all -- --check` → exit 0.

## Yang belum

- **Keputusan `/health/ready` (diputuskan 2026-12-20, disetujui pemilik): tidak diubah.** Rincian konfigurasi
  tetap hanya di `/api/v1/system/readiness` (memerlukan autentikasi). `/health/ready` tetap publik dan hanya
  memeriksa basis data, sehingga tidak membocorkan detail pemasangan. Tugas ini ditutup pada bagian ini.
- (Riwayat usul) **`/health/ready` belum melaporkan status konfigurasi.** Keputusan yang perlu dikonfirmasi pemilik: `/health/ready`
  bersifat publik tanpa autentikasi dan hanya memeriksa basis data. Server produksi yang berjalan sudah lolos
  `production_config_issues`, jadi status konfigurasi selalu valid saat hidup. Menambahkan daftar variabel yang
  kurang ke endpoint publik akan membocorkan detail pemasangan. Laporan rinci sudah ada di
  `/api/v1/system/readiness` (`readiness.rs`, memerlukan autentikasi). Usul: tambahkan hanya `"config": "ok"`
  (tanpa nama variabel) ke `/health/ready`, atau tutup tugas ini dengan rujukan ke `/api/v1/system/readiness`.
- ~~Pemeriksaan superuser hanya dari nama pengguna `postgres`.~~ Selesai 2026-12-20: `db::app_role_privilege_issues`
  membaca `rolsuper`/`rolbypassrls` peran `current_user`; `main.rs` menolak start produksi bila salah satunya benar.
- **Pemeriksaan `PUBLIC_APP_URL`** dilakukan di `from_env`. Penulis pemasang (`installer.rs`) menulis nilai ini,
  tetapi konfigurasi server belum membacanya di tempat lain.

## Dampak yang perlu diperhatikan pemilik

- `infra/docker-compose.selfhosted.yml` menetapkan `APP_ENV: production` tetapi tidak menyetel
  `EDUTREN_LICENSE_PUBLIC_KEY`, `EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY`, `PUBLIC_APP_URL`, atau `CORS_ALLOWED_ORIGINS`.
  Setelah perubahan ini, layanan `api` pada compose tersebut **tidak akan start** sampai variabel itu diisi.
  Ini sesuai tujuan F1.01, tetapi belum diubah compose-nya (di luar lingkup tugas; catatan untuk F6.02).
  **Selesai 2026-12-20:** compose mewajibkan (`:?`) `CORS_ALLOWED_ORIGINS`, `PUBLIC_APP_URL`, `PUBLIC_ORIGIN`,
  `EDUTREN_LICENSE_PUBLIC_KEY`, `EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY` dan meneruskan URL lisensi opsional;
  `docs/07-deployment/deployment-guide.md` §1.3 diperbarui.

## Penutupan (2026-12-20T09:04+07:00)
| Perintah | Hasil |
|---|---|
| `docker-compose -f infra/docker-compose.selfhosted.yml --env-file <env minimal> config -q` | menolak tanpa variabel baru (pesan menyebut nama variabel); lolos setelah diisi |
| `infra/dev-test.sh cargo test -j 1 -p edutren-tenant-tests --test db_role` (superuser `edutren`) | 1 lulus — superuser + BYPASSRLS terdeteksi |
| sama dengan `DATABASE_URL`=`edutren_app` | 1 lulus — tanpa catatan |
| `cargo clippy -j 1 --workspace --all-targets -- -D warnings`, `cargo fmt --check` | OK |
