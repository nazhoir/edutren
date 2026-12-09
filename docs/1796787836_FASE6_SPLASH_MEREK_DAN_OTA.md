# FASE 6 - SPLASH MEREK DAN OTA PER MEREK

## 1. Informasi Task

- Task ID: 1796787836
- Nama Task: Fase 6 - Splash Merek dan OTA per Merek pada Aplikasi Mobile
- Tanggal Dibuat: 2026-12-09T03:43:56+07:00
- Terakhir Dikerjakan: 2026-12-09T03:43:56+07:00
- Status: COMPLETED
- Prioritas: HIGH

## 2. Deskripsi Permasalahan

### Kondisi Saat Ini
`frontend/apps/mobile` sudah punya konfigurasi merek dinamis (`app.config.ts`) dan profil EAS, tetapi splash masih memakai aset bawaan Expo dan tidak ada `expo-updates`. Keduanya dicatat sebagai waiver Fase 6.

### Permasalahan
- Splash tidak mengikuti warna/logo merek karena `expo-splash-screen` belum terpasang dan tidak ada aset splash.
- OTA tidak mungkin diterbitkan per merek karena `expo-updates` belum ada, `runtimeVersion` belum ditetapkan, dan channel build masih statis `whitelabel`.

### Penyebab
Fase 6 ditutup dengan waiver untuk dua butir ini; keduanya butuh dependency dan konfigurasi native, bukan kredensial.

### Dampak
Setiap merek tampil dengan splash yang sama dan perbaikan harus lewat build toko ulang, bukan OTA.

### Hasil Analisis
- `expo install` menyediakan `expo-splash-screen@~58.0.15` dan `expo-updates@~58.0.23` untuk SDK 58.
- Splash dapat memakai `backgroundColor` merek + satu gambar; gambar bawaan `assets/splash.png` sudah dibuat sehingga merek tanpa aset tetap punya splash.
- `updates.url` membutuhkan project ID EAS (`https://u.expo.dev/<id>`); nilainya dibaca dari `EAS_PROJECT_ID`.
- Channel EAS bersifat literal di `eas.json`, sehingga workflow perlu menulis `brand-<slug>` sebelum build.

## 3. Fitur atau Target Pekerjaan

### Tujuan
Menjadikan splash mengikuti warna dan aset merek, serta mengaktifkan OTA dengan satu channel per merek tanpa menduplikasi kode.

### Fitur yang Akan Dibuat atau Diperbaiki
- Dependency `expo-splash-screen` dan `expo-updates`.
- Aset `frontend/apps/mobile/assets/splash.png` (1024x1024, warna primer bawaan).
- `app.config.ts`: plugin splash (warna + `BRAND_SPLASH_PATH`), plugin updates, `runtimeVersion` policy `appVersion`, `updates.url` dari `EAS_PROJECT_ID`, `extra.eas.projectId`.
- `eas.json`: channel `production` eksplisit.
- Workflow: input `splash_url`, `update_channel`, `publish_update`; penulisan channel `brand-<slug>` ke `eas.json`; verifikasi config; langkah `eas update`.

### Perilaku yang Diharapkan
- Tanpa merek: splash memakai `#0f766e` + `assets/splash.png`, `runtimeVersion` `appVersion`, plugin `expo-updates` aktif.
- Dengan merek: nama/slug/package seperti sebelumnya, splash memakai `BRAND_SPLASH_PATH` bila diisi dan `BRAND_PRIMARY_COLOR` sebagai latar.
- Bila `EAS_PROJECT_ID` diisi: `updates.url = https://u.expo.dev/<id>` dan `extra.eas.projectId` terisi; bila kosong: tidak ada `updates.url` sehingga aplikasi memakai bundel di perangkat.
- Workflow menulis channel `brand-<slug>` (atau `update_channel`) ke profil `whitelabel` dan `production`, lalu `eas update --channel` memakai channel yang sama.

### Scope Pekerjaan
Termasuk: dependency, aset splash, konfigurasi app/EAS, workflow OTA, verifikasi config/typecheck/YAML.
Tidak termasuk: eksekusi build EAS dan submit toko (butuh `EXPO_TOKEN` + kredensial toko), registrasi DOI.

### Acceptance Criteria
- [x] `expo-splash-screen` dan `expo-updates` terpasang di `package.json`.
- [x] `bun run check-types` mobile exit 0.
- [x] `expo config --type public` tanpa merek: `runtimeVersion.policy = appVersion`, plugin `expo-updates`, splash `#0f766e` + `./assets/splash.png`.
- [x] `expo config --type public` dengan merek + `EAS_PROJECT_ID`: `updates.url = https://u.expo.dev/<id>`, `extra.eas.projectId` terisi, splash mengikuti warna merek.
- [x] Slug tidak valid tetap ditolak.
- [x] Workflow lolos parse YAML; simulasi penulisan channel menghasilkan `brand-yayasan-al-hikmah` pada profil `whitelabel` dan `production`.

## 4. Solusi

### Pendekatan
Konfigurasi merek tetap satu berkas (`app.config.ts`). Splash dan OTA ditambahkan sebagai konfigurasi rilis bersama yang selalu ada, dengan nilai yang berbeda per merek. Channel OTA ditulis ke `eas.json` oleh workflow karena EAS tidak membaca environment variable untuk `channel`.

### Keputusan Teknis
- `runtimeVersion` memakai policy `appVersion` agar OTA hanya masuk ke versi aplikasi yang kompatibel.
- `updates.url` hanya diisi bila `EAS_PROJECT_ID` tersedia; tanpa project ID, build tetap sah dan memakai bundel lokal.
- Splash memakai `resizeMode: "contain"` dan `imageWidth: 240` agar logo tidak terpotong di layar kecil.
- Channel default `brand-<slug>` memisahkan OTA antar merek meski memakai satu project EAS.
- `publish_update` terpisah dari build: build menghasilkan artefak toko, OTA diterbitkan hanya bila diminta.

### Alternatif yang Ditolak
- Hardcode `updates.url` ke satu project: ditolak karena project ID berbeda per operator dan membuat config tidak bisa dipakai ulang.
- Satu channel `production` untuk semua merek: ditolak karena OTA satu merek akan bocor ke merek lain.
- Memakai `expo-splash-screen` hanya untuk merek: ditolak; aplikasi tanpa merek juga butuh splash yang konsisten.
- Menambah aset splash per merek di repo: ditolak; workflow mengunduh dari `splash_url` saat build.

### Dampak Implementasi
Workflow memodifikasi `eas.json` sebelum build; perubahan itu tidak dikomit (hanya di runner). OTA hanya berfungsi setelah operator mengisi `EAS_PROJECT_ID` dan menjalankan `eas update:configure` di akun mereka.

## 5. Progress

### Sudah Selesai
- Dependency dan aset splash ditambahkan.
- `app.config.ts` memuat plugin splash/updates, runtimeVersion, updates URL, dan `extra.eas.projectId`.
- `eas.json` production punya channel; workflow punya input splash/channel/OTA dan verifikasi config.
- Verifikasi: mobile `tsc --noEmit` 0; config tanpa merek dan dengan merek sesuai harapan; slug invalid ditolak; YAML 0; simulasi channel benar.

### Belum Selesai (Blocker Eksternal)
- **Build EAS/native dan submit toko:** butuh `EXPO_TOKEN`, akun Expo, `EAS_PROJECT_ID` dari project operator, dan kredensial Google Play/App Store.
- **Registrasi DOI:** butuh prefix dan kredensial Crossref milik penerbit.

### Risiko dan Catatan
- `EAS_PROJECT_ID` harus diisi sebagai repository variable agar `updates.url` masuk ke build; tanpa itu OTA tidak aktif.
- Splash memakai satu gambar untuk terang/gelap; `dark` belum dikonfigurasi.
- Workflow menimpa `eas.json` di runner; jangan mengandalkan perubahan itu tersimpan di repo.

## 6. Riwayat Pekerjaan

- 2026-12-09T03:43:56+07:00 - Task dibuat dan ditutup: splash merek dengan aset bawaan, OTA per merek via runtimeVersion + channel `brand-<slug>`, verifikasi typecheck/config/YAML/simulasi channel.
