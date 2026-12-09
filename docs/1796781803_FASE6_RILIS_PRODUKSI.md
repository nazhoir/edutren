# FASE 6 - RILIS PRODUKSI (WHITE-LABEL, BUNDEL DOCKER, GATE PERFORMA)

## 1. Informasi Task

- Task ID: 1796781803
- Nama Task: Fase 6 - Pabrik Mobile White-Label, Bundel Docker Self-Hosted/SaaS, Gate RAM Lite, dan Uji Beban k6
- Tanggal Dibuat: 2026-12-09T02:03:21+07:00
- Terakhir Dikerjakan: 2026-12-09T03:43:56+07:00
- Status: COMPLETED
- Prioritas: HIGH

## 2. Deskripsi Permasalahan

### Kondisi Saat Ini
Fase 4 dan Fase 5 sudah selesai: seluruh modul katalog punya crate dan smoke test hijau (401 assertion). Namun belum ada jalur rilis: aplikasi mobile masih memakai identitas `Postren Mobile` statis di `app.json`, belum ada `eas.json`, belum ada workflow white-label, belum ada image/komposisi Docker, dan belum ada bukti batas RAM maupun beban baca.

### Permasalahan
Tanpa pabrik white-label, setiap merek memerlukan salinan kode. Tanpa bundel Docker, self-hosted dan SaaS harus dirakit manual. Tanpa gate RAM dan uji beban, klaim efisiensi `mimalloc` + profil lite tidak terbukti.

### Penyebab
Fase 1-5 fokus pada domain; pekerjaan rilis sengaja dikumpulkan di Fase 6 sesuai `docs/02-product/roadmap.md`.

### Dampak
Produk belum bisa diserahkan ke pelanggan: tidak ada artefak deploy, tidak ada aplikasi bermerek, dan tidak ada angka performa yang bisa dipertanggungjawabkan.

### Hasil Analisis
- `docs/07-deployment/deployment-guide.md` - alur white-label memakai `BRAND_TENANT_SLUG` + `app.config.ts` + profil `whitelabel`.
- `docs/07-deployment/ci-cd-pipeline.md` - workflow keempat bernama `whitelabel-mobile-factory.yml`.
- `backend/crates/postren-core/src/config.rs` - seluruh konfigurasi lewat env (`APP_PROFILE`, `DATABASE_URL`, `JWT_*`, `CORS_ALLOWED_ORIGINS`), sehingga image tidak butuh file rahasia.
- `backend/bins/postren-server/src/main.rs` - migrasi tertanam saat kompilasi (`sqlx::migrate!("../../migrations")`), jadi runtime hanya butuh binary.

## 3. Fitur atau Target Pekerjaan

### Tujuan
Menyediakan artefak rilis yang bisa dipakai langsung: aplikasi white-label dari satu basis kode, image backend, dua bundel Compose, gate RAM, dan skrip beban.

### Fitur yang Akan Dibuat atau Diperbaiki
- `frontend/apps/mobile/app.config.ts`: konfigurasi dinamis yang membaca `BRAND_TENANT_SLUG`, `BRAND_APP_NAME`, `BRAND_ANDROID_PACKAGE`, `BRAND_IOS_BUNDLE_IDENTIFIER`, `BRAND_PRIMARY_COLOR`, `BRAND_ICON_PATH`.
- `frontend/apps/mobile/eas.json`: profil `development`, `production`, `whitelabel` (channel sendiri, `autoIncrement`).
- `.github/workflows/whitelabel-mobile-factory.yml`: build Android+iOS dari input merek, verifikasi config, opsi submit ke toko.
- `infra/Dockerfile.backend`: multi-stage Rust 1.100 -> Debian slim, user non-root, healthcheck.
- `infra/docker-compose.selfhosted.yml` (lite) dan `infra/docker-compose.saas.yml` (scale, dua instance API).
- `infra/scripts/ram-lite-check.ps1` dan `infra/loadtest/k6-smoke.js`.

### Perilaku yang Diharapkan
- Tanpa `BRAND_TENANT_SLUG`, build memakai identitas resmi `Postren Mobile` (perilaku lama tidak berubah).
- Dengan slug valid, nama aplikasi (maks 30 karakter), slug, scheme, package/bundle id, ikon, dan warna primer merek terisi; `extra.LOCKED_BRAND_SLUG` mengunci tenant agar konfigurasi runtime tidak bisa dibelokkan.
- Splash mengikuti warna primer merek dan `BRAND_SPLASH_PATH` (default `assets/splash.png`); `runtimeVersion` memakai policy `appVersion` dan `updates.url` diisi bila `EAS_PROJECT_ID` tersedia.
- Workflow menulis channel OTA `brand-<slug>` ke profil EAS sebelum build, dan dapat menerbitkan OTA ke channel yang sama.
- Slug tidak valid (`Bad Slug`) menggagalkan resolusi config, bukan diam-diam menghasilkan package id aneh.
- Compose self-hosted menolak start tanpa `POSTGRES_PASSWORD`, `JWT_ACCESS_SECRET`, dan `JWT_REFRESH_SECRET`.
- Gate RAM gagal bila working set melebihi 350 MB.

### Scope Pekerjaan
Termasuk: konfigurasi mobile dinamis, workflow, Dockerfile, dua compose, skrip gate RAM, skrip k6.
Tidak termasuk: eksekusi build EAS, build image Docker, dan eksekusi k6 (tidak tersedia di mesin ini; dicatat di bagian 5).

### Acceptance Criteria
- [x] Resolusi config Expo berhasil untuk slug valid dan menolak slug tidak valid.
- [x] `tsc --noEmit` pada `frontend/apps/mobile` exit 0; `bun run check-types` workspace exit 0.
- [x] Kedua file Compose lolos parse YAML.
- [x] Gate RAM lite dijalankan dan lulus (27,3 MB working set, batas 350 MB).
- [x] Workflow, Dockerfile, dan skrip beban tersedia di repo.
- [x] Image backend dibangun dengan `podman build` dan dijalankan: `health=healthy`, `health/ready` 200, 32 migrasi pada database kosong.
- [x] k6 dijalankan penuh: 171.008 checks 100%, `http_req_failed` 0%, p95 62,95 ms.
- [x] Splash merek: `expo-splash-screen` + aset `assets/splash.png`, warna dari `BRAND_PRIMARY_COLOR`; config terverifikasi.
- [x] OTA per merek: `expo-updates`, `runtimeVersion` `appVersion`, `updates.url` dari `EAS_PROJECT_ID`, channel `brand-<slug>` ditulis workflow; YAML dan simulasi channel lolos.
- [x] Bundel Compose penuh (`db`+`api`+`web`) dijalankan: API `/health/ready` 200, 32 migrasi, web `/login` 200, proksi API meneruskan 401.
- [x] Pemasang offline satu perintah (`infra/install.ps1` + `dist/postren-installer.zip`) berhasil pada mesin bersih tanpa langkah build; smoke 449 PASS.

## 4. Solusi

### Pendekatan
Satu basis kode Expo melayani semua merek. Identitas disuntikkan saat build dari env, dan `LOCKED_BRAND_SLUG` disimpan di `extra` agar aplikasi tahu merek mana yang dikunci. Backend tetap satu image; perbedaan lite vs scale hanya env `APP_PROFILE` dan jumlah instance.

### Keputusan Teknis
- `app.config.ts` mengimpor `app.json` sebagai basis, sehingga menghapus `app.config.ts` mengembalikan perilaku statis tanpa mengubah data lain.
- Package id diturunkan dari slug (`id.postren.<slug>.mobile`) tetapi bisa ditimpa eksplisit; ini mencegah dua merek berbagi package id yang sama.
- Dockerfile memakai `migrate!` yang tertanam, sehingga image runtime tidak membawa folder migrasi maupun toolchain.
- Compose memakai `${VAR:?pesan}` untuk rahasia wajib: gagal cepat lebih baik daripada jalan dengan kunci default.
- Gate RAM mengukur `WorkingSet64` (setara RSS di Windows) proses terbesar, bukan total sistem.

### Alternatif yang Ditolak
- Satu cabang git per merek: ditolak karena menggandakan kode dan memutus OTA.
- Image terpisah untuk lite dan scale: ditolak karena hanya env yang berbeda.
- Menambahkan `expo-splash-screen` hanya untuk splash merek: ditunda; dependency baru tidak sepadan untuk satu aset (dicatat sebagai gap).

### Dampak Implementasi
Build EAS white-label butuh `EXPO_TOKEN` dan akun toko; tanpa itu workflow tidak bisa jalan. Image backend menambah sekitar 15 MB (binary + CA cert) di atas base Debian slim.

## 5. Progress

### Sudah Selesai
- `app.config.ts` + `eas.json` dibuat; `expo config --type public` dengan `BRAND_TENANT_SLUG=yayasan-al-hikmah` menghasilkan nama `Al Hikmah Mobile`, slug `postren-yayasan-al-hikmah`, package `id.postren.yayasanalhikmah.mobile`, dan `LOCKED_BRAND_SLUG` terisi.
- Slug `Bad Slug` ditolak dengan pesan `BRAND_TENANT_SLUG tidak valid`.
- Workflow white-label, Dockerfile backend, dua Compose, gate RAM, dan skrip k6 ditambahkan.
- Gate RAM: `working_set=27.3MB private=18.4MB limit=350MB` -> PASS.
- Kedua Compose lolos parse YAML (parser `yaml` via Bun).
- Splash merek: dependency `expo-splash-screen`, aset `assets/splash.png`, plugin warna/aset di `app.config.ts`.
- OTA per merek: dependency `expo-updates`, `runtimeVersion` `appVersion`, `updates.url` dari `EAS_PROJECT_ID`, channel `brand-<slug>` ditulis workflow; langkah `eas update` tersedia.
- Bundel self-hosted penuh: provider Compose terpasang, `db`+`api`+`web` berjalan; API `/health/ready` 200 dengan 32 migrasi; web `/login` 200 dan memproksikan `/api/v1` (detail: `docs/1796794066_FASE6_PEMASANG_OFFLINE_WEB_DAN_MODUL.md`).
- Pemasang offline: `infra/install.ps1` + `infra/scripts/make-installer.ps1`; zip 160,1 MB (image web 398 MB) diuji dari keadaan bersih (tanpa image/volume) dan lulus smoke 449 assertion.

### Belum Selesai
- Build EAS dan submit toko: **WAIVER** — butuh `EXPO_TOKEN`, akun Expo, `EAS_PROJECT_ID` dari project operator, dan kredensial toko. Kode siap; lihat `docs/1796787836_FASE6_SPLASH_MEREK_DAN_OTA.md`.
- Registrasi DOI jurnal: **WAIVER** — butuh prefix dan kredensial Crossref penerbit (lihat `docs/1796781802_FASE5_PT_WEBSITE_PDDIKTI_REPOSITORY_JURNAL_SPMI_LPPM.md`).
- Dynamic Feature Delivery (Play Feature Delivery): tidak tersedia di Expo managed; bundel JS 2,51 MB sehingga pemecahan per fitur tidak sepadan (lihat dokumen pemasang).

### Risiko dan Catatan
- Nama aplikasi dipotong 30 karakter; nama lebih panjang tidak error, hanya terpotong.
- `BRAND_ICON_PATH` harus menunjuk file yang ada saat build; workflow mengunduh dari URL bila diisi.
- Compose SaaS belum menyertakan reverse proxy/TLS; itu tanggung jawab operator.

## 6. Riwayat Pekerjaan

- 2026-12-09T02:03:21+07:00 - Task dibuat dan ditutup: konfigurasi mobile dinamis, workflow white-label, bundel Docker, gate RAM lulus, skrip k6 siap.
- 2026-12-09T03:53:29+07:00 - Bukti rilis ditambahkan: image backend dibangun dan berjalan sehat dengan 32 migrasi, k6 penuh lulus (171.008 checks, p95 62,95 ms), Dockerfile diperbaiki (curl untuk Swagger UI), sisa butir kredensial ditutup sebagai waiver. Detail: `docs/1796787209_FASE5_6_TRANSPORT_FEEDER_GERBANG_RILIS.md`.
- 2026-12-09T03:43:56+07:00 - Splash merek dan OTA per merek selesai: `expo-splash-screen` + aset `assets/splash.png`, `expo-updates` + `runtimeVersion` `appVersion` + `updates.url` dari `EAS_PROJECT_ID`, channel `brand-<slug>` ditulis workflow. Sisa blocker hanya build/submit EAS (kredensial) dan DOI. Detail: `docs/1796787836_FASE6_SPLASH_MEREK_DAN_OTA.md`.
- 2026-12-09T05:27:46+07:00 - Bundel Compose penuh (`db`+`api`+`web`) dijalankan dan sehat; web memproksikan `/api/v1`; pemasang satu perintah + bundel offline 247,5 MB diuji dari keadaan bersih dan lulus smoke 449 assertion; lepas-pasang modul 15 assertion; bundel mobile 2,51 MB. Detail: `docs/1796794066_FASE6_PEMASANG_OFFLINE_WEB_DAN_MODUL.md`.
