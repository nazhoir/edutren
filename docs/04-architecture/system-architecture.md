# Arsitektur Sistem (System Architecture) — Edutren

Dokumen ini menjelaskan arsitektur Edutren **sebagaimana kode saat ini** (2026-12-19), dengan tanda eksplisit untuk
bagian yang masih target. Bila dokumen ini bertentangan dengan kode, kode yang benar dan dokumen harus diperbaiki.
Sumber rinci: [`docs/system-analysis/`](../system-analysis/SYSTEM_ANALYSIS.md).

Model produk mengikat (K-67): satu instalasi berisi satu ruang kerja, yaitu satu Yayasan beserta lembaga di bawahnya,
atau satu lembaga mandiri. Semua modul gratis. Aplikasi mobile resmi gratis. White-label berbayar.

---

## 1. Komponen dan Batas

```mermaid
flowchart TB
    subgraph Clients["Klien"]
        Web["apps/web — SvelteKit 5 (GRATIS)"]
        MobOff["apps/mobile — Expo, aplikasi resmi (GRATIS)"]
        MobWL["Aplikasi white-label — dibangun per merek (BERBAYAR)"]
    end

    subgraph Server["Proses edutren-server (binary Rust, Axum 0.8)"]
        direction TB
        Gate["Middleware: autentikasi JWT, konteks ruang kerja,<br/>penjaga modul (MODULE_NOT_ENABLED), merek (BRAND_TENANT_MISMATCH)"]
        Core["edutren-core — auth, organisasi, registry modul, RBAC, audit"]
        Mods["36 kode modul di 35 crate mod-*<br/>(EMBEDDED: dilink ke binary)"]
        Gate --> Core --> Mods
    end

    Sidecar["module-host — sidecar PROCESS / CONTAINER"]
    Remote["Node REMOTE — modul di server lain"]
    Agent["edutren-agent — soket Unix, 7 operasi tetap"]
    License["edutren-license — verifikasi token lisensi v4.public luring"]

    PG[("PostgreSQL 17<br/>skema core_* dan m_&lt;modul&gt;, RLS")]

    Web -->|HTTPS JSON| Gate
    MobOff -->|HTTPS JSON| Gate
    MobWL -->|HTTPS JSON + X-Brand-App-Id| Gate
    Mods -.->|penempatan PROCESS/CONTAINER| Sidecar
    Mods -.->|penempatan REMOTE| Remote
    Core -.->|instal, mulai, hentikan| Agent
    Core -->|SQLx runtime query| PG
    Mods -->|SQLx runtime query| PG
```

Catatan:
- **Tidak ada Redis dan tidak ada S3/MinIO** di backend. Cache status merek dan modul ada di proses (`moka`, pada
  `backend/crates/edutren-core/Cargo.toml`). Penyimpanan berkas belum terpusat (lihat §5).
- `edutren-license` adalah alat baris perintah, bukan bagian dari proses server. Ia memverifikasi token lisensi tanpa
  basis data dan tanpa jaringan.

---

## 2. Struktur Repositori (kode saat ini)

```text
edutren-platform/
├── backend/                      Cargo workspace (Rust edition 2024)
│   ├── bins/
│   │   ├── edutren-server/       gateway: API, mode migrate dan seed
│   │   ├── edutren-agent/        agen lokal: soket Unix, 7 operasi
│   │   └── edutren-license/      pemeriksa token lisensi v4.public
│   ├── crates/
│   │   ├── edutren-core/         auth, org, registry, placement, migrasi modul, SSO, arsip, domain
│   │   ├── edutren-shared/       tipe bersama, AppError, respons berhalaman
│   │   ├── module-host/          host sidecar untuk modul PROCESS/CONTAINER
│   │   └── modules/mod-*/        35 crate modul (36 kode modul; mod-website melayani Blog,
│   │                             mod-qa melayani LPPM)
│   ├── services/                 4 crate sidecar (pos-hardware-bridge, cbt-lan-node,
│   │                             face-recognition, neofeeder-bridge): berisi logika, belum ada binary
│   ├── migrations/               migrasi inti (core_*) dan migrasi modul di core_module_migrations
│   └── tests/                    tenant, authz
├── frontend/
│   ├── apps/web/                 SvelteKit 5
│   ├── apps/mobile/              Expo (standalone, bukan workspace Bun)
│   └── packages/                 api-client, schemas, i18n-terms, ui, config
├── infra/                        Podman dev, unit systemd, docker-compose, skrip instalasi
└── docs/
```

---

## 3. Mode Proses Gateway

Mode dipilih lewat variabel `APP_MODE` (`backend/crates/edutren-core/src/config.rs`):

| `APP_MODE` | Perilaku |
|---|---|
| *(kosong)* atau `all` | API dan worker dalam satu proses (default). |
| `api` | Hanya API. |
| `worker` | Hanya worker (antrean outbox dan scheduler). |
| `migrate` | Menjalankan migrasi lalu keluar. |
| `seed` | Mengisi data awal idempoten lalu keluar. |

Tidak ada flag `--profile` dan tidak ada profil runtime terpisah. Konfigurasi lama `APP_PROFILE` sudah dihapus.

---

## 4. Penempatan Modul

Setiap modul dijalankan dengan salah satu dari empat penempatan. Penempatan disimpan di `core_module_placements`
dan dibaca oleh `backend/crates/edutren-core/src/module_placement.rs`.

| Penempatan | Lokasi eksekusi | Kapan dipakai |
|---|---|---|
| `EMBEDDED` | Dalam proses `edutren-server` | Modul bawaan. |
| `PROCESS` | Sidecar lokal lewat `module-host` | Modul yang harus diisolasi proses. |
| `CONTAINER` | Container (Podman atau Docker) | Modul yang memerlukan lingkungan terpisah. |
| `REMOTE` | Node di server lain | Pemisahan server (K-67). |

Status target: driver `CONTAINER` dan node `REMOTE` belum teruji end-to-end (F3.07, F3.10).

Modul dapat dipasang dan dicopot tanpa restart lewat paket `.pmod` bertanda tangan Ed25519
(`EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY`). Modul yang sudah berdata hanya dapat dinonaktifkan (K-67, F2.01).

---

## 5. Penyimpanan

- **Basis data**: PostgreSQL 17. Tabel inti berada di `public` dengan awalan `core_`; tabel modul berada di skema
  `m_<modul>` (`MODULE_SCHEMAS` di `backend/crates/edutren-core/src/db.rs`). Tabel ber-tenant dilindungi RLS dengan
  `FORCE`, dan konteks tenant dibawa per koneksi dari token.
- **Berkas**: belum ada penyimpanan berkas terpusat.
  - `core_person_documents.file_key` dan `repo_item_files.file_key` hanya menyimpan kunci teks. Tidak ditemukan kode yang
    menulis atau membaca berkas di belakang kunci itu.
  - `mod_sign_documents.pdf_bytes` menyimpan PDF yang sudah ditandatangani langsung di basis data.
  - Target: penyimpanan privat dengan tautan sementara 10 menit, terpisah dari aset publik (NFR-SEC-04, F1.06).
- **Antrean dan jadwal**: tabel outbox dan scheduler di PostgreSQL, dengan `FOR UPDATE SKIP LOCKED`.
  `LISTEN/NOTIFY` dipakai di `registry.rs`.

---

## 6. Integritas dan Keamanan Runtime

- **Penjaga modul**: panggilan ke modul yang belum terpasang ditolak dengan `403 MODULE_NOT_ENABLED`
  (`backend/crates/edutren-core/src/middleware.rs`).
- **Merek**: aplikasi white-label mengirim `X-Client-Platform` dan `X-Brand-App-Id`. Merek harus cocok dengan merek
  ruang kerja (`BRAND_TENANT_MISMATCH`). Aplikasi resmi tidak mengirim header merek dan tidak diperiksa langganannya
  (K-67).
- **Otorisasi tulis**: 221 endpoint tulis ber-guard izin dan teraudit (`check_endpoint_guards.py`). Empat endpoint masih
  menerima token tanpa pembatasan scope (`/invoicing/{id}/gateway-charge`, `/invoicing/parent-invoices`,
  `/invoicing/parent-invoices/{id}/pay`, `/letters/`), tercatat sebagai hutang F1.02.
- **Audit**: `core_audit_logs` hanya menerima penambahan. Trigger `trg_audit_logs_append_only` menolak `UPDATE` dan
  `DELETE` (migrasi `20261207000010_gap_fixes.sql`).
- **Alokasi memori**: `mimalloc` sebagai global allocator (`backend/bins/edutren-server/src/main.rs`).

---

## 7. Ruang Kerja (K-67)

- **Satu instalasi = satu ruang kerja**: satu Yayasan (lembaga di bawahnya tanpa batas, `MANAGED`) atau satu lembaga
  mandiri (`STANDALONE`). Pada instalasi Yayasan seluruh data terikat ke Yayasan.
- `governance_mode` hanya berisi `MANAGED` atau `STANDALONE`. Mode `AFFILIATED` dan tautan antar-instalasi sudah
  dihapus.
- Lembaga keluar dari Yayasan lewat ekspor arsip, lalu impor ke instalasi mandiri baru (F2.03–F2.04). Lembaga mandiri
  bergabung ke Yayasan lewat impor arsip (F2.11).
- Tabel ber-tenant menyertakan `scope_type` dan `scope_id` (Yayasan atau lembaga).

---

## 8. Antarmuka Klien

- **Web**: SvelteKit 5 dengan rute modul dimuat lazy (`frontend/apps/web`).
- **Mobile resmi**: Expo, token sesi di penyimpanan aman perangkat (`expo-secure-store`). Login tanpa header merek
  tidak memeriksa langganan.
- **White-label**: satu basis kode `frontend/apps/mobile`. Merek dipasang lewat `app.config.ts` saat build
  (`BRAND_TENANT_SLUG`). Pipeline build merek belum ada (F2.09, F5.04).
- **Kontrak API**: spesifikasi OpenAPI dihasilkan dari kode (`utoipa`), dan paket `frontend/packages/api-client`
  berisi klien yang dibangkitkan dari spesifikasi itu.

---

## 9. Yang Belum Ada (Target)

| Item | Tugas |
|---|---|
| Penyimpanan berkas privat dan tautan sementara | F1.06 |
| Driver CONTAINER dan node REMOTE teruji end-to-end | F3.07, F3.10 |
| Penghapusan FK dan impor lintas modul (85 FK, 15 impor crate) | F3.01–F3.03 |
| Partisi tabel masif, materialized view, PgBouncer | F6.06 |
| Virtualisasi tabel mobile dan pipeline build merek | F5.04, F5.05 |
| Empat endpoint tanpa pembatasan scope token | F1.02 |
