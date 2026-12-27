# 01 — Struktur Repositori: Aktual dan Perubahan yang Direncanakan

Aturan utama: **struktur hanya diubah oleh tugas yang menyebutnya**, satu langkah per tugas, dengan build hijau di setiap langkah. Tidak ada "rapikan semua folder" sekaligus. Bagian 1 menggambarkan isi repo yang **sudah ada** (diperiksa 2026-12-19); bagian 2 hanya memuat perubahan yang dijadwalkan tugas di `TASKS.md`.

## 1. Struktur Aktual (2026-12-19)

```
edutren-platform/
├── AGENTS.md  CLAUDE.md           pintu masuk sesi kerja (CLAUDE.md mengimpor AGENTS.md)
├── Makefile                       perintah harian; CI memanggil target yang sama (make check, make gen)
├── .gitattributes                 berkas hasil generator ditandai linguist-generated
├── DESIGN.md  GLOSARIUM.md  GUIDELINE.md  README.md
├── .github/workflows/             ci.yml (gerbang backend + web), release.yml (biner + image ghcr)
├── backend/                       Cargo workspace (edition 2024)
│   ├── bins/
│   │   ├── edutren-server/        gateway: perakitan router, installer.rs, seed, outbox, notifikasi
│   │   ├── edutren-agent/         agen root, soket Unix, 7 operasi tetap
│   │   └── edutren-license/       CLI verifikasi token lisensi
│   ├── crates/
│   │   ├── edutren-auth/          hash kata sandi Argon2id, TOTP, kunci tanda tangan OIDC
│   │   ├── edutren-licensing/     lisensi instalasi: PASETO v4, aturan, aktivasi, laporan harian, kunci tulis
│   │   ├── edutren-modhost/       katalog manifest modul (+ module_manifests.json), module_trust,
│   │   │                          artifact_trust, module_db, runner sidecar
│   │   ├── edutren-identity/      auth/, sso/, mfa, mobile (di atas inti)
│   │   ├── edutren-module-gateway/ module_host, module_artifacts, module_placement, apps/ (di atas inti)
│   │   ├── edutren-api/           router /api/v1, CoreApiDoc, module_openapi (+ module_openapi_paths.json)
│   │   ├── edutren-core/src/      org/ lifecycle/ migrate/ scheduler/ dan berkas tunggal:
│   │   │                          middleware, permissions, rbac, tenant, db, domains, binding, oidc_clients,
│   │   │                          service_accounts, sharing, archive, export, generic_crud, writable_columns,
│   │   │                          module_runtime, state, config,
│   │   │                          registry, outbox, notifications, numbering, license, readiness,
│   │   │                          people, portal_self, org_units, foundation_basic, settings, write_audit
│   │   ├── edutren-shared/src/    error, response, modules (ModuleCode, manifest), module_routes,
│   │   │                          module_resolver, applicability, bundles, roles, approval, audit, money,
│   │   │                          journal, numbering, pdf_qr, tabular, http_helpers
│   │   ├── module-host/           biner sidecar per layanan modul (src/bin/edutren-mod-*.rs, 36 biner + edutren-module-unit)
│   │   └── modules/mod-*/         38 crate modul (63 ModuleCode, 67 manifest termasuk 4 platform)
│   ├── services/                  layanan perangkat: pos-hardware-bridge, cbt-lan-node,
│   │                              neofeeder-bridge
│   ├── migrations/                migrasi inti sqlx (143 berkas, terakhir 20261221000117_storage_email_version_demo.sql)
│   └── tests/                     crate uji integrasi: authz/, tenant/ (butuh DB)
├── frontend/                      Bun workspace + Turborepo
│   ├── apps/web/                  SvelteKit 5 (adapter-node)
│   │   └── src/lib/               app/: shell/ (kerangka, navigasi, rute), data/ (layar dan input generik),
│   │                              settings/ (kartu pengaturan, penyiapan), portal/, screens/, panels/,
│   │                              plus gabungan registri (actions, customScreens, adapter, capabilities);
│   │                              shared/ (komponen, inti),
│   │                              modules/<kelompok>/ (education, finance, governance, higher, hr, operations,
│   │                              services, web, courses, evote): <kode>.ts konfigurasi layar per modul,
│   │                              views.ts daftar kelompok, actions.ts aksi tabel, screens/ panels/ layar khusus
│   └── packages/                  api-client (src/types.ts = tipe kabel, disalin ke edutren-mobile), schemas,
│                                  i18n-terms, ui, config
│   (aplikasi mobile Expo & workflow whitelabel-mobile-factory.yml berada di repo privat ../edutren-mobile)
├── infra/
│   ├── dev/                       khusus pengembangan: *.sh (db-podman, db-test, db-reset, rust, test, web,
│   │                              gateway-unit, env-write), bootstrap-linux.sh, Containerfile.rust,
│   │                              docker-compose.yml (PostgreSQL dev), cloudflared/ (tunnel dev)
│   ├── docker/                    Dockerfile.backend, Dockerfile.web (image ghcr.io)
│   ├── docker-compose.selfhosted.yml   jalur Docker resmi (Coolify/Dokploy/Compose); tetap di sini, lihat K-100 butir 3
│   ├── docker-compose.host-ports.yml  docker-compose.build.yml             override opsional VPS mandiri / build sumber
│   ├── systemd/                   edutren-agent.service, edutren-module@.service, install-systemd.sh
│   ├── postgres/                  init-rls-roles.sh (dev/Podman; self-hosted memakai layanan db-init), module-roles.sql,
│   │                              module-db-roles.sh
│   ├── loadtest/                  k6 dan benchmark runtime
│   ├── scripts/                   build-module-artifacts.sh
├── tools/
│   ├── analysis/                  fakta kode bersama (module_facts, inventory, fkscan) dan keluaran out/
│   ├── gen/                       generator gen_*.py (lihat 02-ENGINEERING-STANDARDS §8)
│   ├── check/                     gerbang check_*.py, *_lint.py, lang_gate.py beserta daftar beku *.json
│   ├── modules/  release/         paket modul dan rilis
└── docs/
    ├── implementation-plan/       rencana F0–F7 (README, 00–03, TASKS, PROGRESS, DECISIONS)
    ├── system-analysis/           analisis sistem, rancangan 08–11, specs/ (skema manifest)
    ├── modules/                   spesifikasi per modul
    ├── 00 REFERENCE/              rujukan kebutuhan pemilik
    ├── 01-business … 07-deployment/   dokumen produk dan teknis
    └── tasks/<UNIX>_<NAMA>.md     task file
```

Catatan realisasi yang sering ditanyakan:

| Hal | Kondisi |
|---|---|
| SDK modul terpisah (`edutren-module-sdk`) | tidak ada; port berupa fungsi `pub` di crate pemilik dan `people::*` di inti |
| Manifest modul | `<kode>.module.json` di tiap crate, dibangkitkan `tools/gen/gen_module_manifests.py` |
| SSO | penyedia OIDC di `edutren-identity/src/sso/` (crate platform, bukan crate modul) (K-35) |
| Unit systemd | di `infra/systemd/`; unit gateway dan web ditulis `installer.rs` |
| Paket `.deb` | belum ada (F6.03) |
| Migrasi modul | tidak dipindah fisik; migrasi inti lama dicatat `legacy` di `core_module_migrations` (K-32) |
| Skema per modul | tabel modul di skema `m_<modul>` (D-09); ini perubahan database, bukan folder |

## 2. Perubahan Struktur yang Direncanakan

| Tugas | Perubahan | Syarat aman |
|---|---|---|
| F0.12 | repositori remote; CI berjalan di setiap push | tidak mendorong rahasia (`.gitignore` sudah menolak `.env`) |
| F1.09 | langkah CI audit dependensi, pemindaian rahasia, SBOM | — |
| F2.03, F2.04 | ekspor/impor arsip lembaga (kode di `edutren-core/src/archive.rs` atau modul baru di `edutren-core/src/`) | format arsip berversi (K-33) |
| F3.05 | role DB per modul dipakai sidecar (`infra/postgres/module-roles.sql`) | gateway tetap jalan saat role belum dibuat |
| F3.07 | pemasang node modul (subperintah biner atau skrip di `infra/`) | node lama tetap dilayani |
| F6.01 | `installer.rs` mendapat `upgrade`, `rollback`, `uninstall` | uji pasang bersih di Ubuntu 24.04 dan Debian 13 |
| F6.02 | image node modul dan sidecar; compose produksi menggantikan `docker-compose.selfhosted.yml` bila perlu | image lama tetap dapat dijalankan sampai rilis berikutnya |
| F6.03 | folder `packaging/debian/` (paket `edutren`, `edutren-web`, `edutren-mod-<id>`) | paket dibangun di CI, ditandatangani |
| F7.01 | workflow CI dipecah per gerbang; artefak rilis | gerbang lama tetap sampai pengganti hijau |
| F7.03 | `CHANGELOG.md` di akar repo | — |

Tugas lain tidak mengubah struktur folder. Bila sebuah tugas ternyata membutuhkan folder atau crate baru, perbarui tabel ini dalam pekerjaan yang sama.

## 3. Yang Tidak Boleh Dipindah

- Berkas pemasangan yang dirujuk dari luar repo: `infra/docker-compose*.yml`, `infra/coolify/docker-compose.yml`, `infra/Dockerfile.*`, `infra/install/*.sh` (panel Dokploy/Coolify dan salinan `/opt/edutren/infra/` di server menunjuk path ini), dan `docs/modules/catalog.json` (dibaca situs lewat raw URL). Lihat K-100.

- Berkas migrasi yang sudah ada (`backend/migrations/*.sql`).
- Prefix API `/api/v1/<prefix>` yang sudah dipakai web/mobile, kecuali lewat deprecation dua versi (`docs/05-development/git-workflow.md`).
- `frontend/apps/mobile` ke dalam workspace Bun (sengaja standalone).
- URL `/verify` dan `/verify/[id]` (tercetak di QR dokumen, K-48).
