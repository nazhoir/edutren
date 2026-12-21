# Alur Kerja Git dan Rilis (Git Workflow) - Edutren

Dokumen ini menjelaskan cara kerja Git yang berlaku di repositori saat ini (per 2026-12-19). Bagian yang belum ditegakkan
mesin ditandai **[TARGET]**. Aturan wajib untuk agen dan pengembang ada di [AGENTS.md](../../AGENTS.md) §5.

Keadaan repositori: cabang utama `main`. Satu remote `origin` sudah terdaftar, tetapi belum dipakai untuk rilis; rencana
remote dan CI penuh ada di F0.12 (menunggu pemilik).

---

## 1. Komit dan Push

- Komit lokal hanya dibuat bila diminta. Push hanya bila diminta (AGENTS §5.5).
- Di cabang `main`, buat cabang baru sebelum mengubah berkas.
- Jangan komit berkas rahasia (`.env`, `~/.config/edutren/*`, `.claude/settings.local.json`). `.gitignore` memuat
  `.env`; pemeriksaan rahasia otomatis di CI ada di F1.09 [TARGET].

## 2. Nama Cabang

Konvensi (tidak ditegakkan mesin):

- `feat/<area>-<ringkasan>`, `fix/<area>-<ringkasan>`, `refactor/<area>-<ringkasan>`, `docs/<ringkasan>`,
  `chore/<area>-<ringkasan>`.
- `<area>` memakai kode modul seperti di `ModuleCode::as_str()` (mis. `invoicing`, `time_off`) atau area repositori
  (`core`, `org`, `web`, `mobile`, `infra`, `ci`, `docs`).

## 3. Pesan Komit

Format yang disarankan: `<tipe>(<area>): <deskripsi singkat imperatif>`, dengan `<tipe>` dari Conventional Commits
(`feat`, `fix`, `refactor`, `docs`, `chore`, `test`). Riwayat yang ada memakai format ini.

Tidak ada `commitlint` atau hook komit di repositori [TARGET]. Pengecekan komit dilakukan saat review.

## 4. Migrasi Database

- Migrasi inti di `backend/migrations/` (`sqlx`). Migrasi yang sudah ada tidak boleh diedit (AGENTS §5.4). Migrasi baru
  memakai nomor berikutnya setelah yang terakhir (per 2026-12-21: `20261221000117_storage_email_version_demo.sql`).
- Migrasi modul memakai `core_module_migrations` (K-32) dan dibangkitkan dengan `tools/analysis/gen_module_migration.py`.
- Pemasangan dan penonaktifan modul mengubah `core_workspace_modules`. Copot modul hanya diizinkan bila modul belum
  punya data; modul berdata hanya dapat dinonaktifkan (K-67). Tidak ada `DROP TABLE` dari alur menu Apps.

## 5. Gerbang Sebelum Komit

Lihat [setup-guide.md](./setup-guide.md) §4 untuk perintah lengkap. Ringkasnya: `cargo fmt --check`, `cargo clippy -D
warnings`, `cargo test --workspace` (lewat `infra/dev-test.sh`), `bun run check-types`, dan `bun run test`. Jangan
menjalankan `bun run check` (menulis ulang berkas).

## 6. Rilis

### 6.1 Backend dan web

- CI (`.github/workflows/ci.yml`) berjalan pada `push` ke `main` dan pada setiap pull request. Isinya:
  - `cargo audit`;
  - gerbang alat audit: inventaris dan baseline otorisasi, pemindaian FK lintas modul, utang modularitas, lint scope,
    konsistensi rencana, manifes modul dan OpenAPI terhadap kode, kontrak event, laporan konformansi modul, uji alat
    modul, dan `gen_module_specs.py --check`;
  - berkas yang dibangkitkan harus sama dengan kode (`capabilities.ts`, `writable_columns.rs`);
  - backend: `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace`, dan smoke gateway;
  - web: `bun install --frozen-lockfile`, `check-types`, `test`, `build`, dan smoke test.
- Build image Docker (`edutren-api`, `edutren-web`) dan rilis bertanda versi (`vX.Y.Z`) **belum** ada di CI [TARGET] (F6.02).

### 6.2 Aplikasi mobile resmi

- Konfigurasi di `frontend/apps/mobile/app.config.ts` dan `eas.json`. `runtimeVersion` memakai kebijakan `appVersion`.
- Perubahan JavaScript tanpa perubahan modul native dikirim lewat pembaruan OTA `expo-updates` untuk runtime yang cocok.
- Perubahan SDK Expo atau kode native membutuhkan build baru untuk Google Play dan App Store.
- Aplikasi white-label dibangkitkan dengan `.github/workflows/whitelabel-mobile-factory.yml` (pemicu manual, slug tenant
  dan nama tampilan sebagai input).
- Kompatibilitas mundur `/api/v1` terhadap versi mobile yang lama belum punya aturan tertulis yang ditegakkan. Aturan
  yang diusulkan (dua versi minor mobile) [TARGET].

## 7. Batas Dokumen

Dokumen ini tidak mengatur percabangan rilis lintas remote, tidak mengatur tag, dan tidak mengatur proses approval
pull request. Ketiganya menunggu F0.12 dan F6.07.
