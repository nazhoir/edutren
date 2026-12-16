# UPGRADE DEPENDENSI FRONTEND KE VERSI TERBARU

## 1. Informasi Task

- Task ID: 1796751846
- Nama Task: Upgrade Dependensi Frontend ke Versi Terbaru
- Tanggal Dibuat: 2026-12-09T00:44:06+07:00
- Terakhir Dikerjakan: 2026-12-09T00:50:00+07:00
- Status: COMPLETED
- Prioritas: MEDIUM

## 2. Deskripsi Permasalahan

### Kondisi Saat Ini
Repo berisi dua pohon frontend: `frontend/` (workspace aktif: `apps/web`, `apps/fumadocs`, `packages/*`, plus `apps/mobile` yang dipasang terpisah) dan `frontend/edutren/` (scaffold Better-T-Stack duplikat tanpa `node_modules`, dengan `bun.lock` sendiri). Sebelum task ini, versi dependency tertinggal dari rilis registry (contoh: `@sveltejs/adapter-auto` 9.0.0 vs 10.0.0, `fumadocs-mdx` 15.6.4 vs 16.0.1, `expo` 58.1.0 vs 58.1.1).

### Permasalahan
Permintaan: perbarui semua paket ke versi terbaru termasuk Expo, lalu sesuaikan kode/konfigurasi dengan ketentuan versi tersebut.

### Penyebab
Dependency tidak pernah diperbarui sejak scaffold awal; beberapa paket juga belum mengikuti persyaratan peer dari versi baru (peer `expo-router`, warning config loader Vite 8.4, output nitro belum tercatat di turbo).

### Dampak
Tanpa upgrade: perbaikan bug/keamanan pada dependency tidak diterima, dan konfigurasi berpotensi patah saat upgrade dipaksakan tanpa penyesuaian.

### Hasil Analisis
`bun pm view`/registry npm dipakai untuk membandingkan versi terpasang vs `latest`. Ditemukan empat benturan kompatibilitas:
1. `@sveltejs/kit@3.5.2` (latest) menetapkan peer `typescript: ^6.0.0 || ^7.1.0`; TypeScript `latest` 7.0.2 tidak masuk rentang.
2. `expo install --check` mengunci `react`/`react-dom` 19.3.0 dan `react-native` 0.88.1 (SDK 58), menolak 19.3.1/0.88.2.
3. `babel-preset-expo@58.0.28` bergantung pada plugin `@babel/*` v7; `@babel/core` 8.1.5 tidak kompatibel.
4. `expo-router@58.0.34` membutuhkan peer `expo-constants`, `expo-linking`, `react-native-safe-area-context` sebagai dependency langsung.

## 3. Fitur atau Target Pekerjaan

### Tujuan
Menyamakan seluruh dependency aktif dengan versi terbaru yang kompatibel, tanpa merusak build/typecheck.

### Fitur yang Akan Dibuat atau Diperbaiki
Upgrade dependency root, `apps/web`, `apps/fumadocs`, `apps/mobile`, `packages/ui`; penyesuaian konfigurasi Vite/Turbo; penambahan peer native Expo; konsolidasi lockfile mobile.

### Perilaku yang Diharapkan
`bun run check-types` dan `bun run build` lulus; `expo install --check` dan `expo-doctor` lulus; aplikasi mobile dapat dibundel Metro.

### Scope Pekerjaan
Termasuk: `frontend/` (workspace aktif + `apps/mobile`).
Tidak termasuk: `frontend/edutren/` (scaffold duplikat, tidak dipakai/tidak terpasang), reformat Biome massal, build native EAS/prebuild.

### Acceptance Criteria
- [x] Semua paket di `frontend/` memakai versi `latest` registry, atau versi lain yang disertai alasan kompatibilitas yang tercatat.
- [x] `bun run check-types` lulus di seluruh paket (7 paket dalam scope turbo).
- [x] `bun run build` lulus untuk `web` dan `fumadocs`.
- [x] `apps/fumadocs` lolos `tsc --noEmit` dengan TypeScript 7.0.2.
- [x] `apps/mobile` lolos `tsc --noEmit`, `expo install --check`, dan `expo-doctor` (20/20).
- [x] Bundel Android berhasil dibuat via `expo export` (membuktikan Metro + Babel + expo-router resolve).
- [x] Tidak ada lockfile ganda di `apps/mobile`.

## 4. Solusi dan Rencana Pengerjaan

### Solusi
Update `package.json` per paket ke versi latest, kecuali empat kasus benturan di §2. Regenerate lockfile dengan Bun. Tambahkan peer native yang diminta `expo-router`. Sesuaikan konfigurasi yang dipaksa versi baru (Vite 8.4, Turbo output nitro).

### Pendekatan Teknis
- Versi ditulis eksplisit di `package.json`, lalu `bun install` (root) dan `bun install` (mobile) meregenerasi lock.
- Untuk Expo, gunakan `bunx expo install <paket>` agar versi mengikuti SDK, bukan menebak.
- Verifikasi bertahap: check-types → build → tsc fumadocs → expo check → expo-doctor → expo export.

### File atau Modul yang Terdampak
| File | Perubahan |
|---|---|
| `frontend/package.json` | biome 2.6.10, @types/node 26.6.11, turbo 2.11.14 |
| `frontend/bun.lock` | regenerasi |
| `frontend/apps/web/package.json` | adapter-auto 10.0.0, kit 3.5.2, vite-plugin-svelte 7.3.3, svelte 5.60.2, svelte-check 4.7.9, vite 8.4.2 |
| `frontend/apps/fumadocs/package.json` | fumadocs-core/base-ui 16.20.1, fumadocs-mdx 16.0.1, tanstack router/start/devtools/static-fns, lucide-react 1.89.0, takumi-js 2.22.1, plugin-react 6.3.1, serve 14.2.8, vite 8.4.2 |
| `frontend/apps/fumadocs/vite.config.ts` | import relatif `./src/lib/shared` → `./src/lib/shared.ts` |
| `frontend/apps/mobile/package.json` | expo 58.1.1, expo-router 58.0.34, expo-location 58.0.24, expo-notifications 58.1.11, expo-image-picker 58.0.10, metro-runtime 58.0.18, @expo/cli 58.1.23, babel-preset-expo 58.0.28, @babel/core 7.29.17; tambah expo-constants/expo-linking/react-native-safe-area-context |
| `frontend/apps/mobile/bun.lock` | regenerasi |
| `frontend/apps/mobile/package-lock.json` | dihapus (duplikat npm) |
| `frontend/packages/ui/package.json` | svelte 5.60.2, svelte-check 4.7.9 |
| `frontend/turbo.json` | tambah `.output/**` ke `build.outputs` |

### Tahapan Implementasi
- [x] Inventaris 9 `package.json` di `frontend/` + 5 di `frontend/edutren/`.
- [x] Bandingkan versi terpasang dengan registry `latest`; cek peer dependency versi baru.
- [x] Backup `package.json` + lock ke `_pkg_backup/` (repo tanpa git).
- [x] Update manifest dan `bun install` (root 400 paket; mobile 97 paket).
- [x] Hapus `package-lock.json` mobile; instalasi ulang hanya dengan Bun.
- [x] Tambah peer `expo-router` via `bunx expo install`.
- [x] Bersihkan `node_modules` root dari sisa pohon Expo lama agar `expo-doctor` tidak melaporkan duplikat.
- [x] Sesuaikan `vite.config.ts` dan `turbo.json`.
- [x] Jalankan seluruh gate dan catat hasil.

### Risiko dan Dependensi
Risiko: major bump `fumadocs-mdx` 15→16 dan `adapter-auto` 9→10 dapat mengubah API; migrasi SvelteKit tidak terlihat dari tipe saja. Mitigasi: build produksi dijalankan, bukan hanya typecheck. Dependensi: registry npm dapat diakses; `expo` SDK 58 menentukan versi native.

## 5. Progress Pengerjaan

### Sudah Dikerjakan
- [x] Analisis versi dan peer dependency seluruh paket.
- [x] Update `package.json` root, web, fumadocs, ui, mobile; regenerasi `bun.lock` root dan mobile.
- [x] Penyesuaian konfigurasi: `apps/fumadocs/vite.config.ts` (ekstensi `.ts`), `turbo.json` (`.output/**`).
- [x] Tambah dependency native peer `expo-router`: `expo-constants@~58.0.16`, `expo-linking@~58.0.17`, `react-native-safe-area-context@~5.11.1`.
- [x] Konsolidasi lockfile mobile ke Bun (hapus `package-lock.json`).
- [x] Bersihkan sisa pohon Expo lama di `node_modules` root.
- [x] Verifikasi: `bun run check-types` (5 task lulus), `bun run build` (web + fumadocs lulus), `tsc --noEmit` fumadocs (TS 7.0.2) lulus, `tsc --noEmit` mobile lulus, `expo install --check` = "Dependencies are up to date", `expo-doctor` = 20/20, `expo export --platform android` = 1210 modul, 2.6 MB `.hbc`, exit 0.
- [x] Bersihkan log sementara hasil verifikasi.

### Belum Dikerjakan
- [ ] Verifikasi build native `expo prebuild`/EAS dan bundling iOS — di luar scope (butuh toolchain native/kredensial).
- [ ] Reformat Biome massal (diagnostik lama di repo) — sengaja tidak disentuh agar diff upgrade tetap fokus.
- [ ] `frontend/edutren/` — tidak diupgrade (scaffold duplikat tanpa `node_modules`).
- [ ] `bunx biome check .` masih melaporkan diagnostik lama; belum diverifikasi ulang apakah ada aturan baru yang perlu diadopsi.

## 6. Riwayat Pengerjaan

### 2026-12-09T00:20:00+07:00
- Aktivitas: Inventaris `package.json` dan perbandingan versi terpasang vs registry `latest`.
- File atau Modul: `frontend/**/package.json`, registry npm.
- Hasil: Daftar delta versi dan 4 benturan kompatibilitas (TypeScript/kit, pin Expo, Babel 8, peer expo-router).
- Status: IN_PROGRESS

### 2026-12-09T00:27:00+07:00
- Aktivitas: Backup manifest + lock, update manifest, `bun install` root.
- File atau Modul: `frontend/package.json`, `apps/web`, `apps/fumadocs`, `packages/ui`, `frontend/bun.lock`, `_pkg_backup/`.
- Hasil: 400 paket terpasang (root); `package-lock.json` mobile dihapus.
- Status: IN_PROGRESS

### 2026-12-09T00:33:00+07:00
- Aktivitas: `bun install` mobile, `expo install --check`, penyesuaian pin react/react-native ke versi SDK, `bunx expo install` peer expo-router.
- File atau Modul: `apps/mobile/package.json`, `apps/mobile/bun.lock`.
- Hasil: 97 paket terpasang; `expo install --check` lulus setelah react/react-native dikembalikan ke 19.3.0/0.88.1.
- Status: IN_PROGRESS

### 2026-12-09T00:38:00+07:00
- Aktivitas: Bersihkan `node_modules` root dari pohon Expo lama; jalankan `expo-doctor`.
- File atau Modul: `frontend/node_modules`, `apps/mobile`.
- Hasil: Duplikat modul native hilang; `expo-doctor` 20/20 lulus.
- Status: IN_PROGRESS

### 2026-12-09T00:40:00+07:00
- Aktivitas: Sesuaikan `vite.config.ts` (ekstensi `.ts`) dan `turbo.json` (`outputs` + `.output/**`), lalu `bun run check-types` dan `bun run build`.
- File atau Modul: `apps/fumadocs/vite.config.ts`, `frontend/turbo.json`.
- Hasil: check-types 5/5 lulus; build web + fumadocs lulus; warning "no output files found" hilang.
- Status: IN_PROGRESS

### 2026-12-09T00:46:00+07:00
- Aktivitas: `tsc --noEmit` fumadocs (TS 7.0.2), `tsc --noEmit` mobile, dan `bunx expo export --platform android`.
- File atau Modul: `apps/fumadocs`, `apps/mobile`.
- Hasil: ketiganya lulus; bundel Android 1210 modul (2.6 MB `.hbc`).
- Status: IN_PROGRESS

### 2026-12-09T00:50:00+07:00
- Aktivitas: Bersihkan artefak verifikasi dan dokumentasikan hasil.
- File atau Modul: hapus `*.log` sementara dan `.expo-export-check`; `DESIGN.md`, `GLOSARIUM.md`, `GUIDELINE.md`, task ini.
- Hasil: Workspace bersih, dokumentasi lengkap, seluruh acceptance criteria terpenuhi.
- Status: COMPLETED