# AGENTS.md — Pintu Masuk Sesi Kerja

Baca berkas ini lebih dulu di setiap sesi. Isinya ringkas; rincian ada di berkas yang dirujuk.

## 1. Apa Ini

**Edutren**: platform ERP modular untuk yayasan dan lembaga pendidikan (formal, pesantren/diniyah, non-formal/kursus, perguruan tinggi). Model produk mengikat: **K-67** di `docs/implementation-plan/DECISIONS.md`:
- Bebas dipakai; **semua modul gratis**, aplikasi mobile resmi gratis. Self-hosted gratis selamanya; yang berbayar adalah layanan Edutren managed (dikelola tim Edutren) dan layanan tambahan aplikasi mobile (UI kustom, publikasi di akun Play Store lembaga). Harga resmi: `edutren-website/packages/data/pricing.json`. Token lisensi **gratis** dari dashboard Edutren (`dash.edutren.com`) tetap wajib saat membuat Yayasan/Lembaga.
- **Satu instalasi = satu ruang kerja**: satu Yayasan (lembaga di bawahnya tanpa batas) **atau** satu lembaga mandiri. Pada instalasi Yayasan seluruh data terikat ke Yayasan; lembaga yang keluar memakai ekspor arsip + instalasi mandiri baru.
- Dipasang lewat **biner** (systemd) atau **image Docker**; modul tertentu dapat dijalankan di server lain; satu domain untuk semua atau domain/subdomain per modul (mis. `cbt.domain.example`).
- Modul dapat dipasang/dicopot bebas selama belum punya data; modul berdata hanya dapat dinonaktifkan.
- Satu pengguna, satu akun, banyak peran (K-58).
- Semua UI dan teks untuk pengguna berbahasa **Indonesia**; URL, identifier kode, dan kode galat berbahasa **Inggris** (K-52).

| Bagian | Teknologi | Lokasi |
|---|---|---|
| Backend | Rust (edition 2024), Axum 0.8, sqlx 0.8 (query runtime, tanpa makro `query!`), PostgreSQL 17 | `backend/` — gateway `bins/edutren-server`, inti `crates/edutren-core`, bersama `crates/edutren-shared`, 39 crate `crates/modules/mod-*` (64 `ModuleCode`, 68 manifest termasuk 4 platform), sidecar `crates/module-host` (36 biner `edutren-mod-*` + `edutren-module-unit`), agen `bins/edutren-agent`, 4 `services/` |
| Web | SvelteKit 5, Bun, Turborepo | `frontend/apps/web`, paket `frontend/packages/*` |
| Docs | Fumadocs (TanStack Start, repo terpisah) | `../edutren-docs` |
| Mobile | Expo (repo terpisah, privat) | `../edutren-mobile` |
| Lisensi, situs, dashboard | `edutren-website` (repo terpisah, `tanisya-labs/edutren-website`): penerbit token, harga, daftar modul | `../edutren-website` |
| Target produksi | **Linux Ubuntu/Debian saja** (systemd) | — |

## 2. Status Saat Ini (2026-12-21)

Status tugas **hanya** di `docs/implementation-plan/PROGRESS.md`; ringkasan di bawah dapat tertinggal.

- Rencana: 8 fase (F0–F7), 79 tugas (28 `DONE`) menuju rilis 1.0 siap produksi (`python3 tools/analysis/check_plan.py`). Rencana lama (M0–M12, WP/T-xxx) dihapus pada 2026-12-19 dan **tidak dipakai lagi**.
- **Fase aktif**: F1 (keamanan). F0 selesai kecuali F0.07/F0.09/F0.10 (SEBAGIAN) dan F0.12 (ditunda pemilik); F1.01–F1.08, F1.10, F1.11 DONE; F1.09 SEBAGIAN (hanya eksekusi CI, menunggu F0.12); berikutnya F2.
- Pembersihan K-67: `docs/1797687566_PEMBERSIHAN_K67_DAN_RENCANA_PRODUKSI.md`.

Fakta teknis yang sering dibutuhkan:
- **Data pribadi** (F1.06): masker bersama `edutren-shared/src/pii.rs`; berkas privat `edutren-core/src/files.rs` (`EDUTREN_PRIVATE_STORAGE_DIR`, tautan ≤ 10 menit); retensi job `core.data_retention`; kebijakan `docs/07-deployment/kebijakan-data-pribadi.md`; gerbang `tools/analysis/pii_log_lint.py`.
- **Keamanan keluar/rantai pasok** (F1.09–F1.11): URL isian tenant wajib lewat `edutren-core/src/outbound.rs` (SSRF; host internal hanya `EDUTREN_OUTBOUND_ALLOW_HOSTS`); `cargo deny check` (`backend/deny.toml`), `infra/dev-web.sh audit`, SBOM `tools/release/sbom.sh`; sidik jari hanya hash ID perangkat (K-68).
- **Otorisasi**: 304 endpoint tulis dan 260 endpoint baca terautentikasi, semuanya ber-guard (`tools/analysis/check_endpoint_guards.py` menolak tulis tanpa guard/audit). `GET /api/v1/audit-logs` untuk ADMIN.
- **Tenant/RLS** (D-09): `edutren_app` non-owner + `FORCE`; konteks tenant per koneksi dari token; hutang scope 0 (`scope_debt.json`, 250 tabel ber-scope, 0 temuan).
- **Skema**: 240 tabel modul (`module_facts.json`) dan 51 skema `m_<modul>` (+ `public` = 52 entri di `MODULE_SCHEMAS` pada `edutren-core/src/db.rs`). Total 143 berkas migrasi di `backend/migrations/`; terakhir `20261221000117_storage_email_version_demo.sql`.
- **Bridge layanan & versi**: `storage_bridge.rs` (local / S3 / bridge R2), `email_bridge.rs` (SMTP / bridge SES + demo sandbox via `EDUTREN_DEMO_SANDBOX_SECRET`), dan `system_version.rs`.
- **Organisasi** (K-67): satu instalasi = satu Yayasan atau satu lembaga mandiri (`WORKSPACE_CREATION_LOCK` di `org/mod.rs`); `governance_mode` hanya `MANAGED` (di bawah Yayasan) atau `STANDALONE`. Tidak ada federasi, tautan yayasan–lembaga, atau entitlement berbayar.
- **Mobile** (D-08): aplikasi resmi gratis tanpa gerbang; aplikasi white-label wajib cocok `core_mobile_brand_configs.brand_slug` (`BRAND_TENANT_MISMATCH`, `middleware.rs::load_brand_slug`). Merek hanya datang dari lisensi (K-74, `branding.rs`); jangan menambah pengaturan merek di instalasi.
- **Runtime modul** (K-31, K-43): driver `EMBEDDED`/`PROCESS`/`CONTAINER`/`REMOTE` dari `core_module_placements`; rute/guard/layanan dari manifest `runtime.*` + `core_module_ports`; paket `.pmod` bertanda tangan Ed25519 dipasang/dicopot superadmin tanpa restart (`EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY` wajib). `edutren-agent` (soket Unix, 7 operasi tetap) dipakai bila `EDUTREN_AGENT_SOCKET` diisi.
- **Migrasi modul** (K-32): `core_module_migrations` + runner `edutren-core/src/migrate`; generator `tools/analysis/gen_module_migration.py`.
- **Domain** (K-34): `core_domain_bindings` (WORKSPACE/GROUP/MODULE), resolver Host, `HOST_CONTEXT_MISMATCH`, verifikasi TXT/CNAME, on-demand TLS.
- **Identitas** (K-35, K-36): IdP OIDC di inti `edutren-core/src/sso.rs`, IdP eksternal Google/Microsoft, akun layanan `pk_`, MFA TOTP. Rahasia provider hanya di env `EDUTREN_SSO_*`.
- **Arsip** (K-33): `edutren-core/src/archive.rs` + `/api/v1/apps/{code}/archive|purge|import`.
- **Lisensi** (K-46, K-47): token PASETO `v4.public` dari dashboard Edutren diverifikasi luring (`EDUTREN_LICENSE_PUBLIC_KEY`, `license_console.rs`), diaktifkan lewat `activate_url`, lalu melapor harian lewat heartbeat di samping URL itu; `activate_url` ada di bagian `[license]` berkas `/etc/edutren/edutren.toml` (`edutren-core/src/config_file.rs`), dengan env `EDUTREN_LICENSE_ACTIVATE_URL` tetap menang bila diisi. Kontrak: `edutren-website/docs/LICENSE-API.md`. Alur aktivasi diuji `backend/tests/tenant/tests/license_console_flow.rs`.
- **Uji DB**: `backend/tests/tenant` butuh `edutren-db` hidup (`infra/dev-db-podman.sh`); jalankan lewat `infra/dev-rust.sh`. `sqlx::migrate!` menanam isi migrasi saat kompilasi: setelah menambah migrasi, sentuh berkas uji agar binary uji di-rebuild (kalau tidak: `VersionMissing`). Uji DB tenant memakai database `edutren_test` (siapkan `infra/dev-db-test.sh`, jalankan lewat `infra/dev-test.sh <perintah>`), bukan `edutren_dev`. `cargo test --workspace` hijau (545 uji) pada F2.04; suite tenant peran produksi 145 uji. Untuk menguji dengan peran seperti produksi: `infra/dev-db-test.sh --reset --prod-roles`, lalu `DATABASE_URL`=`edutren_app` dan `EDUTREN_TEST_MIGRATE_URL`=`edutren_migrator`. **Setelah menambah migrasi, jalankan dulu mode peran produksi** agar migrasi baru diterapkan `edutren_migrator`; bila diterapkan superuser lewat `infra/dev-test.sh`, tabel baru dimiliki `edutren` dan `edutren_app` mendapat `permission denied`. Bila muncul galat link (`rust-lld`, object berisi byte acak), bersihkan `infra/dev-rust.sh cargo clean --profile dev` dan build ulang dengan `-j 1` sebelum menyimpulkan masalah perangkat keras.
- Rahasia di `backend/.env`/`infra/.env`; remote `origin` di `https://github.com/nazhoir/edutren.git`. Runbook backup/restore + rotasi rahasia: `docs/07-deployment/backup-restore-runbook.md`.

## 3. Urutan Baca

1. `docs/implementation-plan/PROGRESS.md` — tugas aktif dan berikutnya.
2. `docs/implementation-plan/03-AGENT-WORKFLOW.md` — protokol sesi (wajib diikuti).
3. Blok tugas `F<fase>.<nomor>` di `docs/implementation-plan/TASKS.md` dan fasenya di `00-MASTER-PLAN.md`.
4. `GUIDELINE.md` (aturan) + `docs/implementation-plan/02-ENGINEERING-STANDARDS.md` (templat) bagian yang relevan.
5. `docs/implementation-plan/01-TARGET-STRUCTURE.md` bila menambah/memindah folder atau crate.
6. `docs/implementation-plan/DECISIONS.md` untuk keputusan yang disebut tugas (`K-xx`, `D-xx`).

## 4. Sumber Kebenaran

**Kode** > `DECISIONS.md` > `GUIDELINE.md` + `02-ENGINEERING-STANDARDS.md` > rencana `docs/implementation-plan/` > `docs/system-analysis/` > dokumen produk (`docs/01-…07-`, `00 REFERENCE`, `docs/modules`). Dokumen produk sedang ditulis ulang dari kode (F0.04–F0.10); bila bertentangan, verifikasi ke kode dan perbaiki dokumennya.

## 5. Aturan Keras

1. Kerjakan tugas di PROGRESS sesuai urutan fase dan dependensi, atau permintaan eksplisit pemilik; setiap pekerjaan punya task file `docs/<UNIX>_<NAMA>.md` (templat `03-AGENT-WORKFLOW.md` §7) dan baris Log Sesi di PROGRESS.
2. Setiap endpoint tulis: periksa izin, scope dari token (bukan body), transaksi tenant, audit (GUIDELINE §5).
3. Jangan mencetak nilai rahasia (`.env`, kredensial); sebut nama key saja.
4. Jangan mengedit migrasi yang sudah ada; migrasi baru memakai nomor berikutnya setelah yang terakhir di `backend/migrations/` (per 2026-12-21 terakhir `20261221000117_storage_email_version_demo.sql`).
5. Jangan commit/push kecuali diminta; jangan hapus berkas di luar lingkup tugas tanpa konfirmasi.
6. Jangan menulis "sudah diuji" tanpa menjalankan gate (GUIDELINE §13); catat perintah + hasil.
7. Jangan memperbaiki pelanggaran lain sambil lalu (GUIDELINE §15) — catat dan biarkan untuk tugasnya.
8. Gunakan `bun run check-types`, bukan `bun run check` (Biome menulis ulang berkas).
9. Akhiri setiap sesi dengan memperbarui task file, PROGRESS.md, dan (bila ada) DECISIONS.md.

## 6. Perintah Penting

Host dev tidak punya toolchain Rust/Bun: jalankan perintah backend lewat `infra/dev-rust.sh <perintah>` dan web lewat `infra/dev-web.sh check|build|up`. Di mesin dengan toolchain, perintah yang sama dijalankan langsung.

```
# backend (dari akar repo, lewat container)
infra/dev-rust.sh cargo fmt --all -- --check
infra/dev-rust.sh cargo clippy --workspace --all-targets -- -D warnings
infra/dev-rust.sh cargo test --workspace
infra/dev-rust.sh env APP_MODE=migrate cargo run --quiet --bin edutren-server

# frontend (dari frontend/ di mesin dengan Bun)
bun install && bun run check-types && bun run test && bun run build
# host dev tanpa Bun (dari akar repo)
infra/dev-web.sh check               # check-types + test
infra/dev-web.sh build && infra/dev-web.sh up

# audit & rencana (dari akar repo)
python3 tools/analysis/inventory.py
python3 tools/analysis/fkscan.py
python3 tools/analysis/check_plan.py          # wajib setelah mengubah docs/implementation-plan/
python3 tools/analysis/check_endpoint_guards.py
python3 tools/analysis/scope_lint.py
python3 tools/analysis/db_lint.py
python3 docs/system-analysis/specs/validate_manifests.py   # butuh paket jsonschema
# PERINGATAN: tools/analysis/gen_inventory_md.py tidak membaca argumen dan langsung menulis ulang docs/system-analysis/07-endpoint-inventory.md
```

Lingkungan dev: Debian 13 (trixie), Podman rootless. PostgreSQL 17 di container `edutren-db` port host 5434 (`infra/dev-db-podman.sh`, unit pengguna `edutren-db.service` untuk bertahan reboot); Rust (build/uji/benchmark) di container `localhost/edutren-rust:1.91` lewat `infra/dev-rust.sh` — tanpa toolchain di host. Artefak build ada di volume Podman `edutren_target` (`~/.local/share/containers/storage/volumes/edutren_target/_data/`), **bukan** `backend/target/`; biner gateway dev dipasang dari sana ke `~/.local/share/edutren/bin/edutren-server` (simpan yang lama sebagai `.prev`) lalu `infra/dev-gateway-unit.sh restart`. Basis data dev dapat dikosongkan dan dimigrasi ulang lewat `infra/dev-db-reset.sh` (perlu setelah `cargo test` menulis fixture tenant yang mengunci `/setup`; tanya pemilik dulu karena menghapus data dev). Sandi basis data hanya ada di `~/.config/edutren/db.env` (0600) dan disalin oleh `infra/dev-env-write.sh` ke `backend/.env`, `~/.config/edutren/base.env`, dan `module.env` — jangan menyunting tiga berkas itu terpisah. Gateway dijalankan unit `edutren.service` yang ditulis `infra/dev-gateway-unit.sh` (`install|restart|status`, `Restart=always`, `After=edutren-db.service`); container DB memakai mode `infra/dev-db-podman.sh --supervise` (`Type=simple`, `Restart=always`) supaya berhenti sendiri tidak lagi mematikan API. Web SvelteKit dibangun dan dijalankan tanpa Bun/Node host lewat `infra/dev-web.sh` (`build|up|down|status`, unit `edutren-web.service` di :3096, `/api/*` diproksi ke :8080); `up` membaca `~/.config/edutren/web.env` (ORIGIN publik — nilai salah membuat login ditolak `403 CSRF_ORIGIN_MISMATCH`). Akses publik: `infra/cloudflared/setup-linux.sh` (tunnel `edutren`, unit `edutren-tunnel.service` di scope pengguna) → `https://edutren.raporta.web.id`; token API dibaca dari `~/.config/edutren/cloudflare-token` (jangan dicetak). **Host dev**: memori sempat tidak stabil pada 2026-12-17; pemilik menyatakan stabil pada 2026-12-17T20:35. Bila muncul rustc ICE, unduhan korup, atau SIGSEGV acak, hentikan dan laporkan sebelum mempercayai hasil uji. Bahasa dokumen dan pesan pengguna: Indonesia; identifier kode: Inggris.
