# Pipeline CI/CD & Otomasi White-Label Mobile - Edutren

Dokumen ini mendefinisikan alur kerja otomatis **GitHub Actions** untuk pengujian terpadu lintas modul, pembuatan image Docker backend & web, serta pipeline kompilasi massal aplikasi **Android & iOS** (resmi maupun *Custom Branding*).

---

## 1. Diagram Pipeline CI/CD Terpadu

```mermaid
flowchart TB
    Commit["Push / Pull Request"] --> LintTest["Workflow 1: CI Verification\n(Rust SQLx + Clippy, SvelteKit Check, Expo Typecheck)"]
    
    LintTest -- "Merge ke main / Tag v*" --> WebDocker["Workflow 2: Server & Web Release\n(Multi-Arch Docker Build -> GHCR -> Rolling Deploy)"]
    LintTest -- "Rilis Mobile" --> MobOfficial["Workflow 3: Official Mobile Release\n(EAS Build & Submit / EAS Update OTA)"]
    
    TriggerWL["Webhook / Dispatch Admin:\nOrder Custom Branding Baru"] --> MobWL["Workflow 4: White-Label Factory\n(Matrix EAS Build per BRAND_TENANT_SLUG -> Play Store & App Store)"]
```

---

## 2. Empat Workflow Otomasi GitHub Actions

### Workflow 1: `ci.yml` (Gerbang Kualitas Setiap PR)
1. **Contract Sync Check:** Memastikan skema OpenAPI yang diekspor `edutren-api` sinkron dengan kode klien di `frontend/packages/api-client`.
2. **Backend Rust CI:** `cargo fmt --check`, `cargo clippy -- -D warnings`, `sqlx migrate run`, dan `cargo test` (unit test modul + integrasi RLS PostgreSQL & Redis).
3. **Frontend Monorepo CI:** `bun install --frozen-lockfile`, `bun run check` (Biome di `apps/web`, `apps/mobile`, `apps/fumadocs`, dan `packages/*`), `bun run check-types`, serta `npx expo-doctor` untuk memvalidasi kesehatan dependensi React Native.

### Workflow 2: `release-server.yml` (Deploy Backend & Desktop Web)
- Membangun image `edutren-api` (menggunakan `cargo-chef` multi-stage, hasil akhir < 90 MB) dan `edutren-web` (SvelteKit SSR) untuk arsitektur `linux/amd64` dan `linux/arm64`.
- Menjalankan pemindaian keamanan image dengan **Trivy**, menjalankan migrasi skema *forward-compatible*, dan melakukan *rolling update* berpandu `/health/ready`.

### Workflow 3: `release-mobile-official.yml` (Aplikasi Resmi Berbayar)
- Jika hanya kode TypeScript/JS pada `apps/mobile` yang berubah (sidik jari native `@expo/fingerprint` tidak berubah): menjalankan **EAS Update** untuk mengirim pembaruan instan (*Over-the-Air*).
- Jika terdapat penambahan pustaka native baru: menjalankan **EAS Build** & **EAS Submit** ke jalur pengujian internal (*TestFlight* & *Google Play Internal Track*) sebelum dipromosikan ke produksi.

### Workflow 4: `whitelabel-mobile-factory.yml` (Pabrik *Custom Branding Mobile App*)
Workflow otomatis yang dipicu melalui `workflow_dispatch` atau API internal saat sebuah Yayasan/Lembaga membeli atau memperbarui add-on *Custom Branding*:
1. Menerima input `brand_tenant_slug` (atau daftar seluruh tenant *white-label* aktif saat rilis versi mayor).
2. Mengunduh dan memvalidasi dimensi ikon, *splash screen*, serta sertifikat *signing* (Android Keystore & Apple Provisioning Profile yang disimpan terenkripsi di EAS Credentials).
3. Mengeksekusi matriks `BRAND_TENANT_SLUG=<slug> eas build --platform all --profile whitelabel` dan mengirimkan artefak `.aab`/`.ipa` ke akun toko aplikasi yang ditentukan.
