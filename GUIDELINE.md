# Guideline Pengembangan Edutren

Panduan mengikat untuk setiap perubahan di repo ini. **Revisi 2 (2026-12-09)**: ditulis ulang setelah audit kode (`docs/system-analysis/`) karena revisi sebelumnya memuat klaim yang tidak sesuai kode (jumlah crate, prefiks tabel, mekanisme hook lintas modul, OpenAPI modul, masking terpusat, klien API hasil generate, jalur rilis Windows).

Setiap aturan di sini diverifikasi terhadap kode. Bila kode **belum** memenuhi aturan, hal itu dicatat di §15 beserta tugas perbaikannya; jangan menganggap aturan sebagai deskripsi kondisi aktual.

- Pintu masuk untuk AI agent: [`AGENTS.md`](./AGENTS.md).
- Rencana pelaksanaan: [`docs/implementation-plan/`](./docs/implementation-plan/README.md).
- Standar teknis rinci dengan templat kode: [`docs/implementation-plan/02-ENGINEERING-STANDARDS.md`](./docs/implementation-plan/02-ENGINEERING-STANDARDS.md).

## 1. Urutan Sumber Kebenaran

1. **Kode dan skema database** adalah fakta.
2. **Keputusan pemilik produk** di [`docs/implementation-plan/DECISIONS.md`](./docs/implementation-plan/DECISIONS.md).
3. **GUIDELINE.md** (dokumen ini) dan **02-ENGINEERING-STANDARDS.md** untuk aturan.
4. **Rancangan** di `docs/system-analysis/08…11` dan rincian tugas di `docs/system-analysis/TASKS.md`.
5. Dokumen produk lama (`docs/01-business` … `docs/07-deployment`, `docs/00 REFERENCE`) sebagai konteks; beberapa isinya sudah tidak sesuai kode (lihat audit).

Bila dua sumber bertentangan, ikuti urutan di atas lalu **perbaiki sumber yang salah** dalam pekerjaan yang sama.

## 2. Prinsip

1. **Traceability**: setiap pekerjaan punya task file di `docs/` (§14) dan terhubung ke paket kerja `WP-x.y` / tugas `T-xxx`.
2. **Consistency**: dokumentasi sama dengan kode; bila berbeda, perbaiki yang salah, jangan diamkan.
3. **Accountability**: progres, kendala, keputusan, dan sisa pekerjaan dicatat apa adanya; tidak menulis "sudah diuji" tanpa menjalankan perintahnya.
4. **Smallest complete change**: perbaiki akar masalah di satu tempat; jangan menambah abstraksi/opsi yang tidak diminta; jangan meninggalkan caller, test, atau fixture yang rusak.
5. **Keamanan dulu**: perubahan yang menyentuh endpoint tulis wajib memenuhi §5.1–§5.4 sejak sekarang, termasuk saat memperbaiki hal lain di berkas yang sama.

## 3. Struktur Repo (aktual, terverifikasi 2026-12-09)

```
backend/                         Cargo workspace (edition 2024, resolver 2)
  bins/edutren-server/           gateway HTTP (Axum), installer Linux (installer.rs), migrasi saat start
  crates/edutren-core/           auth, org, apps (katalog), domains, registry, middleware, idempotency,
                                 module_host (sidecar), module_artifacts, module_placement, db
  crates/edutren-shared/         AppError, ApiResponse, ModuleCode/ModuleManifest, MODULE_ROUTES,
                                 sequence, pdf_qr, tabular, approval (ApprovalBridge), audit, money
  crates/module-host/            biner sidecar per layanan (src/bin/edutren-mod-*.rs, 33 biner)
  crates/modules/mod-*/          35 crate modul (36 ModuleCode; blog berbagi mod-website, lppm berbagi mod-qa)
  services/                      4 sidecar perangkat: pos-hardware-bridge, cbt-lan-node, face-recognition,
                                 neofeeder-bridge (kerangka, ±508 baris total)
  migrations/                    36 file SQL bernomor (terakhir: 20261209000240_module_placements.sql)
frontend/                        Bun workspace + Turborepo
  apps/web/                      SvelteKit 5 (adapter-node), 14 route
  apps/fumadocs/                 dokumentasi (TanStack Start + Fumadocs)
  apps/mobile/                   Expo standalone (bun.lock sendiri, BUKAN anggota workspace), 9 layar
  packages/{api-client,schemas,i18n-terms,ui,config}
infra/                           compose dev/self-hosted/SaaS, Dockerfile.backend/web, loadtest, skrip
docs/                            dokumen produk/teknis, task file, system-analysis/, implementation-plan/
tools/analysis/                  alat audit yang dapat diulang (inventaris endpoint, FK lintas modul, lint DB, diagram)
AGENTS.md CLAUDE.md DESIGN.md GLOSARIUM.md GUIDELINE.md   dokumen root
```

Struktur target dan rencana perpindahan: [`01-TARGET-STRUCTURE.md`](./docs/implementation-plan/01-TARGET-STRUCTURE.md).

Sejak WP-0.1 folder ini adalah git repository dengan commit awal `5360b78`; `.gitignore` root aktif dan artefak besar disimpan di luar repo.

## 4. Platform Target

1. **Penerapan hanya Linux Ubuntu dan Debian** (keputusan D-11). Distro utama: Ubuntu 24.04 LTS, Ubuntu 26.04 LTS, Debian 13. Warisan: Ubuntu 22.04, Debian 12 (tanpa runner container).
2. Jalur pemasangan resmi: `edutren-server install` (systemd + PostgreSQL dari apt), yang akan digantikan paket `.deb` (WP-4.3).
3. `infra/install.ps1`, bundel `dist/edutren-installer.zip`, dan Compose self-hosted adalah **alat pengembangan/demo**, bukan jalur dukungan.
4. Mesin pengembang boleh Windows; biner rilis dibangun untuk Linux (target glibc baseline distro terlama yang didukung, atau musl).

## 5. Backend (Rust)

### 5.1 Otorisasi (wajib pada setiap endpoint tulis)
1. Setiap handler yang mengubah data memanggil pemeriksaan peran/izin **di baris awal** (`require_permission` dari `edutren-core/src/permissions.rs`, tersedia sejak WP-1.1; `require_roles` tetap dipakai untuk pemeriksaan peran khusus).
2. Konteks portal (`Guardian`, `Student`) tidak boleh menjangkau endpoint staf.
3. Identitas pelaku diambil dari token (`auth.user_id`, orang yang terikat), **bukan** dari body (`student_id`, `employee_id` untuk aksi swalayan).
4. Approval: pengaju tidak boleh menyetujui permintaannya sendiri; request wajib berkategori.

### 5.2 Isolasi tenant (wajib pada setiap query)
1. Setiap `SELECT/UPDATE/DELETE` pada tabel ber-scope memuat `scope_type = $ AND scope_id = $` (atau `JOIN` ke induk ber-scope). Tidak ada pengecualian "baris baru dibuat" untuk query yang menerima ID dari klien.
2. Penulisan dilakukan dalam `begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id)`.
3. Jangan percaya `tenant_id`/`scope_id` dari body; scope selalu dari `auth.active_module_scope()`.
4. RLS adalah lapis kedua, **bukan** pengganti §5.2.1. Sejak WP-1.5 RLS aktif: koneksi aplikasi memakai role `edutren_app` (non-owner, `NOBYPASSRLS`) dan setiap tabel ber-RLS memakai `FORCE`. Konteks tenant diisi per koneksi dari token (`tenant_scope` → GUC `app.current_*`); bypass hanya untuk rute publik yang memang publik (`public_scope`) dan `begin_system_tx` yang disengaja.

### 5.3 Audit
Setiap endpoint tulis mencatat `AuditRecorder::record` di transaksi yang sama (pelaku, entitas, before/after, IP).

### 5.4 Batas modul
1. Crate `mod-a` hanya boleh bergantung pada crate `mod-b` bila `mod-b` adalah dependensi **keras** di manifest modul `mod-a`.
2. Dilarang `SELECT/INSERT/UPDATE` ke tabel milik modul lain; gunakan fungsi publik/port modul pemilik (sampai `edutren-module-sdk` tersedia: fungsi `pub` di crate modul pemilik, seperti `mod_invoicing::record_payment`).
3. Dilarang menambah FK baru ke tabel modul lain; referensi orang memakai `core_persons.id` (`person_id`).
4. **Tidak ada** mekanisme trait/hook lintas modul di `edutren-core` saat ini (klaim revisi lama keliru); rancangannya ada di `09-module-manifest-spec.md` (ports, events).

### 5.5 Umum
1. Galat lewat `AppError`; validasi domain: `AppError::validation(code, Some(rule_ref) | None, pesan, field_errors)`.
2. Dilarang `.unwrap()`/`.expect()` di handler/service/repository.
3. Uang `i64`/`BIGINT` bernama `*_minor`. Dilarang `f32`/`f64` untuk uang, termasuk di DTO.
4. Dilarang query di dalam loop (N+1); gunakan `UNNEST`, `JOIN`, `JSON_AGG`.
5. Daftar transaksi memakai paginasi keyset (UUIDv7), bukan `OFFSET` dan bukan `LIMIT` tetap tanpa kursor.
6. Pekerjaan CPU-berat (PDF, hashing) di `tokio::task::spawn_blocking`.
7. `cargo fmt --all` dan `cargo clippy --workspace --all-targets -- -D warnings` bersih.
8. Operasi yang mengubah status harus atomik: baca dengan `FOR UPDATE` atau `UPDATE ... WHERE status = <lama>` lalu periksa `rows_affected`.

## 6. Database & Migrasi

1. Migrasi = file SQL di `backend/migrations/` dengan pola `YYYYMMDDNNNNNN_nama_singkat.sql`. Nomor tidak dipakai ulang. Terakhir: `20261210000011_rls_app_role.sql`; migrasi baru mulai `20261210000012`.
2. **Migrasi yang sudah ada tidak pernah diedit.** Perubahan = migrasi baru (expand → migrate → contract).
3. Non-destruktif: jangan menghapus kolom/data tanpa tugas terpisah dan persetujuan.
4. Migrasi berjalan otomatis saat start (`sqlx::migrate!`, `main.rs:72`). Hanya migrasi: `APP_MODE=migrate cargo run --quiet --bin edutren-server` (PowerShell: `$env:APP_MODE='migrate'; cargo run --quiet --bin edutren-server`).
5. Prefiks tabel **aktual**: `core_` (inti), `mod_` (modul keuangan/SDM/tata kelola/operasional), `edu_`, `cur_`, `grd_`, `rpt_` (akademik/asrama), `lms_`, `cbt_`, `bk_`, `saf_`, `ind_`, `lib_`, `pt_`, `pddikti_`, `repo_`, `jrn_`, `qa_`, `lppm_`, `cms_`. Target: skema PostgreSQL per modul `m_<modul>` (WP-5.3). Prefiks `hr_/gov_/fin_/inv_/pos_` di revisi lama tidak pernah dipakai.
6. Tabel ber-tenant: kolom `scope_type`, `scope_id`, `ENABLE` + kebijakan `edutren_scope_allowed` + `FORCE ROW LEVEL SECURITY` (WP-1.5). Tabel ber-scope baru wajib mengikuti pola ini; `tools/analysis/db_lint.py` gagal bila RLS tidak dipasang.
7. Invarian bersyarat ditegakkan di database (partial unique index, `EXCLUDE`, trigger). Saat mengubah beberapa baris yang tunduk pada index tersebut dalam satu transaksi, lakukan dua langkah (nonaktifkan semua → aktifkan target).
8. Setelah menambah migrasi: pastikan `_sqlx_migrations` mencatat versi baru `success = true` dan uji endpoint terkait.
9. Perubahan skema yang mengubah kontrak API wajib disertai update DTO, skema Zod (`@edutren/schemas`), klien (`@edutren/api-client`), dan OpenAPI.
10. Lingkungan pengembang saat ini: PostgreSQL di container `edutren-db` (host `5434` → `5432`). `backend/.env.example` masih memakai `localhost:5432`; sesuaikan `.env` lokal.

## 7. API

1. Prefix `/api/v1`. DTO memakai `snake_case` apa adanya.
2. Handler baru atau yang diubah **wajib** dianotasi utoipa dan didaftarkan ke OpenAPI. Kondisi aktual: hanya 34 handler inti terdokumentasi, **0 handler modul** (§15).
3. Galat memakai amplop `AppError` (kode mesin `UPPER_SNAKE`, `rule_ref`, pesan berbahasa Indonesia yang dapat ditampilkan). Jangan mengembalikan teks SQL/internal.
4. `Idempotency-Key` diwajibkan middleware untuk `POST` dengan akhiran `pay`, `topup`, `debit`, `auto-debit`, `save`, `withdraw`, `internal-transfer`, dan untuk `/expenses`, `/attendance`, `/pos` (`idempotency.rs: key_required`), hanya pada router `attendance`, `invoicing`, `wallet`, `pos`, `expenses`. Middleware tidak dipasang global.
5. Endpoint publik (tanpa token) harus eksplisit, minimal, terdaftar di dokumentasi dan dijaga test. Saat ini (terverifikasi di router): `/setup` (GET/POST), `/auth/login`, `/auth/refresh`, `/auth/activate`, `/auth/ppdb-register`, `/public/foundation-integration/verify`, `/public/domain-cookie`, `/public/websites/*`, `/public/repository/oai`, `/public/federation/{dataset}` (peer diautentikasi header `x-federation-peer`+`x-federation-key`), plus `public_mobile_brand`. `mod_sign::public_router()` (`/verify/{id}`, `/verify/{id}/check-file`) **belum dipasang** di gateway maupun sidecar, sehingga verifikasi dokumen bertanda tangan belum dapat diakses (lihat `docs/modules/sign.md` G-01).
6. Di middleware pada router yang di-`nest`, baca `axum::extract::OriginalUri` untuk aturan berbasis path.

## 8. Keamanan

1. Validasi input di batas kepercayaan (handler/DTO), bukan hanya di UI.
2. Rahasia (JWT secret, kredensial DB, kunci FCM/APNs) tidak boleh masuk repo atau log. Pada server: berkas root-only atau `LoadCredential=` systemd (WP-1.6/WP-4.2). `.env` lokal tidak di-commit.
3. Proses modul tidak boleh mewarisi environment gateway (`env_clear()`), tidak memegang `JWT_*_SECRET`, dan memakai kredensial DB per modul.
4. Masking data sensitif (NIK, IP, token) dilakukan lewat helper terpusat. Kondisi aktual: hanya ada di `mod-sign`; helper terpusat belum ada (§15).
5. Sesi web: cookie `HttpOnly; Secure; SameSite` dipasang server (target WP-1.7). Mobile: token hanya di `expo-secure-store` (sudah dipatuhi).
6. Tidak memasang soket daemon container ke gateway.

## 9. Error Handling & Logging

1. Satu jalur galat: `AppError` → JSON konsisten dengan status HTTP benar. Jangan `panic!` untuk kesalahan yang dapat dipulihkan.
2. Log memuat konteks (modul, request id, tenant) tanpa PII/rahasia.
3. Kegagalan startup yang tidak dapat dipulihkan (DB, migrasi) menghentikan proses.
4. Jangan menyimpulkan "berhasil" dari exit code saja; periksa respons/isi yang diharapkan.

## 10. Frontend Web & Docs

1. Svelte 5 Runes (`$state`, `$derived`, `$props`).
2. Panggilan HTTP lewat `@edutren/api-client` (**ditulis tangan**, belum dibangkitkan dari OpenAPI; pembangkitan direncanakan setelah OpenAPI modul lengkap), skema form `@edutren/schemas` (Zod v4), istilah `@edutren/i18n-terms`, komponen `@edutren/ui`.
3. Biome (`biome.json`: tab, kutip ganda). `bun run check` berjalan **dengan `--write`**; jangan dijalankan tanpa sengaja. Utang format lama (`bunx biome check .`) bukan regresi; perbaikan massal = tugas terpisah.
4. Naikkan dependency lewat `bun install`/`bun update`; commit `package.json` + `bun.lock` bersama.
5. Browser memakai path relatif `/api/v1`; SvelteKit memproksikan `/api/[...path]` ke `PUBLIC_API_BASE_URL_INTERNAL`. Jangan mematri URL absolut.
6. Form tidak boleh meminta UUID mentah dari pengguna; gunakan pemilih relasi (WP-8.1).
7. Setiap tampilan data punya state kosong, memuat, dan gagal (`EmptyState`, `LoadingState`, `ErrorState`) dan mengikuti `DESIGN.md` (aksesibilitas, target 44px, status berbasis teks).
8. Rilis web untuk Linux: unit `edutren-web.service` (installer) / paket `edutren-web` (WP-4.3). `infra/Dockerfile.web` untuk pengembangan dan SaaS.

## 11. Frontend Mobile (Expo)

1. `apps/mobile` standalone: `bun install` di dalamnya; tidak ada `package-lock.json`.
2. Versi `expo`, `expo-*`, `react`, `react-dom`, `react-native` mengikuti SDK: `bunx expo install <paket>`, verifikasi `bunx expo install --check`.
3. Peer `expo-router` (`expo-constants`, `expo-linking`, `react-native-safe-area-context`) sebagai dependency langsung.
4. Nama aplikasi, logo, warna tidak di-hardcode: diambil dari konfigurasi build (`app.config.ts`, `BRAND_TENANT_SLUG`) dan konfigurasi merek dari server. (`BrandThemeContext` yang disebut revisi lama **belum ada**.)
5. Token hanya di `expo-secure-store`.
6. Gate: `bun run check-types`, `bunx expo install --check`, `bunx expo-doctor`; perubahan runtime/bundling dibuktikan dengan `bunx expo export --platform android`.

## 12. Dependency & Versi

1. Pakai versi terbaru yang diterima peer/kompatibilitas resmi; kompatibilitas adalah syarat.
2. Pengecualian berlaku (periksa ulang sebelum mengubah): `typescript` 6.0.3 untuk web/ui/packages (`@sveltejs/kit@3.5.2` menerima `^6.0.0 || ^7.1.0`); `typescript` 7.0.2 di `apps/fumadocs`; `typescript ~6.0.3` di mobile (SDK Expo 58); `@babel/core` 7.x di mobile; `react`/`react-dom`/`react-native` mobile dikunci SDK.
3. Versi bersama di `catalog` root (`zod`, `typescript`, `varlock`); entri baru hanya bila ≥2 paket memakainya.
4. Dependency baru: alasan di task file, cek lisensi, cek apakah stdlib/platform cukup. Rust: tambahkan ke `[workspace.dependencies]`.

## 13. Gate Wajib

Backend (sesuai `.github/workflows/ci.yml`):
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `APP_MODE=migrate cargo run --quiet --bin edutren-server`

Frontend: `bun install --frozen-lockfile` (CI) / `bun install` (lokal); `bun run check-types`; `bun run test` (uji konformansi UI, T-264); `bun run build`; `cd apps/fumadocs && bunx tsc --noEmit`; mobile §11.6.

Audit ulang (wajib bila menyentuh endpoint/skema): `python tools/analysis/inventory.py`, `python tools/analysis/gen_inventory_md.py`, `python tools/analysis/check_endpoint_guards.py`, `python tools/analysis/fkscan.py`, `python tools/analysis/db_lint.py`; manifest: `python docs/system-analysis/specs/validate_manifests.py` (butuh `jsonschema`).

Aturan: jangan menulis "sudah diuji" bila perintah belum dijalankan; perbaikan bug menyertakan test regresi; bukti (perintah + hasil) dicatat di task file.

## 14. Workflow, Task File, dan Progres

1. Ikuti [`03-AGENT-WORKFLOW.md`](./docs/implementation-plan/03-AGENT-WORKFLOW.md): baca konteks → pilih WP → task file → implementasi → gate → catat → serah terima.
2. Task file: `docs/<UNIX_DETIK>_<NAMA_UPPER_SNAKE>.md`, unik, timestamp tidak diubah. Struktur wajib: Informasi Task (termasuk `WP` dan `T-xxx`), Deskripsi Permasalahan, Fitur/Target, Solusi & Rencana, Progress (Sudah/Belum Dikerjakan), Riwayat Pengerjaan (append-only, waktu ISO 8601 `+07:00`). Bagian tidak relevan ditulis "Tidak relevan" + alasan.
3. Satu task file per pekerjaan; lanjutan memperbarui task yang sama.
4. Perbarui `docs/implementation-plan/PROGRESS.md` (status WP), kolom Status di `TASKS.md`, dan `DECISIONS.md` bila ada keputusan.
5. `DESIGN.md` untuk arsitektur dan keputusan desain; `GLOSARIUM.md` untuk istilah; `GUIDELINE.md` untuk standar. Perbarui `docs/README.md` saat menambah dokumen yang perlu ditemukan.

## 15. Kondisi Aktual yang Melanggar Aturan (jangan diperbaiki di luar rencana)

Pelanggaran berikut **diketahui** dan dijadwalkan; perbaiki lewat WP terkait, bukan sambil lalu (kecuali pada baris yang memang sedang diubah, §2.5).

| Aturan | Kondisi aktual (terukur) | WP |
|---|---|---|
| §5.1 otorisasi | 178 dari 179 endpoint tulis modul ber-guard `require_permission` (sisa: endpoint publik verifikasi tanda tangan); tabel role→izin diuji identik dengan dokumen (WP-1.1, WP-1.2) | selesai WP-1.2; uji per endpoint menunggu T-023 |
| §5.2 isolasi | 125 pembacaan ulang tanpa predikat scope dibekukan di `tools/analysis/scope_debt.json`; RLS aktif (role `edutren_app` non-owner + `FORCE`, WP-1.5) | sebagian selesai WP-1.4/WP-1.5; sisa ditutup RLS |
| §5.3 audit | 6 dari 179 endpoint tulis mencatat audit | WP-2.4 |
| §5.4 batas modul | 6 crate modul saling mengimpor (employees→approvals/letters, expenses→approvals, letters→sign, pos→inventory/wallet, recruitment→employees, wallet→invoicing); 45 FK lintas modul; 21 tabel modul lain dibaca langsung — dibekukan di `tools/analysis/db_debt.json` (WP-0.5) | WP-5.3 |
| §5.5.3 uang | `fine_amount: f64` di DTO `mod-library` | WP-2.4 |
| §5.5.5 paginasi | `LIMIT 200` tanpa kursor di banyak daftar | WP-2.4 |
| §5.5.8 atomik | `record_payment` baca-lalu-tulis tanpa kunci; keputusan cuti tanpa kunci status | WP-2.2, WP-2.1 |
| §7.2 OpenAPI | 0 handler modul terdokumentasi | WP-3.1 |
| §8.2 rahasia | `.gitignore` root dan rotasi rahasia selesai (WP-0.1); kewaspadaan tetap: rahasia hanya di berkas terabaikan | selesai WP-0.1 |
| §8.3 proses modul | sidecar mewarisi seluruh environment gateway | WP-1.6 |
| §8.4 masking | hanya di `mod-sign` | WP-2.4 |
| §8.5 sesi | cookie dipasang JavaScript + fallback `localStorage` | WP-1.7 |
| §10.6 form | input UUID manual di `/modules/[code]` | WP-8.1 |
| §3 kebersihan | artefak besar (log, `taste.tar`, `dist/`, `frontend/edutren/`) dipindah/diarsipkan keluar repo (WP-0.1) | selesai WP-0.1 |

Rincian dan bukti: `docs/system-analysis/05-gap-and-recommendations.md` dan `07-endpoint-inventory.md`.
