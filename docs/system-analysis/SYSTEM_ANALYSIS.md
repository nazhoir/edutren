# Edutren — System Analysis (Index Utama)

Dokumen ini adalah titik masuk analisis sistem Edutren berdasarkan **kondisi kode aktual** di repository, diverifikasi ulang pada 2026-12-19 (analisis awal 2026-12-09). Analisis dilakukan dengan membaca source code, migrasi, konfigurasi, dan dokumen root. **Build, test, dan runtime tidak dijalankan**; setiap status di bawah berasal dari pembacaan kode, bukan dari uji perilaku.

## Daftar Berkas

| No | Berkas | Isi |
|---|---|---|
| 0 | `SYSTEM_ANALYSIS.md` (ini) | Executive summary, overview, stack, arsitektur, inventaris modul, indeks |
| 1 | [01-module-catalog.md](./01-module-catalog.md) | Per modul: overview, menu, halaman, form, aksi, status |
| 2 | [02-business-workflow.md](./02-business-workflow.md) | Proses bisnis end-to-end, status transition, exception |
| 3 | [03-data-model.md](./03-data-model.md) | Tabel, relasi, tenancy, data master vs transaksi, duplikasi |
| 4 | [04-roles-permissions-api.md](./04-roles-permissions-api.md) | Role & permission matrix, API dan integrasi |
| 5 | [05-gap-and-recommendations.md](./05-gap-and-recommendations.md) | Gap analysis, issue, rekomendasi, prioritas, klarifikasi |
| 6 | [06-business-rule-conformance.md](./06-business-rule-conformance.md) | Kesesuaian 45 aturan bisnis (BR) terhadap kode |
| 7 | [07-endpoint-inventory.md](./07-endpoint-inventory.md) | Inventaris pasangan endpoint-method (dihasilkan dari kode; 416 pada 2026-12-19) |
| 8 | [08-modular-platform-blueprint.md](./08-modular-platform-blueprint.md) | Blueprint platform modul: pasang/copot, jenis lembaga, dependensi, grup, domain, SSO, berbagi data yayasan, mobile dinamis |
| 9 | [09-module-manifest-spec.md](./09-module-manifest-spec.md) | Standar format modul (manifest, paket, konvensi) + [specs/](./specs/) skema dan contoh tervalidasi |
| 10 | [10-database-modularity-plan.md](./10-database-modularity-plan.md) | Rencana database agar modul dapat dilepas-pasang (45 FK lintas modul, kernel orang, skema per modul, migrasi bertahap) |
| 11 | [11-module-runtime-analysis.md](./11-module-runtime-analysis.md) | Analisis runtime modul: biner vs container vs orkestrator, rekomendasi Runner, tingkat kepercayaan, keamanan sidecar |
| T | [TASKS.md](../implementation-plan/TASKS.md) | Daftar tugas perbaikan dan pengembangan dengan kriteria penerimaan |
| W | `SYSTEM_WORKFLOW.drawio` | Dihapus 2026-12-19 bersama rencana lama; isinya tidak lagi berlaku. Sumber diagram terkini: `04-architecture/system-architecture.md` |

Konvensi status yang dipakai di seluruh dokumen:

- **Existing**: backend endpoint + konfigurasi UI web (`/modules/[code]`) tersedia.
- **Partial**: backend endpoint tersedia, tetapi UI web belum ada atau logika belum lengkap.
- **Missing**: belum ada di kode.
- **Issue**: ada di kode tetapi bermasalah (inkonsistensi, risiko, bug potensial).
- **Perlu Klarifikasi**: tidak dapat diverifikasi dari kode yang dibaca.

Pemisahan jenis informasi: **[F]** = fakta dari kode (ada path/baris), **[A]** = asumsi, **[R]** = rekomendasi.

---

## 1. Executive Summary

Edutren adalah **modular monolith** berbasis Rust (Axum 0.8 + sqlx 0.8 + PostgreSQL 17), dengan web SvelteKit 5,
aplikasi mobile Expo, dan dokumentasi Fumadocs di repo terpisah. Satu instalasi melayani satu ruang kerja (K-67):
satu Yayasan beserta lembaga di bawahnya, atau satu lembaga mandiri.

Dokumen ini diverifikasi ulang pada 2026-12-19. Angka di bawah diambil dari alat audit dan basis data dev, bukan
dari ingatan. Analisis per 2026-12-09 telah dikoreksi: sebagian temuannya sudah ditutup, dan sebagian lain
diganti oleh temuan baru.

### Kondisi aktual (terverifikasi)

1. **Otorisasi tulis [F]**: 221 endpoint tulis ber-guard izin dan teraudit (`check_endpoint_guards.py`, baseline 221).
   Endpoint baca terautentikasi: 189, semuanya ber-guard. Empat endpoint tulis masih menerima token tanpa
   pembatasan scope: `/invoicing/{id}/gateway-charge`, `/invoicing/parent-invoices`,
   `/invoicing/parent-invoices/{id}/pay`, dan `/letters/` (F1.02).
2. **Isolasi tenant [F]**: 211 dari 211 tabel modul memakai `FORCE ROW LEVEL SECURITY`; 30 dari 66 tabel inti
   juga. Peran `edutren_app` tanpa `BYPASSRLS`. Peran `edutren` yang dipakai URL dev dan uji **memiliki**
   `BYPASSRLS`, sehingga uji tenant biasa tidak menegakkan RLS (dicatat di
   [database-design.md](../04-architecture/database-design.md)). Hutang baca tanpa predikat tenant: 112 temuan
   (`scope_debt.json`, F1.03). Empat tabel ber-scope tanpa RLS (F1.04).
3. **Cakupan modul [F]**: 36 kode modul (`ModuleCode`), 35 crate `mod-*`, 36 skema `m_<modul>` dengan 211 tabel.
   Indeks OpenAPI modul: 286 path (`module_openapi_paths.json`). Inventaris: 416 pasangan metode-path termasuk
   endpoint inti dan publik (`inventory.py`).
4. **Keterkaitan antar-modul [F]**: 373 FK total; 91 ke tabel inti; 85 FK lintas modul (`fkscan.py`). Pemisahan
   keterkaitan lintas modul adalah tugas F3.01. Lint modularitas tidak menemukan pelanggaran baru (`db_lint.py`).
5. **Penyimpanan berkas [F]**: belum ada penyimpanan berkas terpusat di backend. `file_key` di
   `core_person_documents` dan `repo_item_files` hanya kunci teks; `mod_sign_documents.pdf_bytes` menyimpan PDF di
   basis data. Target: NFR-SEC-04 (F1.06).
6. **Runtime modul [F]**: empat penempatan `EMBEDDED`, `PROCESS`, `CONTAINER`, `REMOTE` (`module_placement.rs`).
   Driver `CONTAINER` dan node `REMOTE` belum teruji end-to-end (F3.07, F3.10). Agen lokal `edutren-agent`
   memiliki 7 operasi tetap.
7. **Sidecar [F]**: empat crate di `backend/services/` (`pos-hardware-bridge`, `cbt-lan-node`,
   `face-recognition`, `neofeeder-bridge`) berisi logika library tanpa binary.
8. **Model produk K-67 [F]**: `governance_mode` hanya `MANAGED` atau `STANDALONE`. Tabel
   `core_workspace_entitlements` dan `core_foundation_institution_links` sudah dihapus (migrasi `20261210000093`).
   Aplikasi mobile resmi tidak diperiksa langganannya; white-label dijaga oleh `BRAND_TENANT_MISMATCH`.
9. **Gerbang uji [F]**: `cargo test --workspace` hijau tiga kali berturut-turut, 497 uji (F0.11). Basis data uji
   terpisah: `edutren_test`.
10. **Keputusan terbuka**: kuantitas stok bukan pecahan (`INTEGER`/`BIGINT`). Tidak ada kebutuhan bisnis yang
    mensyaratkannya; keputusan pemilik diperlukan sebelum tipe diubah.

Kesimpulan: fondasi data dan otorisasi tulis sudah jauh lebih kuat daripada analisis 2026-12-09. Pekerjaan terbesar
yang tersisa adalah penegakan scope dan RLS untuk sisa endpoint dan tabel (F1), pemisahan lintas modul (F3), dan
kelengkapan fungsional tiap modul (F4). Daftar kerja terperinci ada di [TASKS.md](../implementation-plan/TASKS.md).

---

## 2. Project Overview

| Aspek | Keterangan [F] |
|---|---|
| Nama produk | Edutren: platform ERP modular + manajemen lembaga pendidikan (`README.md`, `GLOSARIUM.md`) |
| Pengguna target | Yayasan dan lembaga pendidikan (formal, pesantren, non-formal/kursus, perguruan tinggi) |
| Model bisnis | Self-hosted gratis (web dan aplikasi mobile resmi); berbayar: Edutren managed dan layanan tambahan aplikasi mobile (UI kustom, publikasi Play Store), lihat `edutren-website/packages/data/pricing.json` dan `docs/README.md` |
| Mode organisasi | `STANDALONE`, `MANAGED` (K-67; `core_foundations`, `core_institutions`). Mode `AFFILIATED` dan tabel tautan sudah dicabut; CHECK lama di `core_institutions` masih memuat nilainya (lihat `database-design.md`) |
| Mode deployment | **Target resmi: Linux Ubuntu/Debian** (D-11). Self-hosted satu server: `edutren-server install` (systemd + PostgreSQL native via apt). SaaS: `docker-compose.saas.yml` (dua instance API di balik LB eksternal). Compose self-hosted dan `infra/install.ps1` (Windows + Podman, bundel offline `dist/edutren-installer.zip`) = alat pengembangan/demo, bukan target dukungan |
| Status repo | Folder belum menjadi git repository (`GUIDELINE.md` §2). Analisis ini tidak memiliki riwayat perubahan. |

---

## 3. Technology Stack

### 3.1 Backend (`backend/`)

| Komponen | Teknologi / bukti |
|---|---|
| Bahasa & runtime | Rust, Cargo workspace (`backend/Cargo.toml`), tokio |
| HTTP | Axum (`bins/edutren-server/src/main.rs`) |
| Database | PostgreSQL 17 + pgvector (`infra/docker-compose.dev.yml`, CI), sqlx dengan `sqlx::migrate!` |
| OpenAPI | utoipa (`edutren-core/src/lib.rs` → `CoreApiDoc`), Swagger UI di `/swagger-ui` |
| Cache | moka: L1 TinyLFU, kapasitas 10.000, TTL 60 detik (`edutren-core/src/registry.rs`) |
| Auth | JWT (`jsonwebtoken`), access + refresh token (`JWT_ACCESS_SECRET`, `JWT_REFRESH_SECRET`) |
| Sidecar | `module-host` menjalankan binary modul sebagai proses terpisah (`crates/module-host/src/bin/edutren-mod-*.rs`, 33 binary) |
| Services | `backend/services/`: `cbt-lan-node`, `face-recognition`, `neofeeder-bridge`, `pos-hardware-bridge` (total 508 baris, lihat §5) |
| Allocator | mimalloc disebut di Task file dan dokumen katalog; **Perlu Klarifikasi** (tidak diverifikasi di `Cargo.toml` pada analisis ini) |

### 3.2 Frontend (`frontend/`)

| Workspace | Teknologi / isi [F] |
|---|---|
| Monorepo | Bun workspace + Turborepo (`frontend/package.json`, `packageManager: bun@1.4.5`) |
| `apps/web` | SvelteKit (`@sveltejs/kit ^3.5.2`), Svelte `^5.60.2`, Vite `^8.4.2`, Tailwind `^4.3.5`, adapter-node |
| `apps/mobile` | Expo / React Native, `bun.lock` sendiri, `eas.json`, `lib/push.ts` (push), `lib/api.ts`, 9 layar |
| `packages/api-client` | Klien HTTP ke `/api/v1` (432 baris `index.ts`) |
| `packages/schemas` | Skema Zod (83 baris) |
| `packages/i18n-terms` | Istilah lintas bahasa |
| `packages/ui` | Komponen bersama: `EmptyState`, `ErrorState`, `LoadingState`, dll. (5 file) |
| `packages/config` | Konfigurasi bersama (tanpa file sumber) |

### 3.3 Infrastruktur & DevOps

| Item | Bukti |
|---|---|
| Dev stack | `infra/docker-compose.dev.yml`: `postgres`, `redis`, `minio` |
| Self-hosted | `infra/docker-compose.selfhosted.yml`: `db`, `api`, `web` |
| SaaS | `infra/docker-compose.saas.yml`: `db` (+ API ganda di balik LB, lihat `docs/README.md`) |
| Image | `infra/Dockerfile.backend`, `infra/Dockerfile.web` |
| CI | `.github/workflows/ci.yml`: job backend (fmt check, clippy `-D warnings`, test, apply migration) dan job frontend; `whitelabel-mobile-factory.yml` untuk build mobile |
| CI frontend | Job `frontend` hanya menjalankan `bun install --frozen-lockfile` dan `bun run check-types`. Tidak ada test atau build web/mobile di CI [F] |
| Load test | `infra/loadtest/k6-smoke.js` + `k6-summary.json` |
| Installer | **Linux (target resmi)**: `edutren-server install` (`bins/edutren-server/src/installer.rs`, Ubuntu/Debian, systemd, PostgreSQL via apt). **Pengembangan/demo (bukan target)**: `infra/install.ps1` (Windows + Podman), `make-installer.ps1`, `start-stack.ps1`; pendukung: `ram-lite-check.ps1`, `tailnet-proxy.mjs` |

### 3.4 Dokumentasi

- Root wajib: `DESIGN.md` (arah visual + arsitektur singkat), `GLOSARIUM.md`, `GUIDELINE.md`.
- `docs/`: BRD, PRD, SRS, arsitektur, API, database, coding standard, test plan, deployment, dan 16 file task/fase bertanggal Unix timestamp.
- Skill AI (`.agents/`, `.claude/`) berukuran besar dan **bukan** bagian aplikasi; diabaikan dalam analisis.

---

## 4. Existing Architecture

Diagram arsitektur yang diverifikasi ke kode ada di [system-architecture.md](../04-architecture/system-architecture.md). Berkas `SYSTEM_WORKFLOW.drawio` dihapus 2026-12-19 bersama rencana lama dan tidak dipakai lagi.

### 4.1 Pola arsitektur [F]

1. **Modular monolith + sidecar modul.** `edutren-server` memasang router inti (`/api/v1/auth`, `/api/v1/org`, `/api/v1/apps`, `/api/v1/domains`, dll.) dan router modul (`embedded_module_routes`, `bins/edutren-server/src/main.rs:176+`). `module-host` dapat menjalankan binary modul sebagai sidecar dengan port offset (`edutren-shared::service_port_offset`).
2. **Registry modul.** `ModuleRegistry` (`edutren-core/src/registry.rs`) menyimpan status aktif per scope di `core_workspace_modules`, dengan cache 60 detik. `install_module` memasang dependensi transitif (BR-MOD-01), `disable_module` memblokir bila ada dependent aktif (BR-MOD-02), dan dependensi juga dipakai di `module_guard`.
3. **Guard berlapis.** Urutan middleware pada router modul: `AuthContext` (JWT) → `idempotency_guard` (hanya router transaksi) → `module_guard` (modul aktif pada ruang kerja, peran staf) → handler. Lihat `module_route` di `main.rs:38`.
4. **Tenancy via scope.** Data modul memakai pasangan `(scope_type, scope_id)` dengan `scope_type ∈ {FOUNDATION, INSTITUTION}`. RLS memakai `edutren_scope_allowed(scope_type, scope_id)` (`migrations/20261206000040_rls_modules.sql`).
5. **Shared engines** (`edutren-shared`): `SequenceNumberEngine` (`core_sequences`), `DocumentPdfQrEngine` (`pdf_qr.rs`), `TabularStreamEngine` (`tabular.rs`, dipakai impor siswa), `ApprovalBridge` (`approval.rs`), `AuditRecorder` (`audit.rs`), `money.rs`, `error.rs` (`AppError`).
6. **Lintas modul** lewat trait/hook dan shared engine, bukan impor langsung antar crate `mod-*` (sesuai GUIDELINE §3.1). Pemeriksaan impor antar-crate belum dilakukan dalam analisis ini (**Perlu Klarifikasi**).

### 4.2 Aliran request [F]

```
Client (web/mobile)
  → /api/v1/...  (SvelteKit proxy /api/[...path] di web; origin sama)
  → Axum router
      → AuthContext (JWT, konteks aktif: scope + role)
      → idempotency_guard (jika router transaksi & header Idempotency-Key)
      → module_guard (modul aktif pada ruang kerja, peran staf)  [modul]
      → handler (crate mod-*)
          → begin_tenant_tx → SQL (RLS aktif)
          → AuditRecorder / ApprovalBridge / outbox (bila relevan)
  ← ApiResponse / AppError envelope
```

Catatan: `module_guard` juga **memasang dependensi secara otomatis** saat request masuk (`middleware.rs:377+`). Ini efek samping pada request baca (lihat Issue H-04 di `05-gap-and-recommendations.md`).

### 4.3 Frontend [F]

- `apps/web` memakai SvelteKit dengan **adapter-node**. Halaman sisi server: `situs/[slug]` (situs publik via `lib/server/public-api.ts`) dan proxy `api/[...path]` ke backend.
- Sesi disimpan di cookie yang dipasang dari JavaScript (`session.svelte.ts`) dengan `localStorage` sebagai fallback (lihat H-01 di `05-gap-and-recommendations.md`).
- Halaman generik `/modules/[code]` merender daftar, form, dan aksi dari objek konfigurasi `configs` untuk 18 modul.

---

## 5. Codebase Structure

```
edutren/
├── backend/                       Cargo workspace (Axum, sqlx, utoipa)
│   ├── bins/edutren-server/       entrypoint HTTP, installer.rs, migrasi
│   ├── crates/edutren-core/       auth, org, apps, domains, registry, middleware, idempotency, module_host (5.387 baris)
│   ├── crates/edutren-shared/     engine lintas modul (1.571 baris)
│   ├── crates/module-host/        supervisor sidecar + 33 binary modul
│   ├── crates/modules/mod-*/      33 crate modul (20.379 baris `lib.rs` total; rincian per modul di bagian ukuran di bawah)
│   ├── services/                  4 sidecar (cbt-lan-node, face-recognition, neofeeder-bridge, pos-hardware-bridge), 508 baris total
│   ├── migrations/                36 file SQL bernomor YYYYMMDDNNNNNN
│   └── docs/openapi.rs            README + generator dokumen OpenAPI
├── frontend/
│   ├── apps/web/                  SvelteKit (14 route, ±2.900 baris Svelte/TS)
│   ├── apps/mobile/               Expo (9 layar, 781 baris lib+app)
│   └── packages/{api-client,schemas,i18n-terms,ui,config}
├── infra/                         compose, Dockerfile, installer, loadtest
├── docs/                          BRD, PRD, SRS, arsitektur, task fase 0–6, referensi domain
├── .github/workflows/             ci.yml, whitelabel-mobile-factory.yml
├── DESIGN.md  GLOSARIUM.md  GUIDELINE.md  README.md
└── (artefak) *.log, taste.tar (±38 MB), dist/, _pkg_backup/
```

Catatan kebersihan repo [F]: root berisi ±50 file log (`build*.log`, `server*.log`, `compose-up*.log`, dll.), arsip `taste.tar` 38 MB, dan folder `dist/` berisi installer `edutren-image.tar`. Artefak ini sebaiknya tidak berada di root repository.

Ukuran crate modul (baris `lib.rs`), mengindikasikan kedalaman: `academic` 2.132, `higher-ed` 1.533, `qa` 1.504, `wallet` 987, `website` 987, `cbt` 913, `student-affairs` 816, `journal` 766, `pddikti` 766, `boarding` 715, `elearning` 734, `counseling` 641, `library` 638, `approvals` 698, `repository` 638, `industry` 594, `employees` 598, `accounting` 378, `invoicing` 337, `sign` 350, `pos` 257, `attendance` 239, `students` 245, `assets` 282, `inventory` 310, `expenses` 220, `appraisals` 214, `id-cards` 241, `letters` 159, `payroll` 285, `recruitment` 471, `teaching-modules` 341, `time-off` 390.

---

## 6. Existing Module Inventory

Inventaris lengkap per modul ada di [01-module-catalog.md](./01-module-catalog.md). Ringkasan:

| Status | Jumlah | Modul |
|---|---:|---|
| Existing (backend + UI generic) | 18 | approvals, sign, letters, employees, students, attendance, invoicing, id_cards, wallet, pos, inventory, expenses, accounting, assets, time_off, payroll, recruitment, appraisals |
| Partial (backend saja, UI belum ada) | 16 | website, blog, elearning, cbt, library, academic, teaching_modules, counseling, student_affairs, industry, boarding, pddikti_connector, repository, journal, quality_assurance, lppm_activities |
| Missing (tidak ada di kode) | 0 dari 34 katalog; tetapi **8 komponen/modul tambahan** yang dibutuhkan dicatat di bagian 7 | — |

Catatan: "Existing" di sini berarti kode ada dan terdaftar di UI. Ini **belum** berarti fitur sudah benar. Verifikasi runtime belum dilakukan.

Sub-komponen yang belum ada atau masih kerangka (lihat §5 dan Gap):
- Integrasi payment gateway VA/QRIS: field `channel` ada, integrasi gateway tidak ditemukan.
- Notification service (email, FCM/APNs) di backend.
- Background scheduler / worker outbox.
- Impor Excel per modul selain siswa: `TabularStreamEngine` ada, endpoint impor yang terpasang hanya terlihat pada `mod-students` (`/import`).

---

## 7. Recommended Module Structure

> **Diperbarui.** Struktur modul yang direkomendasikan kini dirinci sebagai **platform modul** di [08-modular-platform-blueprint.md](./08-modular-platform-blueprint.md) (gerbang utama, modul domain/platform/konektor, kecocokan jenis lembaga, dependensi keras/lunak/kapabilitas, grup, domain/subdomain, SSO, berbagi data lewat yayasan, mobile dinamis), dengan format standar di [09](./09-module-manifest-spec.md) dan rencana database di [10](./10-database-modularity-plan.md). Tabel di bawah adalah rekomendasi awal komponen inti yang kurang dan tetap berlaku sebagai masukan.

Modul tambahan yang direkomendasikan, dengan justifikasi:

| Modul / komponen baru | Justifikasi bisnis atau teknis | Prioritas |
|---|---|---|
| **`core_notifications`** (service + tabel `core_notifications`, channel in-app/email/push) | Approval, sign, dan invoice tidak punya cara memberi tahu pengguna; roadmap Fase 3 menuntut push FCM/APNs | High |
| **Outbox worker** (`core_integration_outbox` consumer) | Outbox sudah ditulis tetapi tidak dibaca; tanpa worker, event lintas modul tidak pernah sampai | Critical |
| **Scheduler / job runner** | Diperlukan untuk auto-debit, penyusutan aset, sinkron PDDIKTI, pengingat pembayaran | High |
| **`core_permissions`** (permission per aksi, bukan hanya role string) | Sekarang otorisasi bergantung pada konstanta role dan `module_guard`; permission eksplisit memudahkan audit dan matriks akses | Critical |
| **Payment gateway adapter** (`core_payments`) | Invoicing sudah menyebut VA/QRIS; tanpa adapter, SPP/UKT tidak bisa diproses otomatis | High |
| **`core_files`** (storage abstraction, `LOCAL_STORAGE_DIR`, MinIO di dev) | Lampiran (nota, dokumen, materi LMS, repository) butuh storage terpusat dengan kontrol akses | High |
| **`core_settings`** (konfigurasi per scope: periode aktif, nomor surat, pajak) | Parameter tersebar; `edu_academic_periods` hanya satu yang aktif, perlu aturan terpusat | Medium |
| **`core_reports`** (renderer laporan/template umum) | `rpt_templates`, `rpt_cards`, laporan keuangan dan akademik membutuhkan mesin yang sama | Medium |

Rekomendasi pengelompokan modul (hanya struktur, tidak mengubah kode): Core (`core_*`), Governance (approvals, sign, letters), HR (employees, recruitment, time_off, payroll, appraisals), Finance (invoicing, accounting, expenses, wallet, pos, inventory, assets), Education (students, attendance, academic, teaching_modules, elearning, cbt, library, counseling, student_affairs, industry, boarding), Higher Education (higher_ed, pddikti, repository, journal, qa, lppm), Publik (website, blog). Modul `Blog` dan `LPPM` tetap berbagi crate dengan `website` dan `qa` sesuai catatan GLOSARIUM.

---

## 8. Menu and Navigation Mapping

Rincian per modul ada di [01-module-catalog.md](./01-module-catalog.md) bagian B. Ringkasan struktur menu yang direkomendasikan (hierarki):

```
Edutren
├── Beranda (dashboard ringkas per peran)
├── Apps Manager (/apps)                      [ADMIN; setup wizard ?setup=1]
├── Persetujuan (approvals)                   [semua pengguna berstatus aktif]
├── Tanda Tangan (sign)
├── Surat & SK (letters)
├── Kepegawaian
│   ├── Pegawai (employees)
│   ├── Rekrutmen (recruitment)
│   ├── Cuti & Izin (time_off)
│   ├── Penggajian (payroll)
│   └── Penilaian Kinerja (appraisals)
├── Keuangan
│   ├── Tagihan (invoicing)
│   ├── Akuntansi (accounting)
│   ├── Klaim Biaya (expenses)
│   ├── Dompet Cashless (wallet)
│   ├── Kasir / POS (pos)
│   ├── Inventori (inventory)
│   └── Aset (assets)
├── Kesiswaan & Akademik
│   ├── Peserta Didik (students)
│   ├── Presensi (attendance)
│   ├── Akademik / SIAKAD (academic)
│   ├── Modul Ajar (teaching_modules)
│   ├── LMS (elearning)
│   ├── CBT (cbt)
│   ├── BK (counseling)
│   ├── Kesiswaan (student_affairs)
│   ├── Industri / PKL (industry)
│   ├── Perpustakaan (library)
│   └── Asrama (boarding)
├── Identitas
│   └── Kartu Identitas (id_cards)
├── Perguruan Tinggi (saat ini tidak punya UI)
│   ├── PDDIKTI (pddikti_connector)
│   ├── Repository (repository)
│   ├── Jurnal (journal)
│   ├── Penjaminan Mutu (qa)
│   └── LPPM (lppm_activities)
├── Publik
│   └── Website & Blog (website, blog)
├── Pengguna & Organisasi (core)              [ADMIN]
│   ├── Pengguna (pengguna)
│   ├── Domain (domain)
│   └── Server & modul biner (server)         [SUPERADMIN]
└── Profil / Konteks aktif (context switcher)
```

Kondisi aktual navigasi [F]: tidak ditemukan komponen menu terpusat yang memetakan seluruh hierarki di atas; navigasi saat ini berupa halaman terpisah (`/apps`, `/pengguna`, `/domain`, `/server`, `/operasional`, `/modules/[code]`). **Perlu Klarifikasi**: isi detail `/operasional` dan struktur `Header.svelte` belum diinspeksi.

---

## 9. Page and UI Specification

Halaman web yang ada (14 route) [F]:

| Route | Baris | Jenis | Fungsi (dari kode/endpoint) |
|---|---:|---|---|
| `/` | 134 | Beranda | Landing / beranda sesi |
| `/login` | 106 | Form | Login |
| `/setup` | 123 | Form wizard | Setup awal instance (`/api/v1/setup`) |
| `/activate` | 111 | Form | Aktivasi akun (token aktivasi) |
| `/onboarding` | 256 | Wizard | Onboarding yayasan/lembaga |
| `/apps` | 268 | List + aksi | Katalog modul: pasang, nonaktifkan, pencarian, restart server |
| `/domain` | 332 | Form | Pengaturan domain workspace dan cookie domain |
| `/pengguna` | 284 | List + aksi | Pengguna dan undangan (`invite_user`, `list_users`) |
| `/server` | 171 | Admin | Binary modul dan restart server (`module_artifacts`) |
| `/operasional` | 229 | **Perlu Klarifikasi** | Diduga dashboard operasional |
| `/modules/[code]` | 705 | List + form + aksi generik | Halaman generik 18 modul |
| `/situs/[slug]` | 58 | Publik SSR | Situs publik |
| `/situs/[slug]/[post]` | — | Publik SSR | Detail artikel |
| `/api/[...path]` | 42 | Proxy | Proksi ke `/api/v1` |

Standar UI [F]: `DESIGN.md` menetapkan slate sebagai netral, teal sebagai aksi utama, font sistem, target sentuh 44px, fokus 2px teal, dan keadaan kosong/memuat/gagal yang menyebut alasan dan tindakan. Komponen `EmptyState`, `ErrorState`, `LoadingState` tersedia di `@edutren/ui`.

**Kesenjangan** [F]: `/modules/[code]` mendefinisikan keadaan kosong/gagal melalui komponen bersama, tetapi **tidak** ada halaman detail, halaman edit, atau halaman approval khusus. Semua aksi dilakukan dari modal/form generik.

Spesifikasi halaman per modul: lihat [01-module-catalog.md](./01-module-catalog.md) bagian C.

---

## 10. Form Specification

Form yang terdeteksi dari konfigurasi `/modules/[code]` (18 modul). Setiap field di bawah berasal dari kode; **kolom validasi** menunjukkan apa yang tampak di frontend. Validasi backend ditetapkan per handler dan belum diinspeksi seluruhnya.

| Modul | Form | Field utama (tipe) | Catatan |
|---|---|---|---|
| approvals | Ajukan & putuskan | module_code (select: employees, letters, invoicing, expenses), entity_id (UUID), stage; decision (APPROVED/REJECTED), note | `stage` placeholder `REVIEW` |
| sign | Dokumen tanda tangan | title, content | Hasil: sha256_hex, signed_at |
| letters | Surat & SK | title, body | Aksi `sign` menuju modul sign |
| employees | Pegawai | nik (16 digit), full_name, birth_date (date), education, position | Aksi `sk` (buat SK) |
| students | Peserta didik | nik (16 digit), full_name, birth_date (date), grade | Impor Excel lewat `/import` |
| attendance | Presensi | person_id (UUID), person_type (GTK/STUDENT), attendance_date (date), method (MANUAL/QR/RFID/GPS/FINGERPRINT), latitude, longitude (number) | Metode GPS memakai jarak Haversine (`distance_meters`) |
| invoicing | Tagihan | student_id (UUID), item_label (contoh: SPP), amount_minor (number, sen) | Aksi `pay`: channel CASH/VA/QRIS |
| id_cards | Kartu identitas | person_id, holder_name, card_uid (opsional) | Aksi `revoke` |
| wallet | Dompet cashless | person_id, person_type, card_uid, fingerprint_template | Aksi topup, debit, auto-debit (invoice_id) |
| pos | Kasir | item_id, quantity, price_minor, payment_method (CASH/QRIS/WALLET_CARD), client_nonce, wallet_id/card_uid (opsional) | Offline-first; `client_nonce` mencegah duplikasi |
| inventory | Stok | warehouse_id, sku, name, unit | Aksi `adjust` (quantity_delta, selisih) |
| expenses | Klaim biaya | employee_id, amount_minor, receipt_key, note | Aksi `pay` |
| accounting | Akun | code, name, category (ASSET/LIABILITY/EQUITY/REVENUE/…) | Kategori divalidasi backend: ASSET, LIABILITY, EQUITY, REVENUE, EXPENSE |
| assets | Aset | asset_code, name, purchase_minor, useful_life_months, acquired_at | Aksi `tickets` (catatan), `loans` (borrower, due_at) |
| time_off | Cuti | employee_id, leave_type (default PTO), start_date, end_date, reason | Aksi `decide` (APPROVED/REJECTED) |
| payroll | Penggajian | (konfigurasi di blok `Penggajian`, belum diinspeksi lebih lanjut) | — |
| recruitment | Pelamar | (konfigurasi di blok `recruitment`, belum diinspeksi lebih lanjut) | Aksi konversi ke pegawai (dugaan dari PRD; **Perlu Klarifikasi**) |
| appraisals | Penilaian | (belum diinspeksi lebih lanjut) | — |

Aturan form umum yang harus dipegang (dari GUIDELINE §3–§6): uang dalam bentuk integer `*_minor` (sen), NIK 16 digit, tanggal ISO, UUID untuk referensi. Pengecekan NIK 16 digit dan format tanggal di frontend **Perlu Klarifikasi** karena tidak ditemukan di konfigurasi.

---

## 11. Action and Functionality Specification

Aksi per modul ada di [01-module-catalog.md](./01-module-catalog.md) bagian E. Prinsip yang dipakai:

- Aksi ditentukan oleh proses bisnis, **tidak semua modul CRUD**. Contoh: `approvals` hanya punya ajukan dan putuskan, `wallet` punya topup/debit/auto-debit, `pos` tidak punya update.
- Aksi perubahan status wajib melewati transisi yang didefinisikan (lihat [02-business-workflow.md](./02-business-workflow.md)).
- Operasi berisiko duplikasi (bayar, debit, sale, klaim) wajib memakai `Idempotency-Key`. Di kode, idempotency dipasang hanya pada router transaksi (`main.rs:231,242`; `module_host.rs:218`).

---

## 12. Business Process Workflow

Proses end-to-end (ringkas; detail di [02-business-workflow.md](./02-business-workflow.md) dan halaman Draw.io):

1. **Onboarding & aktivasi**: setup instance → buat yayasan/lembaga → undang pengguna → aktivasi → pilih modul (Apps Manager).
2. **Persetujuan lintas modul**: pengajuan dari `employees`, `letters`, `invoicing`, `expenses` → `approvals` → keputusan → status sumber berubah → event ke outbox.
3. **Tanda tangan & surat**: `letters` → `sign` → PDF bersegel SHA-256 + QR verifikasi.
4. **Siklus penerimaan siswa & SDM**: PPDB/rekrutmen → peserta didik / pegawai → SK.
5. **Tagihan & pembayaran**: tagihan (`invoicing`) → bayar (CASH/VA/QRIS) → ledger; VA/QRIS belum terintegrasi (lihat gap).
6. **Cashless & POS**: top-up dompet → kasir POS → debit wallet + potong stok + catat penjualan dalam satu transaksi (sudah ada) → jurnal (`accounting`, **belum ada**).
7. **Akademik & penilaian**: rombel, jadwal, penilaian → rapor; LMS dan CBT (backend ada, UI belum).
8. **Penjaminan mutu & PT**: SPMI/LKPS, repository, jurnal (backend ada, UI belum).

---

## 13. Database and Data Flow Analysis

Lihat [03-data-model.md](./03-data-model.md). Ringkasan [F]:

- **36 file migrasi**, **146 nama tabel** (termasuk partisi default `core_audit_logs_default`); RLS diaktifkan pada **129** tabel (sebagian lewat loop `DO`); 17 tabel `core_*` tanpa RLS. RLS tidak efektif karena koneksi pemilik/superuser (C-04).
- Konvensi prefiks: `core_`, `mod_` (modul umum), `edu_`, `cur_`, `grd_`, `rpt_`, `lms_`, `cbt_`, `bk_`, `saf_`, `ind_`, `lib_`, `pt_`, `pddikti_`, `repo_`, `jrn_`, `qa_`, `lppm_`, `cms_`.
- Uang: `*_minor BIGINT` (21 kolom). Pengecualian: `lib` `fine_amount` (`f64`).
- Status (dari CHECK constraint): approval `PENDING/APPROVED/REJECTED/REVISION_REQUESTED`; tagihan `UNPAID/PARTIAL/PAID`; klaim `PENDING/APPROVED/REJECTED/PAID`; cuti `PENDING/APPROVED/REJECTED`; dompet `ACTIVE/FROZEN`; dokumen sign `SEALED/REVOKED`; jurnal `POSTED/REVERSED`; payroll `DRAFT/POSTED`; kartu `ACTIVE/REVOKED/EXPIRED`; aset `IN_USE/DAMAGED/DISPOSED`.

---

## 14. Role and Permission Matrix

Lihat [04-roles-permissions-api.md](./04-roles-permissions-api.md). Ringkasan: role adalah string konstanta di `edutren-core/src/middleware.rs` (`ADMIN_ROLES`, `FINANCE_ROLES`, `HR_ROLES`, `ACADEMIC_ROLES`, `RESTRICTED_ROLES`), ditambah `require_superadmin` dan `active_module_scope`.

---

## 15. API and Integration Mapping

Lihat [04-roles-permissions-api.md](./04-roles-permissions-api.md) bagian 3–4. Ringkasan:

- Prefix: `/api/v1`. Swagger UI `/swagger-ui`, spesifikasi `/api/docs/openapi.json`.
- Publik (tanpa token): `/setup`, `/auth/ppdb-register`, `/public/websites/{slug}`, dan rute publik lainnya di `org`/`apps`.
- Integrasi eksternal yang ada di kode: **PDDIKTI / Neo Feeder** (`mod-pddikti`), dan **binary modul** yang diunduh dengan checksum (`module_artifacts`). Integrasi gateway pembayaran, email, FCM/APNs, dan storage objek **tidak ditemukan** di backend.

---

## 16. Gap Analysis

Status per 2026-12-19 (revisi 3 `05`). Rincian bukti di [05-gap-and-recommendations.md](./05-gap-and-recommendations.md); matriks aturan bisnis di [06-business-rule-conformance.md](./06-business-rule-conformance.md); inventaris endpoint di [07-endpoint-inventory.md](./07-endpoint-inventory.md). Tugas penutup memakai F-ID dari [TASKS.md](../implementation-plan/TASKS.md).

| ID | Prioritas | Status | Temuan ringkas | Tugas |
|---|---|---|---|---|
| C-01 | Critical | Tertutup | 221 dari 221 endpoint tulis ber-guard dan teraudit | — |
| C-02 | Critical | Tertutup | `.env` diabaikan Git | — |
| C-03 | Critical | Sebagian | Self-approval ditolak; permintaan tanpa kategori belum diperiksa peran; cakupan konsumen outbox belum diverifikasi | F4.08 |
| C-04 | Critical | Sebagian | RLS `FORCE` pada tabel modul; 112 hutang baca tanpa predikat; peran `edutren` `BYPASSRLS` | F1.03, F1.04 |
| C-05 | Critical | Sebagian | Kunci jawaban dan skor sudah tertutup; `start_attempt` masih menerima `student_id` dari body | F4.03 |
| C-06 | Critical | Sebagian | Lost-update tertutup (`FOR UPDATE`); riwayat pembayaran belum diverifikasi | F4.07 |
| H-01 | High | Tertutup | Token di cookie HttpOnly lewat proksi SvelteKit | — |
| H-02 | High | Sebagian | Notifikasi ada di gateway; kanal email, push, WhatsApp belum diverifikasi | F4.12 |
| H-03 | High | Sebagian | Runner scheduler ada; cakupan job belum diverifikasi | F4.12 |
| H-04 | High | Tertutup | `module_guard` tidak memasang modul saat request | — |
| H-05 | High | Terbuka | Gateway VA/QRIS dan webhook belum ada | F4.07 |
| H-08 | High | Sebagian | Lockout login ada; rate limit PIN belum ditemukan | F1.07 |
| H-09 | High | Tertutup (pemanggilan), Sebagian (IP) | 79 pemanggilan audit; IP `X-Forwarded-For` hanya dari proxy tepercaya | F1.10 |
| H-10 | High | Belum diverifikasi | Guard BK dan `share_with_guardian` | F1.06 |
| H-11 | High | Belum diverifikasi | Payroll: komponen slip dan posting periode | F4.06 |
| H-12 | High | Sebagian | Ikatan user ↔ orang ada di `core_persons`; `student_id`/`employee_id` dari body masih ada di beberapa handler | F1.02, F2.05 |
| H-13 | High | Belum diverifikasi | Harga POS dan jurnal penjualan/void | F4.07 |
| H-14 | High | Tertutup | Sidecar `env_clear()` | — |
| H-15 | High | Sebagian | Soket Unix didukung; TCP loopback masih dibuka | F3.05 |
| H-16 | High | Belum diverifikasi | Supervisor sidecar (restart, backoff, log) | F3.06 |
| H-17 | High | Terbuka | Satu kredensial DB untuk semua modul | F3.05 |
| H-18 | High | Sebagian | Pengerasan systemd ada; unit terpasang belum diperiksa | F6.01 |
| H-19 | High | Terbuka | Perubahan modul masih memerlukan restart gateway | F3.06 |
| U-03 | High | Terbuka | 16 dari 34 modul belum punya UI web (angka lama; dihitung ulang di F5.03) | F5.03 |
| M-03 | Medium | Sebagian | Cache TTL 60 detik ada; profil `lite`/`scale` tidak ada (K-14) | F6.06 |
| M-04 | Medium | Terbuka | 71 daftar memakai `LIMIT 200` tanpa keyset | F4.01 |
| M-06 | Medium | Belum diverifikasi | `unwrap`/`expect` di kode produksi | F7.02 |
| M-09 | Medium | Terbuka | Binary modul belum ditandatangani (paket `.pmod` memakai Ed25519, K-26) | F3.08 |
| M-10 | Medium | Belum diverifikasi | Swagger UI publik | F1.05 |
| M-11 | Medium | Terbuka | Sign: satu penanda tangan; PDF di `BYTEA` | F1.06 |
| M-16 | Medium | Belum diverifikasi | `fine_amount` memakai `f64` di Rust | — |
| A-01 | Medium | Belum diverifikasi | `ModuleCode::Academic` digerbang dua pohon route | F4.02 |
| DM-02 | Medium | Belum diverifikasi | `mod_students.grade` teks bebas | F4.04 |
| U-01…U-04 | Medium | Belum diverifikasi | Form dengan UUID manual | F5.03 |
| U-07 | Low | Belum diverifikasi | Mobile hanya 9 layar | F5.04 |

Temuan yang sudah tertutup (P-01 CI, DM-01 identitas orang, L-03 indeks dokumen, M-01 jumlah modul, M-05 `core_tenants`) tidak lagi memerlukan tugas.

Fitur yang belum tersedia: PPDB hibrida (F4.04, belum diverifikasi), gateway VA/QRIS (F4.07), mandat auto-debit (F4.07), verifikasi QR kartu publik (belum ada tugas), absensi wajah (F3.05), portal wali dan siswa (F5.03).

---

## 17. Improvement Recommendations

Urutan mengikuti dependensi di [PROGRESS.md](../implementation-plan/PROGRESS.md) (fase F0–F7). Fase aktif saat ini: F0.

1. **F0 — Pembersihan dan fondasi**: dokumen ditulis ulang dari kode, gerbang uji, baseline.
2. **F1 — Keamanan dan isolasi**: scope token (F1.02), RLS efektif dan peran non-owner (F1.03–F1.04), audit IP (F1.10), lockout dan rate limit (F1.07), berkas privat (F1.06).
3. **F2 — Organisasi dan identitas**: ikatan user ↔ orang (F2.05), impor arsip lembaga mandiri ke Yayasan (F2.11).
4. **F3 — Runtime modul**: soket sidecar, role DB per modul, supervisor, tanda tangan binary (F3.05–F3.08).
5. **F4 — Modul inti dan kelengkapan**: persetujuan (F4.08), CBT (F4.03), keuangan dan pembayaran (F4.07), payroll (F4.06), notifikasi dan scheduler (F4.12).
6. **F5 — Antarmuka**: UI modul tanpa layar dan mobile (F5.03–F5.04).
7. **F6–F7 — Operasional dan kualitas**: unit systemd, cache dan profil, `unwrap`/`expect`, uji akhir.

Angka pasti dan urutan sprint lama (S0–S6, T-xxx) tidak lagi dipakai.

---

## 18. Implementation Priority

Prioritas mengikuti fase dan dependensi di `PROGRESS.md`, bukan sprint lama. Setiap tugas memiliki kriteria penerimaan di [TASKS.md](../implementation-plan/TASKS.md).

---

## 19. Assumptions and Open Questions

**Asumsi dan batasan**:

- A-1: Angka berasal dari alat audit dan pembacaan kode (`inventory.py`, `check_endpoint_guards.py`, `scope_lint.py`, `fkscan.py`, `db_lint.py`). Build dan uji dijalankan lewat gerbang F0.11.
- A-2: Deteksi guard oleh alat membaca handler dan fungsi pembantu lokal satu tingkat; guard lewat middleware atau modul lain dapat tidak terdeteksi.
- A-3: Efektivitas RLS diuji terhadap peran `edutren_app` (uji `cross_tenant.rs`). Peran `edutren` memiliki `BYPASSRLS` dan tidak dipakai sebagai bukti.
- A-4: Modul tipis (`mod-pos`, `mod-attendance`) tetap berisi logika bisnis yang ada; kedalaman tidak diukur dari jumlah baris.

**Pertanyaan terbuka** (daftar lengkap di 05 §6):

1. Apakah `.env` pernah dibagikan di luar mesin ini? (K-01)
2. Apakah `ModuleCode::Academic` sengaja mencakup sekolah dan PT? (K-06)
3. Penyedia gateway VA/QRIS. (K-10)
4. Representasi denda: integer minor atau `NUMERIC`? (K-20)
5. Tarif BPJS/PPh21 dan sumbernya. (K-21)

---

## Catatan Verifikasi Dokumen Ini

- Revisi 3 (2026-12-19) mengganti angka dan status bagian 1, 16–19 dengan hasil pemeriksaan kode dan F-ID. Revisi 2 (2026-12-09) memakai T-xxx lama yang sudah dihapus.
- Berkas Draw.io `SYSTEM_WORKFLOW.drawio` dihapus 2026-12-19 (rencana lama). Tidak ada diagram Draw.io yang berlaku saat ini.
