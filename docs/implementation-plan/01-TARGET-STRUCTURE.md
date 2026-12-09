# 01 — Struktur Folder: Aktual, Target, dan Urutan Perpindahan

Aturan utama: **struktur dipindah hanya oleh WP yang menyebutnya**, satu langkah per WP, dengan build hijau di setiap langkah. Tidak ada "rapikan semua folder" sekaligus.

## 1. Pohon Target

```
postren/
├── AGENTS.md                      pintu masuk AI agent (konteks + aturan sesi)
├── CLAUDE.md                      mengimpor AGENTS.md
├── DESIGN.md  GLOSARIUM.md  GUIDELINE.md  README.md
├── .gitignore                     [WP-0.1] .env, *.log, target/, node_modules/, dist/, tools/analysis/out/ …
├── backend/
│   ├── Cargo.toml                 workspace
│   ├── bins/
│   │   ├── postren-server/        gateway (control plane); main.rs hanya merakit router dan start
│   │   └── postren-agent/         [WP-4.2 BARU] helper root, API tetap lewat soket Unix
│   ├── crates/
│   │   ├── postren-core/
│   │   │   └── src/
│   │   │       ├── auth/  org/  apps/  domains/  registry.rs  middleware.rs  idempotency.rs  db.rs   (ada)
│   │   │       ├── permissions/   [WP-1.1] Permission, peta peran→izin, require_permission
│   │   │       ├── outbox/        [WP-2.1] worker outbox
│   │   │       ├── lifecycle/     [WP-3.4] operasi pasang/upgrade/copot, pratinjau
│   │   │       ├── scheduler/     [WP-3.5]
│   │   │       ├── notifications/ [WP-3.5]
│   │   │       ├── migrate/       [WP-5.2] runner migrasi per modul
│   │   │       ├── sharing/       [WP-7.1] Sharing Gateway
│   │   │       └── mobile/        [WP-9.1] bootstrap
│   │   ├── postren-shared/        AppError, ApiResponse, engine (ada); Page/KeysetQuery [WP-2.4]; masking [WP-2.4]
│   │   ├── postren-module-sdk/    [WP-3.1 BARU] tipe manifest, port/event, verifikasi identitas gateway, harness uji
│   │   ├── module-host/           biner sidecar per unit runtime (ada; disesuaikan WP-1.6, WP-4.2)
│   │   └── modules/mod-<id>/      struktur standar (02-ENGINEERING-STANDARDS §2) + module.json [WP-3.1]
│   │                              + migrations/ [WP-5.2]
│   ├── services/                  sidecar perangkat (ada)
│   ├── migrations/                migrasi INTI saja setelah WP-5.2 (sebelumnya: semua, tidak dipindah)
│   └── tests/                     [WP-1.1 BARU] crate uji integrasi: authz_matrix, cross_tenant, money_flows
├── frontend/
│   ├── apps/web/  apps/fumadocs/  apps/mobile/   (ada)
│   ├── packages/{api-client,schemas,i18n-terms,ui,config}  (ada)
│   └── postren/                   [WP-0.1] DIHAPUS setelah konfirmasi (sisa scaffold, bukan workspace)
├── packaging/                     [WP-4.3 BARU]
│   ├── debian/                    postren, postren-web, postren-mod-<id>
│   └── systemd/                   postren.service, postren-web.service, postren-agent.service,
│                                  postren-module@.service, postren-module@.socket
├── infra/                         compose (dev/SaaS), Dockerfile, loadtest; install.ps1 = dev/demo
├── tools/
│   ├── analysis/                  alat audit (ada): inventory, fkscan, gen_inventory_md, gen_drawio, check_plan
│   └── smoke/                     [WP-0.2 BARU] suite smoke yang dapat diulang
└── docs/
    ├── implementation-plan/       rencana ini
    ├── system-analysis/           audit, rancangan, TASKS.md, specs/
    ├── <UNIX>_<NAMA>.md           task file
    └── 01-business … 07-deployment, 00 REFERENCE   konteks produk
```

## 2. Perpindahan per WP

| WP | Perubahan struktur | Syarat aman |
|---|---|---|
| WP-0.1 | `.gitignore` root; hapus log/`taste.tar`/`dist/` dari repo; `frontend/postren/` dihapus **setelah konfirmasi pemilik** | cadangan sebelum hapus; `git init` |
| WP-0.2 | `tools/smoke/`; workflow CI diperluas | — |
| WP-1.1 | `postren-core/src/permissions/`; `backend/tests/` (crate anggota workspace) | tambahkan ke `members` di `backend/Cargo.toml` |
| WP-2.1 | `postren-core/src/outbox/` | — |
| WP-2.4 | `postren-shared`: `Page`, `KeysetQuery`, `mask` | — |
| WP-3.1 | `postren-module-sdk`; `module.json` di setiap `crates/modules/mod-*` | konstanta lama tetap sebagai fallback |
| WP-3.4/3.5 | `lifecycle/`, `scheduler/`, `notifications/` di `postren-core` | — |
| WP-4.2 | `bins/postren-agent/`; `packaging/systemd/` | unit lama `installer.rs` tetap sampai WP-4.3 |
| WP-4.3 | `packaging/debian/`; `installer.rs` menjadi pembungkus/ditinggalkan | pasang bersih di tiap distro |
| WP-5.2 | `crates/modules/*/migrations/`; `postren-core/src/migrate/` | migrasi lama **tidak dipindah fisik**; dicatat sebagai `legacy` di `core_module_migrations` |
| WP-5.3 | tabel dipindah ke skema `m_<modul>` (database, bukan folder) | `search_path` kompatibel |
| WP-6.2 | `crates/modules/mod-sso/` | — |
| WP-7.1/7.3 | `postren-core/src/sharing/`, `crates/modules/mod-federation/` | — |

## 3. Yang Tidak Boleh Dipindah

- Berkas migrasi yang sudah ada (`backend/migrations/*.sql`).
- Prefix API `/api/v1/<prefix>` yang sudah dipakai web/mobile, kecuali lewat deprecation dua versi (docs/05-development/git-workflow.md §4.3).
- `apps/mobile` ke dalam workspace Bun (sengaja standalone).
