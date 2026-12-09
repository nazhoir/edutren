# Arsitektur Sistem (System Architecture) - Postren

Dokumen ini menjelaskan rancangan arsitektur perangkat lunak Postren sebagai **Modular Monolith bergaya Odoo** menggunakan **Rust (Axum)** di sisi backend, **SvelteKit 5** untuk Desktop Web Browser (Gratis), serta **React Native / Expo** untuk Aplikasi Mobile Android & iOS (Berbayar & Custom Branding).

> **Catatan aktualisasi (2026-12-09):** dokumen ini adalah rancangan. Kondisi kode terverifikasi ada di [`docs/system-analysis/`](../system-analysis/SYSTEM_ANALYSIS.md): 34 kode modul dalam 33 crate `mod-*` (Blog berbagi `mod-website`, LPPM berbagi `mod-qa`), gateway bernama `postren-server`, registry modul memakai entitlement tersimpan (bukan "Transactional Domain Hooks"), dan interaksi lintas modul lewat trait/hook `postren-core` + outbox. Bila bertentangan, ikuti kode.

---

## 1. Diagram Arsitektur Ekosistem

```mermaid
flowchart TB
    subgraph MonorepoClients["Lapisan Client (Turborepo + Bun Monorepo)"]
        WebApp["apps/web: Desktop & Browser Web (GRATIS)\nSvelteKit 5 + Tailwind v4 + SSR Website/Blog"]
        MobApp["apps/mobile: Mobile Android & iOS (BERBAYAR)\nReact Native + Expo + SecureStore + Push"]
        MobWL["EAS Build White-Label Pipeline\n(Custom Branding APK/AAB & IPA per Institusi)"]
        Shared["packages/api-client & shared-schemas\n(OpenAPI TypeScript SDK + Zod v4)"]
        WebApp --> Shared
        MobApp --> Shared
        MobWL -. "app.config.ts + Brand Assets" .-> MobApp
    end

    subgraph Backend["Postren Backend (Rust Binary: postren-api)"]
        direction TB
        Guards["Axum Middleware Stack\n(JWT Auth, Context Switcher, Client Platform Entitlement, Module Guard)"]
        Registry["Module Registry & Dependency Resolver\n(34 Kode Modul Pasang-Lepas ala Odoo)"]
        Bus["In-Process Transactional Domain Hooks\n(Jembatan Otomatis POS <-> Inventory <-> Accounting, HR <-> Payroll)"]
        Worker["Async Worker (Tokio + Redis)\n(Payroll Batch, Recurring Invoice, PDF Sign, Push/WA)"]
        Guards --> Registry --> Bus
        Worker --> Bus
    end

    subgraph DataLayer["Lapisan Penyimpanan & Layanan"]
        PG[("PostgreSQL 17\n(SQLx + Row-Level Security)")]
        Redis[("Redis 7+\n(Cache Modul Aktif, Sesi, Queue)")]
        S3[("S3 / MinIO\n(Bucket Privat Dokumen & Bucket Publik CMS)")]
    end

    Shared <-->|"HTTPS JSON REST"| Guards
    Bus --> PG
    Guards <--> Redis
    Worker <--> Redis
    Bus --> S3
```

---

## 2. Struktur Monorepo Multi-Crate & Shared Packages (Clean & Reusable)

Untuk menjamin batas isolasi kompilasi yang tegas di antara **30 modul**, mencegah duplikasi kode, dan mempercepat kompilasi inkremental, `backend/` disusun sebagai **Cargo Workspace Multi-Crate** dan `frontend/` sebagai **Bun + Turborepo Shared Packages**:

```text
postren/
├── backend/                        # Cargo Workspace (Rust 2024, global allocator: mimalloc)
│   ├── Cargo.toml                  # Workspace root + feature flags kompilasi modul opsional
│   ├── migrations/                 # Migrasi skema PostgreSQL berurutan (SQLx)
│   ├── bins/
│   │   └── postren-server/         # Entrypoint binary tunggal (--mode=all|api|worker, --profile=lite|scale)
│   └── crates/
│       ├── postren-core/           # Auth, Users, Yayasan/Lembaga, ModuleRegistry, Moka L1 Cache, RBAC
│       ├── postren-shared/         # Reusable Engines: SequenceNumber, PdfQrCard, TabularStream, Audit, Drivers
│       └── modules/                # 34 Crate Modul Independen (mod-invoicing, mod-wallet [Cashless Kartu+Sidik Jari & Tabungan], ..., mod-sign, mod-letters, mod-id-cards, mod-students [Buku Induk+PPDB], mod-academic [4 Rumpun+SIAKAD], mod-teaching-modules, mod-repository, mod-journal, ..., mod-lppm)
│                                   # Dilarang saling mengimpor internal crate lain tanpa deklarasi depends_on!
├── services/                       # Sidecar & Local Nodes Opsional (hanya nyala jika fitur terkait dipakai)
│   ├── face-recognition/           # Python + ONNX Runtime (deteksi multi-wajah group photo)
│   ├── cbt-lan-node/               # Binary ringan Rust + SQLite untuk ujian CBT Offline-First di LAN lab
│   ├── neofeeder-bridge/           # Agen jembatan ringan Rust untuk server Neo Feeder lokal/VPN kampus
│   └── pos-hardware-bridge/        # Binary Rust lokal di PC kasir (WebSocket localhost: USB Fingerprint, RFID, Thermal Printer)
├── frontend/                       # Monorepo Frontend & Mobile (Bun + Turborepo + Biome)
│   ├── apps/
│   │   ├── web/                    # Desktop Web Browser GRATIS (SvelteKit 5, lazy-loaded module routes)
│   │   ├── mobile/                 # Mobile Android & iOS BERBAYAR (Expo, FlashList, White-Label ready)
│   │   └── fumadocs/               # Situs dokumentasi
│   └── packages/                   # Pustaka Reusable Bersama (0 Duplikasi Logika Web & Mobile)
│       ├── config/                 # Konfigurasi TypeScript bersama (@postren/config)
│       ├── api-client/             # SDK HTTP & tipe hasil generasi otomatis OpenAPI Rust (@postren/api-client)
│       ├── schemas/                # Validasi form Zod v4 bersama (@postren/schemas)
│       ├── i18n-terms/             # Kamus terminologi dinamis 4 rumpun lembaga (@postren/i18n-terms)
│       └── ui/                     # Komponen UI reusable & Virtualized DataTable (@postren/ui)
├── infra/                          # Profil Docker Compose (lite hemat RAM & scale HA) + skrip EAS
└── docs/                           # Dokumentasi rekayasa sistem
```

---

## 3. Cara Kerja Mesin Modular & Infrastruktur Adaptif Hemat Sumber Daya

1. **Dual-Layer Module Toggle (Compile-Time + Runtime Zero-Overhead):**
   - Setiap crate `mod-*` mendaftarkan `ModuleManifest` (`code`, `depends_on`, `routes`, `cron_jobs`).
   - Status modul aktif per tenant disimpan di memori **L1 `Moka` TinyLFU** (`< 100 ns`). Saat suatu modul berstatus `OFF` pada tenant: route API ditolak instan di memori tanpa kueri DB, *cron scheduler* melewati modul tersebut (**0 CPU**), dan antarmuka Web/Mobile tidak pernah mengunduh chunk JS modul tersebut (**0 RAM/Bandwidth**).
2. **Infrastruktur Pluggable Dua Profil (`lite` vs `scale`):**
   - `postren-shared` mengabstraksi cache L2, antrean job, dan penyimpanan berkas ke dalam trait (`CacheDriver`, `JobQueueDriver`, `StorageDriver`).
   - **Profil `lite` (Ultra-Lean):** Cukup **1 binary `postren-server` + PostgreSQL** (`Moka` L1 + PG `LISTEN/NOTIFY` + antrean PG `FOR UPDATE SKIP LOCKED` + disk lokal). Sangat irit memori (< 300 MB RAM untuk aplikasi) tanpa perlu menjalankan Redis maupun MinIO.
   - **Profil `scale` (Cloud SaaS / Kampus Besar):** Mengaktifkan driver **Redis** (distribusi cache & antrean lintas node) + **S3/R2/MinIO** + **`PgBouncer`** untuk ribuan koneksi serentak.
3. **Jembatan Transaksional Lintas Modul (*Transactional Domain Hooks*):**
   - Modul tidak mengunci satu sama lain secara kaku: saat `mod-pos` memfinalisasi pesanan, `ModuleRegistry` memanggil hook `mod-inventory` (potong stok) dan `mod-accounting` (jurnal) di dalam transaksi `PgTransaction` yang sama **hanya apabila** modul-modul tersebut berstatus `ON` pada lembaga terkait.

---

## 4. Arsitektur Antarmuka, Gating Mobile Berbayar, & *Custom Branding*

### 4.1 Pemisahan Kebijakan Desktop Web vs Mobile Native
```mermaid
sequenceDiagram
    participant Client as Client (Web Browser / Expo Mobile)
    participant Guard as ClientEntitlementGuard (Axum)
    participant DB as Cache / Database Langganan

    Client->>Guard: Request API + JWT + Header X-Client-Platform
    alt X-Client-Platform == "web" (Desktop / Mobile Browser)
        Guard->>DB: Cek kuota modul aktif (One-App-Free / Paket Cloud Modul)
        Guard-->>Client: Izinkan akses (UI Web Gratis)
    else X-Client-Platform == "android" | "ios"
        Guard->>DB: Cek workspace.mobile_access_enabled
        alt Belum Berlangganan Mobile App
            Guard-->>Client: 402/403 MOBILE_SUBSCRIPTION_REQUIRED
        else Sudah Berlangganan Mobile App
            opt Jika menggunakan Custom Branding App (X-Brand-App-Id ada)
                Guard->>DB: Pastikan X-Brand-App-Id cocok dengan Yayasan/Lembaga konteks
            end
            Guard-->>Client: Izinkan akses penuh fitur Mobile Native
        end
    end
```

### 4.2 Arsitektur *Custom Branding Mobile App* (Expo White-Label)
1. Satu basis kode `frontend/apps/mobile` melayani baik aplikasi umum **Postren Mobile** maupun puluhan aplikasi **Custom Branding** milik klien Yayasan/Lembaga.
2. Berkas `app.config.ts` pada Expo membaca variabel `BRAND_TENANT_SLUG` saat proses kompilasi di **EAS Build** untuk mengambil manifes merek institusi (nama aplikasi, `ios.bundleIdentifier`, `android.package`, ikon resolusi tinggi, layar pemuatan/*splash*, skema warna primer, kunci FCM/APNs institusi, dan URL ruang kerja terkunci).
3. Ketika aplikasi *white-label* dibuka oleh Wali Santri atau Guru, aplikasi otomatis menampilkan logo institusi tersebut dan langsung mengunci login ke ruang kerja Yayasan/Lembaga pemesan.

---

## 5. Multi-Tenancy Yayasan & Lembaga (`STANDALONE`, `MANAGED`, `AFFILIATED`)

- Seluruh tabel modul menyertakan `institution_id` (dan `foundation_id` untuk modul tingkat Yayasan seperti konsolidasi `Accounting`, `Approvals` SK pusat, atau `Website` Yayasan) yang ditegakkan bersama **PostgreSQL Row-Level Security (RLS)**.
- Perpindahan status lembaga dari `STANDALONE` ke `MANAGED` atau `AFFILIATED` tidak perlu memigrasikan rekaman transaksi modul yang sudah ada.
