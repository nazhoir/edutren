# Panduan Instalasi Lingkungan Pengembangan (Setup Guide) - Edutren

Dokumen ini memandu pengembang menyiapkan lingkungan kerja Edutren untuk backend Rust, web SvelteKit, dan aplikasi mobile Expo. Sistem operasi pengembangan yang didukung: **Linux Debian 13 / Ubuntu 24.04** (D-11). Windows tidak didukung.

Ada dua cara; pilih salah satu.

| Cara | Kapan | Toolchain di host |
|---|---|---|
| **A. Container (Podman rootless)** | cara yang dipakai host dev proyek; tanpa memasang Rust/Bun | tidak perlu |
| **B. Toolchain lokal** | mesin pengembang biasa | Rust ≥ 1.85, Bun, PostgreSQL 17 |

---

## 1. Cara A — Container (Podman rootless)

Prasyarat: Podman rootless dan Python 3.

1. **Basis data**: `infra/dev/db-podman.sh` menjalankan PostgreSQL 17 di container `edutren-db` (port host **5434**, volume `edutren_pgdata`, role `edutren_app`/`edutren_migrator`). Mode `--supervise` dipakai unit `edutren-db.service` agar bertahan reboot.
2. **Berkas env**: `infra/dev/env-write.sh` menulis `backend/.env` (dan `~/.config/edutren/base.env`, `module.env`) dari kredensial `~/.config/edutren/db.env`. Jangan menyunting berkas hasil itu manual; nilai sandi tidak dicetak.
3. **Rust**: semua perintah lewat container `localhost/edutren-rust:1.91`:
   ```bash
   infra/dev/rust.sh cargo build --workspace
   infra/dev/rust.sh env APP_MODE=migrate cargo run --quiet --bin edutren-server
   ```
4. **Gateway sebagai layanan**: `infra/dev/gateway-unit.sh install` memasang unit pengguna `edutren.service` (API di `127.0.0.1:8080`).
5. **Web**: `infra/dev/web.sh build` lalu `infra/dev/web.sh up` (unit `edutren-web.service` di `:3096`, `/api/*` diproksi ke `:8080`). Origin publik dibaca dari `~/.config/edutren/web.env`; nilai yang salah membuat login ditolak `403 CSRF_ORIGIN_MISMATCH`.
6. **Mengosongkan basis data dev**: `infra/dev/db-reset.sh` (perlu setelah `cargo test` menulis fixture yang mengunci `/setup`). Perintah ini menghapus data `edutren_dev`; minta konfirmasi pemilik sebelum menjalankannya.
7. **Basis data uji**: uji `backend/tests/tenant` memakai database `edutren_test`, bukan `edutren_dev`:
   ```bash
   infra/dev/db-test.sh          # membuat edutren_test (tambahkan --reset untuk mengulang)
   infra/dev/test.sh cargo test --workspace
   ```
   `dev-test.sh` menyetel `DATABASE_URL` ke `edutren_test` tanpa mengubah `backend/.env`. Alur lisensi
   dashboard Edutren diuji `backend/tests/tenant/tests/license_console_flow.rs` dengan server tiruan.
   `sqlx::migrate!` menanam migrasi saat kompilasi: setelah menambah migrasi, sentuh berkas uji agar binary uji dibangun ulang.

## 2. Cara B — Toolchain Lokal

`sudo infra/dev/bootstrap-linux.sh` memasang paket build, PostgreSQL lokal + database `edutren_dev` + dua role, rustup (stable), Bun, dan k6 (opsional), lalu menulis `backend/.env` berisi sandi acak.

```bash
cd backend
APP_MODE=migrate cargo run --quiet --bin edutren-server   # migrasi saja
cargo run --bin edutren-server                            # API di 127.0.0.1:8080

cd ../frontend
bun install
bun run dev:web                                           # http://localhost:5173
```

Browser memakai path relatif `/api/v1`; dev server meneruskannya ke API lewat `src/routes/api/[...path]` (bawaan `http://127.0.0.1:8080/api/v1`, ubah dengan `PUBLIC_API_BASE_URL_INTERNAL`). Dokumentasi OpenAPI interaktif ada di `http://127.0.0.1:8080/swagger-ui` (dimatikan di produksi).

Platform tidak memakai Redis. Penyimpanan objek (MinIO/S3) hanya diperlukan bila menguji penyimpanan berkas non-lokal.

---

## 3. Aplikasi Mobile Android & iOS (`frontend/apps/mobile`)

Aplikasi mobile standalone (bukan anggota workspace Bun; `bun install` di dalam foldernya).

1. Pastikan ponsel uji atau emulator dapat menjangkau alamat API host (mis. `http://192.168.1.10:8080/api/v1`).
2. Mode pengembangan aplikasi resmi:
   ```bash
   cd frontend/apps/mobile
   bun install
   bunx expo start
   ```
3. Menguji tampilan *Custom Branding (White-Label)*:
   ```bash
   BRAND_TENANT_SLUG=yayasan-al-hikmah bunx expo start --clear
   ```

---

## 4. Pemeriksaan Kualitas Sebelum Commit

Sesuai GUIDELINE §13 (Cara A: awali perintah Rust dengan `infra/dev/rust.sh`):

```bash
# backend/
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# frontend/
bun run check-types
bun run test
bun run build
```

Jangan menjalankan `bun run check`: Biome berjalan dengan `--write` dan menulis ulang berkas (AGENTS aturan keras 8).
