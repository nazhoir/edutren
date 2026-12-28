# Pipeline CI/CD & Otomasi White-Label Mobile - Edutren

Dokumen ini menjelaskan workflow **GitHub Actions** yang benar-benar ada di `.github/workflows/` (diperiksa 2026-12-19) dan rilis yang belum diotomatiskan. Repo saat ini belum punya remote; workflow berjalan setelah repo didorong ke GitHub.

---

## 1. Workflow yang Ada

| Berkas | Pemicu | Isi |
|---|---|---|
| `ci.yml` | `push` ke `main`, `pull_request` | gerbang kualitas (§2) |
| `whitelabel-mobile-factory.yml` | `workflow_dispatch` | build aplikasi *Custom Branding* per merek (§3) |
| `release.yml` | `push` ke `main`, tag `v*`, `pull_request` yang mengubah Dockerfile/perkakas rilis | image ghcr.io dan paket biner (§4) |

Paket `.deb` (F6.03) dan rilis aplikasi mobile resmi belum diotomatiskan; keduanya dikerjakan manual (`docs/07-deployment/deployment-guide.md`).

---

## 2. `ci.yml` (Gerbang Kualitas)

1. **`secret-scan`**: `gitleaks` atas seluruh riwayat git.
2. **`audit`**: `cargo audit` untuk dependensi Rust.
3. **`analysis`** (Python 3.12 + `jsonschema`, `cryptography`): inventaris endpoint dan baseline guard (`check_endpoint_guards.py`), `fkscan.py`, `db_lint.py`, `scope_lint.py`, `check_plan.py`, `validate_manifests.py`, manifest modul sama dengan kode (`gen_module_manifests.py --check`), OpenAPI modul (`gen_module_openapi.py --check`), katalog dan kontrak event, `check_module_conformance.py`, uji mandiri perkakas modul, spesifikasi modul (`gen_module_specs.py --check`), dan artefak UI bangkitan.
4. **`backend`** (layanan PostgreSQL 17 + pgvector): `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, lalu menjalankan migrasi lewat `cargo run --quiet --bin edutren-server`.
5. **`frontend`**: `bun install --frozen-lockfile`, `bun run check-types`, `bun run test` (uji konformansi UI), `bun run build`, dan uji asap web. `bun run check` **tidak** dipakai karena Biome menulis ulang berkas (AGENTS aturan keras 8).

Gerbang yang sama dijalankan lokal sesuai GUIDELINE §13; di host dev perintah Rust lewat `infra/dev/rust.sh`.

---

## 3. `whitelabel-mobile-factory.yml` (Pabrik *Custom Branding Mobile App*)

Dipicu `workflow_dispatch` saat Yayasan/Lembaga memesan atau memperbarui aplikasi bermerek sendiri (layanan tambahan aplikasi mobile yang berbayar, lihat `edutren-website/packages/data/pricing.json`):
1. Menerima input merek: `brand_slug`, `app_name`, `android_package`, `ios_bundle`, `primary_color`, `icon_url`, `splash_url`, `update_channel`, `publish_update`.
2. Menjalankan `BRAND_TENANT_SLUG=<slug> eas build --platform all --profile whitelabel` dan, bila diminta, mengirim artefak `.aab`/`.ipa` ke akun toko aplikasi pemesan.
3. Channel OTA per merek `brand-<slug>`; rollout, rollback, dan penandatanganan kode: `docs/07-deployment/mobile-ota-pipeline.md`.

Aplikasi mobile resmi (gratis) dibangun manual dengan `eas build` / `eas submit` (deployment-guide §3).

---

## 4. `release.yml` (Image Container dan Paket Biner)

Hanya berjalan untuk tag rilis `v*`. Pull request dan push ke `main` tidak membangun image maupun paket biner; perubahan kode tetap diperiksa `ci.yml`, termasuk sintaks skrip pemasang dan rilis (K-98).

Run manual (tab Actions > Release > Run workflow) adalah bangun percobaan: image tidak dikirim ke ghcr.io, dan paket biner hanya disimpan sebagai artefak workflow selama 14 hari. Pakai ini setelah mengubah `infra/Dockerfile.*` atau `tools/release/`, sebelum membuat tag.

1. **`images`** (matriks `api` dan `web`): Buildx membangun `infra/docker/Dockerfile.backend` dan `infra/docker/Dockerfile.web`, lalu mengirimnya ke `ghcr.io/<pemilik>/edutren-api` dan `ghcr.io/<pemilik>/edutren-web` dengan tag versi, `<mayor>.<minor>`, `sha-<commit>`, dan `latest` (`latest` tidak untuk versi prarilis). Digest dicetak di ringkasan job untuk ditandatangani offline (`tools/release/sign_image.sh`). Memakai `GITHUB_TOKEN` dengan izin `packages: write`; tidak ada rahasia tambahan.
2. **`binaries`** (x86_64 dan aarch64): `tools/release/package-binaries.sh <tag>` membangun inti mode sidecar, `edutren-agent`, `edutren-license`, biner modul, dan web adapter-node, lalu mengunggahnya beserta `SHA256SUMS` ke GitHub Release. `index.json` modul ditandatangani offline (`tools/release/sign_release.sh`).
