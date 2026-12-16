# Panduan Instalasi Lingkungan Pengembangan (Setup Guide) - Edutren

Dokumen ini memandu pengembang menyiapkan lingkungan kerja lokal Edutren untuk Backend Rust, Desktop Web Browser (SvelteKit), serta Aplikasi Mobile Android & iOS (React Native / Expo).

---

## 1. Prasyarat Perangkat Lunak

| Perkakas | Versi Minimum | Kegunaan |
| :--- | :--- | :--- |
| **Rust Toolchain (`rustup`, `cargo`)** | Rust 1.85+ (`edition = "2024"`) | Kompilasi backend modular `edutren-api` |
| **SQLx CLI (`sqlx-cli`)** | `0.8+` | Migrasi PostgreSQL & verifikasi query offline |
| **Bun** | `1.4.5+` | Package manager & task runner monorepo `frontend/` |
| **Node.js** | `>= 22.17.0` | Kompatibilitas Vite, SvelteKit, dan Metro Bundler Expo |
| **Docker & Docker Compose** | Docker Engine 26+ | Menjalankan PostgreSQL 17, Redis 7, dan MinIO lokal |
| **Android Studio SDK / Xcode** *(Khusus pengembang Mobile)* | Android API 34+ / Xcode 16+ (macOS) + `eas-cli` | Emulator Android, iOS Simulator, & pengujian *Custom Branding* Expo |

---

## 2. Menjalankan Layanan Pendukung Lokal

Nyalakan database PostgreSQL, Redis, dan penyimpanan objek MinIO melalui Docker Compose:
```powershell
docker compose -f infra/docker-compose.dev.yml up -d
```
- **PostgreSQL 17:** `localhost:5432` (`edutren_dev`)
- **Redis 7:** `localhost:6379`
- **MinIO:** API `localhost:9000` & Console `localhost:9001` (siapkan bucket `edutren-private` untuk SK/ijazah/nota `Expenses` dan `edutren-public` untuk gambar `Website`/`Blog`).

---

## 3. Penyiapan Backend Modular (`backend/`)

1. Salin berkas lingkungan dan jalankan migrasi skema:
   ```powershell
   cd backend
   Copy-Item .env.example .env
   sqlx database create
   sqlx migrate run
   ```
2. Jalankan server API:
   ```powershell
   cargo run
   ```
   Periksa dokumentasi interaktif OpenAPI seluruh modul di `http://localhost:8080/swagger-ui`.

---

## 4. Penyiapan Monorepo Frontend Web (`frontend/apps/web`)

1. Pasang seluruh dependensi workspace dari akar folder `frontend/`:
   ```powershell
   cd frontend
   bun install
   ```
   *(Otomatis membangkitkan tipe variabel lingkungan via `varlock codegen`).*
2. Jalankan antarmuka Desktop Web Browser (SvelteKit 5):
   ```powershell
   bun run dev:web
   ```
   Akses aplikasi web di `http://localhost:5173`.
3. Browser memakai path relatif `/api/v1` dan dev server meneruskannya ke API lewat rute `src/routes/api/[...path]`. Default tujuan `http://127.0.0.1:8080/api/v1`; bila port API berbeda, set `PUBLIC_API_BASE_URL_INTERNAL`.

---

## 5. Penyiapan Aplikasi Mobile Android & iOS (`frontend/apps/mobile`)

Aplikasi mobile dibangun dengan **React Native + Expo** di dalam monorepo `frontend/apps/mobile` dan berbagi klien API dengan aplikasi web.

1. Pastikan perangkat ponsel uji atau emulator berada pada jaringan lokal yang dapat menjangkau IP komputer host `edutren-api` (misal `http://192.168.1.10:8080/api/v1`).
2. Menjalankan mode pengembangan aplikasi resmi **Edutren Mobile**:
   ```powershell
   cd frontend/apps/mobile
   bunx expo start
   ```
   Tekan `a` untuk membuka di Android Emulator atau `i` untuk iOS Simulator (macOS).
3. **Menguji Mode *Custom Branding (White-Label)* secara Lokal:**
   Anda dapat menyimulasikan tampilan merek khusus Yayasan/Lembaga dengan menyetel variabel `BRAND_TENANT_SLUG` saat menjalankan Expo:
   ```powershell
   $env:BRAND_TENANT_SLUG="yayasan-al-hikmah"; bunx expo start --clear
   ```
   `app.config.ts` akan memuat palet warna, logo, dan pengunci tenant milik profil merek tersebut.

---

## 6. Perintah Pemeriksaan Kualitas Sebelum Commit

- **Backend (`backend/`):**
  ```powershell
  cargo fmt --check
  cargo clippy --all-targets -- -D warnings
  cargo test
  ```
- **Frontend Web & Mobile (`frontend/`):**
  ```powershell
  bun run check          # Biome format & lint di seluruh apps/* dan packages/*
  bun run check-types    # Pemeriksaan tipe SvelteKit, Expo Mobile, & shared packages
  bun run build          # Verifikasi build produksi web & docs
  ```
