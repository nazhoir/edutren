# Guideline Pengembangan Edutren

Panduan mengikat untuk setiap perubahan di repo ini. **Revisi 4 (2026-12-19)**: diselaraskan dengan pembersihan K-67 (federasi, status `AFFILIATED`, entitlement berbayar, dan kode demo dihapus) dan rencana baru F0–F7 (`docs/implementation-plan/`).

Setiap aturan di sini diverifikasi terhadap kode. Bila kode **belum** memenuhi aturan, hal itu dicatat di §15 beserta tugas perbaikannya; jangan menganggap aturan sebagai deskripsi kondisi aktual.

- Pintu masuk untuk AI agent: [`AGENTS.md`](./AGENTS.md).
- Rencana pelaksanaan: [`docs/implementation-plan/`](./docs/implementation-plan/README.md).
- Standar teknis rinci dengan templat kode: [`docs/implementation-plan/02-ENGINEERING-STANDARDS.md`](./docs/implementation-plan/02-ENGINEERING-STANDARDS.md).

## 1. Urutan Sumber Kebenaran

1. **Kode dan skema database** adalah fakta.
2. **Keputusan pemilik produk** di [`docs/implementation-plan/DECISIONS.md`](./docs/implementation-plan/DECISIONS.md).
3. **GUIDELINE.md** (dokumen ini) dan **02-ENGINEERING-STANDARDS.md** untuk aturan.
4. **Rencana** di `docs/implementation-plan/` (`00-MASTER-PLAN.md`, `TASKS.md`, `PROGRESS.md`) dan rancangan di `docs/system-analysis/08…11`.
5. Dokumen produk dan teknis (`docs/01-business` … `docs/07-deployment`, `docs/00 REFERENCE`, `docs/modules`). Dokumen ini sedang ditulis ulang dari kode (tugas F0.04–F0.10); sampai tugasnya DONE, verifikasi isinya ke kode.

Bila dua sumber bertentangan, ikuti urutan di atas lalu **perbaiki sumber yang salah** dalam pekerjaan yang sama.

## 2. Prinsip

1. **Traceability**: setiap pekerjaan punya task file di `docs/` (§14) dan terhubung ke tugas `F<fase>.<nomor>` di `docs/implementation-plan/TASKS.md`, atau ditandai sebagai permintaan pemilik di luar rencana.
2. **Consistency**: dokumentasi sama dengan kode; bila berbeda, perbaiki yang salah, jangan diamkan.
3. **Accountability**: progres, kendala, keputusan, dan sisa pekerjaan dicatat apa adanya; tidak menulis "sudah diuji" tanpa menjalankan perintahnya.
4. **Smallest complete change**: perbaiki akar masalah di satu tempat; jangan menambah abstraksi/opsi yang tidak diminta; jangan meninggalkan caller, test, atau fixture yang rusak.
5. **Keamanan dulu**: perubahan yang menyentuh endpoint tulis wajib memenuhi §5.1–§5.4 sejak sekarang, termasuk saat memperbaiki hal lain di berkas yang sama.

## 3. Struktur Repo (aktual, terverifikasi 2026-12-19)

```
backend/                         Cargo workspace (edition 2024, resolver 2)
  bins/edutren-server/           gateway HTTP (Axum), installer Linux (installer.rs), migrasi saat start
  bins/edutren-agent/            agen root (soket Unix, 7 operasi tetap) untuk pasang/copot modul
  bins/edutren-license/          CLI verifikasi token lisensi
  crates/edutren-core/           auth, org, apps (katalog), domains, registry, middleware, idempotency,
                                 module_host (sidecar), module_artifacts, module_placement, db, sso, mfa,
                                 sharing, archive, scheduler, notifications, numbering, license
  crates/edutren-shared/         AppError, ApiResponse, ModuleCode/ModuleManifest, MODULE_ROUTES,
                                 pdf_qr, tabular, approval (ApprovalBridge), audit, money, journal
  crates/module-host/            biner sidecar per layanan (src/bin/edutren-mod-*.rs, 36 biner + edutren-module-unit)
  crates/modules/mod-*/          38 crate modul, 63 ModuleCode (67 entri di module_manifests.json termasuk 4 platform);
                                 10 crate multi-modul (mis. mod-services: 11, mod-academic/mod-boarding: 4,
                                 mod-qa/mod-integrations: 3; mod-higher-ed memiliki manifest thesis)
  services/                      3 layanan perangkat: pos-hardware-bridge (berjalan), cbt-lan-node,
                                 neofeeder-bridge (kerangka)
  migrations/                    182 file SQL bernomor (terakhir: 20261230000156_guardians_transfers_assessment_rules.sql)
frontend/                        Bun workspace + Turborepo
  apps/web/                      SvelteKit 5 (adapter-node)
  packages/{api-client,schemas,i18n-terms,ui,config}
  (aplikasi mobile Expo berada di repo privat terpisah: ../edutren-mobile)
infra/                           skrip dev (dev-*.sh), bootstrap-linux.sh, compose self-hosted, docker/ (Dockerfile.backend/web), dev/,
                                 systemd/, postgres/, cloudflared/, loadtest/, scripts/build-module-artifacts.sh
docs/                            dokumen produk/teknis, tasks/ (task file <UNIX>_<NAMA>.md), system-analysis/, implementation-plan/, modules/
tools/analysis/ gen/ check/      fakta kode bersama, generator, dan gerbang (inventaris endpoint, FK lintas modul, lint DB)
AGENTS.md CLAUDE.md DESIGN.md GLOSARIUM.md GUIDELINE.md   dokumen root
```

Mesin penomoran ada di `edutren-core/src/numbering.rs` (bukan lagi `edutren-shared/src/sequence.rs`). Struktur target dan rencana perpindahan: [`01-TARGET-STRUCTURE.md`](./docs/implementation-plan/01-TARGET-STRUCTURE.md).

Repo ini terhubung ke remote `origin` (`https://github.com/nazhoir/edutren.git`); `.gitignore` root aktif dan artefak besar disimpan di luar repo.

## 4. Platform Target dan Model Instalasi

1. **Server produksi hanya Linux Ubuntu dan Debian** (D-11). Distro utama: Ubuntu 24.04 LTS, Ubuntu 26.04 LTS, Debian 13. Warisan: Ubuntu 22.04, Debian 12 (tanpa runner container).
2. **Dua jalur pemasangan resmi yang setara (K-67)**: (a) **biner**: `edutren-server install` (systemd + PostgreSQL dari apt), kelak dibungkus paket `.deb` (F6.03); (b) **image Docker** (`infra/docker/Dockerfile.backend`, `infra/docker/Dockerfile.web`, `infra/compose/docker-compose.selfhosted.yml`). Kelengkapan image (sidecar, node modul) dikerjakan F6.02.
3. **Satu instalasi = satu ruang kerja** (K-67): satu Yayasan atau satu lembaga mandiri. Lembaga di instalasi Yayasan selalu `MANAGED`; lembaga di instalasi sendiri `STANDALONE`. Modul tertentu dapat dipisah ke server lain (penempatan `REMOTE`, F3.07).
4. Lingkungan pengembang: Debian 13 + Podman rootless; Rust lewat `infra/dev/rust.sh`, web lewat `infra/dev/web.sh`, DB lewat `infra/dev/db-podman.sh` (AGENTS.md §6).

## 5. Backend (Rust)

### 5.1 Otorisasi (wajib pada setiap endpoint tulis)
1. Setiap handler yang mengubah data memanggil pemeriksaan peran/izin **di baris awal** (`require_permission` dari `edutren-core/src/permissions.rs`; `require_roles` untuk pemeriksaan peran khusus, K-57).
2. Konteks portal (`Guardian`, `Student`) tidak boleh menjangkau endpoint staf.
3. Identitas pelaku diambil dari token (`auth.user_id`, orang yang terikat), **bukan** dari body (`student_id`, `employee_id` untuk aksi swalayan).
4. Approval: pengaju tidak boleh menyetujui permintaannya sendiri; request wajib berkategori.

### 5.2 Isolasi tenant (wajib pada setiap query)
1. Setiap `SELECT/UPDATE/DELETE` pada tabel ber-scope memuat `scope_type = $ AND scope_id = $` (atau `JOIN` ke induk ber-scope). Tidak ada pengecualian "baris baru dibuat" untuk query yang menerima ID dari klien.
2. Penulisan dilakukan dalam `begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id)`.
3. Jangan percaya `tenant_id`/`scope_id` dari body; scope selalu dari `auth.active_module_scope()`.
4. RLS adalah lapis kedua, **bukan** pengganti §5.2.1. RLS aktif (D-09): koneksi aplikasi memakai role `edutren_app` (non-owner, `NOBYPASSRLS`) dan setiap tabel ber-RLS memakai `FORCE`. Konteks tenant diisi per koneksi dari token (`tenant_scope` → GUC `app.current_*`); bypass hanya untuk rute publik yang memang publik (`public_scope`) dan `begin_system_tx` yang disengaja.

### 5.3 Audit
Setiap endpoint tulis mencatat `AuditRecorder::record` di transaksi yang sama (pelaku, entitas, before/after, IP).

### 5.4 Batas modul
1. Crate `mod-a` hanya boleh bergantung pada crate `mod-b` bila `mod-b` adalah dependensi **keras** di manifest modul `mod-a`.
2. Dilarang `SELECT/INSERT/UPDATE` ke tabel milik modul lain; gunakan fungsi publik/port modul pemilik (fungsi `pub` di crate modul pemilik, mis. `mod_invoicing::record_payment`, atau port `people::*` di inti).
3. Dilarang menambah FK baru ke tabel modul lain; referensi orang memakai `core_persons.id` (`person_id`).
4. Komunikasi lintas modul lewat **port** (fungsi publik bertipe: `people::student_person`, `people::employee_in_scope`, `mod_academic::sync_external_score_tx`, `mod_approvals::request_status`, dll.) dan **outbox/event** (`<modul>.<entitas>.<kejadian>.v<n>`). Belum ada SDK modul terpisah; rancangan lengkap di `09-module-manifest-spec.md`.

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

1. Migrasi = file SQL di `backend/migrations/` dengan pola `YYYYMMDDNNNNNN_nama_singkat.sql`. Nomor tidak dipakai ulang. Migrasi baru memakai nomor berikutnya setelah berkas terakhir di folder itu (per 2026-12-30 terakhir `20261230000156_guardians_transfers_assessment_rules.sql`). Migrasi milik modul yang dipasang sebagai paket berada di `<EDUTREN_MODULES_DIR>/migrations/<modul>/` (K-32).
2. **Migrasi yang sudah ada tidak pernah diedit.** Perubahan = migrasi baru (expand → migrate → contract).
3. Non-destruktif: jangan menghapus kolom/data tanpa tugas terpisah dan persetujuan.
4. Migrasi berjalan otomatis saat start (`sqlx::migrate!`). Hanya migrasi: `APP_MODE=migrate cargo run --quiet --bin edutren-server` (host dev: `infra/dev/rust.sh env APP_MODE=migrate cargo run --quiet --bin edutren-server`).
5. Tabel modul berada di skema PostgreSQL per modul `m_<modul>` (D-09); `public` hanya `core_*`. Prefiks tabel **aktual** di dalam skema: `mod_` (keuangan/SDM/tata kelola/operasional), `hr_` (kepegawaian: jabatan, penugasan, mutasi, SK; migrasi `000033`, `000091`), `edu_`, `cur_`, `grd_`, `rpt_` (akademik/asrama), `lms_`, `cbt_`, `bk_`, `saf_`, `ind_`, `lib_`, `pt_`, `pddikti_`, `repo_`, `jrn_`, `qa_`, `lppm_`, `cms_`. Prefiks `gov_`, `fin_`, `inv_`, `pos_` tidak dipakai. Tabel baru memakai prefiks modulnya yang sudah ada.
6. Tabel ber-tenant: kolom `scope_type`, `scope_id`, `ENABLE` + kebijakan `edutren_scope_allowed` + `FORCE ROW LEVEL SECURITY`. Tabel ber-scope baru wajib mengikuti pola ini; `tools/check/db_lint.py` gagal bila RLS tidak dipasang.
7. Invarian bersyarat ditegakkan di database (partial unique index, `EXCLUDE`, trigger). Saat mengubah beberapa baris yang tunduk pada index tersebut dalam satu transaksi, lakukan dua langkah (nonaktifkan semua → aktifkan target).
8. Setelah menambah migrasi: pastikan `_sqlx_migrations` mencatat versi baru `success = true` dan uji endpoint terkait.
9. Perubahan skema yang mengubah kontrak API wajib disertai update DTO, skema Zod (`@edutren/schemas`), klien (`@edutren/api-client`), dan OpenAPI.
10. Lingkungan pengembang: PostgreSQL di container `edutren-db` (host `5434` → `5432`). `backend/.env` dibuat `infra/dev/env-write.sh`; jangan menyuntingnya manual.

## 7. API

1. Prefix `/api/v1`. DTO memakai `snake_case` apa adanya.
2. Handler baru atau yang diubah **wajib** dianotasi utoipa dan didaftarkan ke OpenAPI. OpenAPI per modul dibangkitkan `tools/gen/gen_module_openapi.py` (63 modul, 386 path; `--check` di CI) dan digabung di `/api/docs/openapi.json`.
3. Galat memakai amplop `AppError` (kode mesin `UPPER_SNAKE`, `rule_ref`, pesan berbahasa Indonesia yang dapat ditampilkan). Jangan mengembalikan teks SQL/internal.
4. `Idempotency-Key` diwajibkan middleware untuk `POST` dengan akhiran `pay`, `topup`, `debit`, `auto-debit`, `save`, `withdraw`, `internal-transfer`, dan untuk `/expenses`, `/attendance`, `/pos` (`idempotency.rs: key_required`), hanya pada router `attendance`, `invoicing`, `wallet`, `pos`, `expenses`. Middleware tidak dipasang global.
5. Endpoint publik (tanpa token) harus eksplisit, minimal, terdaftar di dokumentasi dan dijaga test. Saat ini (terverifikasi di router 2026-12-19): `/setup` (GET/POST), `/auth/login`, `/auth/refresh`, `/auth/activate`, `/auth/ppdb-register`, `/system/status` (hanya spanduk), `/internal/domain-ask` (dipanggil reverse proxy), dan di bawah `/public`: `/domain-cookie`, `/mobile-brand/{brand_slug}`, `/websites`, `/websites/{slug}`, `/websites/{slug}/posts[/{post_slug}]`, `/repository/oai`, `/repository/items`, `/journals`, `/payments/webhook` (tanda tangan HMAC), `/payments/receipts/{id}` (QR kuitansi), `/verify/{id}`, `/verify/{id}/check-file` (QR dokumen). Semua rute `/public` berjalan di `public_scope`.
6. Di middleware pada router yang di-`nest`, baca `axum::extract::OriginalUri` untuk aturan berbasis path.

## 8. Keamanan

1. Validasi input di batas kepercayaan (handler/DTO), bukan hanya di UI.
2. Rahasia (JWT secret, kredensial DB, kunci FCM/APNs) tidak boleh masuk repo atau log. Pada server: berkas root-only atau `LoadCredential=` systemd. Di `APP_ENV=production` rahasia bawaan dev ditolak saat start (`config.rs::production_config_issues`, F1.01). `.env` lokal tidak di-commit.
3. Proses modul tidak boleh mewarisi environment gateway (`env_clear()`), tidak memegang `JWT_*_SECRET`, dan memakai kredensial DB per modul (role `edutren_mod_<modul>`; belum lengkap: F3.05).
4. Masking data sensitif (NIK, IP, token) dilakukan lewat helper terpusat (`edutren-shared/src/pii.rs`, F1.06).
5. Sesi web: cookie `HttpOnly; Secure; SameSite` dipasang proksi server SvelteKit; token tidak dapat dibaca JavaScript. Mobile: token hanya di `expo-secure-store`.
6. Tidak memasang soket daemon container ke gateway.

## 9. Error Handling & Logging

1. Satu jalur galat: `AppError` → JSON konsisten dengan status HTTP benar. Jangan `panic!` untuk kesalahan yang dapat dipulihkan.
2. Log memuat konteks (modul, request id, tenant) tanpa PII/rahasia.
3. Kegagalan startup yang tidak dapat dipulihkan (DB, migrasi) menghentikan proses.
4. Jangan menyimpulkan "berhasil" dari exit code saja; periksa respons/isi yang diharapkan.

## 10. Frontend Web & Docs

1. Svelte 5 Runes (`$state`, `$derived`, `$props`).
2. Panggilan HTTP lewat `@edutren/api-client` (**ditulis tangan**, belum dibangkitkan dari OpenAPI; pembangkitan direncanakan setelah OpenAPI modul lengkap), skema form `@edutren/schemas` (Zod v4), istilah `@edutren/i18n-terms`, komponen `@edutren/ui`.
3. Biome (`biome.json`: tab, kutip ganda). `bun run check` berjalan **dengan `--write`** dan menulis ulang berkas: **jangan dipakai** (aturan keras 8 AGENTS); gunakan `bun run check-types`. Utang format lama (`bunx biome check .`) bukan regresi; perbaikan massal = tugas terpisah.
4. Naikkan dependency lewat `bun install`/`bun update`; commit `package.json` + `bun.lock` bersama.
5. Browser memakai path relatif `/api/v1`; SvelteKit memproksikan `/api/[...path]` ke `PUBLIC_API_BASE_URL_INTERNAL`. Jangan mematri URL absolut.
6. Form tidak boleh meminta UUID mentah dari pengguna; gunakan pemilih relasi `EntityPicker` (`lib/app/EntityPicker.svelte`).
7. Setiap tampilan data punya state kosong, memuat, dan gagal (`EmptyState`, `LoadingState`, `ErrorState`) dan mengikuti `DESIGN.md` (aksesibilitas, target 44px, status berbasis teks).
8. Rilis web untuk Linux: unit `edutren-web.service` (installer biner) / paket `edutren-web` (F6.03), atau image dari `infra/docker/Dockerfile.web` (jalur Docker resmi, K-67).
9. **Bahasa (K-52, K-67)**: semua teks yang tampil ke pengguna berbahasa Indonesia; segmen URL, identifier kode, dan kode galat berbahasa Inggris (`/employees/new`, bukan `/pegawai/baru`).

## 11. Frontend Mobile (Expo — repo terpisah `../edutren-mobile`)

1. Aplikasi mobile berada di repositori privat terpisah (`../edutren-mobile`) dengan `bun.lock` sendiri; tidak ada `package-lock.json`.
2. Versi `expo`, `expo-*`, `react`, `react-dom`, `react-native` mengikuti SDK: `bunx expo install <paket>`, verifikasi `bunx expo install --check`.
3. Peer `expo-router` (`expo-constants`, `expo-linking`, `react-native-safe-area-context`) sebagai dependency langsung.
4. Nama aplikasi, logo, warna tidak di-hardcode: diambil dari konfigurasi build (`app.config.ts`, `BRAND_TENANT_SLUG`) dan konfigurasi merek dari server. (`BrandThemeContext` yang disebut revisi lama **belum ada**.)
5. Token hanya di `expo-secure-store`.
6. Gate: `bun run check-types`, `bunx expo install --check`, `bunx expo-doctor`; perubahan runtime/bundling dibuktikan dengan `bunx expo export --platform android`.

## 12. Dependency & Versi

1. Pakai versi terbaru yang diterima peer/kompatibilitas resmi; kompatibilitas adalah syarat.
2. Pengecualian berlaku (periksa ulang sebelum mengubah): `typescript` 6.0.3 untuk web/ui/packages (`@sveltejs/kit@3.5.2` menerima `^6.0.0 || ^7.1.0`); `typescript ~6.0.3` di mobile (SDK Expo 58); `@babel/core` 7.x di mobile; `react`/`react-dom`/`react-native` mobile dikunci SDK. Repositori `edutren-docs` memakai `typescript` 7.0.2 sendiri.
3. Versi bersama di `catalog` root (`zod`, `typescript`, `varlock`); entri baru hanya bila ≥2 paket memakainya.
4. Dependency baru: alasan di task file, cek lisensi, cek apakah stdlib/platform cukup. Rust: tambahkan ke `[workspace.dependencies]`.

## 13. Gate Wajib

Backend (sesuai `.github/workflows/ci.yml`):
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `APP_MODE=migrate cargo run --quiet --bin edutren-server`

Frontend: `bun install --frozen-lockfile` (CI) / `bun install` (lokal); `bun run check-types`; `bun run test` (uji konformansi UI dan logika murni); `bun run build`; mobile §11.6. Di host dev tanpa Bun: `infra/dev/web.sh check` (check-types + test) dan `infra/dev/web.sh build`. Situs dokumentasi diperiksa di repositorinya sendiri (`edutren-docs`: `bun run types:check`, `bun run lint`, `bun run build`).

Di host dev perintah `cargo` dijalankan lewat `infra/dev/rust.sh` (AGENTS.md §6).

Audit ulang (wajib bila menyentuh endpoint/skema): `python3 tools/analysis/inventory.py`, `python3 tools/analysis/gen_inventory_md.py` (tanpa argumen; langsung menulis ulang `docs/system-analysis/07-endpoint-inventory.md`), `python3 tools/check/check_endpoint_guards.py`, `python3 tools/check/scope_lint.py`, `python3 tools/analysis/fkscan.py`, `python3 tools/check/db_lint.py`; artefak bangkitan: `gen_module_manifests.py --check`, `gen_module_openapi.py --check`, `gen_module_specs.py --check`; manifest: `python3 docs/system-analysis/specs/validate_manifests.py` (butuh `jsonschema`); rencana: `python3 tools/check/check_plan.py` (wajib bila menyentuh `docs/implementation-plan/`).

Aturan: jangan menulis "sudah diuji" bila perintah belum dijalankan; perbaikan bug menyertakan test regresi; bukti (perintah + hasil) dicatat di task file.

## 14. Workflow, Task File, dan Progres

1. Ikuti [`03-AGENT-WORKFLOW.md`](./docs/implementation-plan/03-AGENT-WORKFLOW.md): baca konteks → pilih tugas → task file → implementasi → gate → catat → serah terima.
2. Pilih tugas dari `docs/implementation-plan/PROGRESS.md` sesuai urutan fase dan dependensi di `TASKS.md`, atau kerjakan permintaan eksplisit pemilik.
3. Task file: `docs/tasks/<UNIX_DETIK>_<NAMA_UPPER_SNAKE>.md`, unik, timestamp tidak diubah. Struktur wajib (templat lengkap di `03-AGENT-WORKFLOW.md` §7):
   - **Informasi Task**: judul, tugas `F<fase>.<nomor>` (satu atau lebih) atau "permintaan pemilik", keputusan terkait (`K-xx`), status, waktu mulai.
   - **Deskripsi Permasalahan**, **Fitur/Target**, **Solusi & Rencana**.
   - **Progress**: Sudah Dikerjakan / Belum Dikerjakan.
   - **Gate**: perintah yang dijalankan dan hasilnya.
   - **Riwayat Pengerjaan**: append-only, waktu ISO 8601 `+07:00`.
   
   Bagian yang tidak relevan ditulis "Tidak relevan" beserta alasannya.
4. Satu task file per pekerjaan; lanjutan memperbarui task file yang sama.
5. Status tugas **hanya** di `PROGRESS.md` (`TODO`, `IN_PROGRESS`, `SEBAGIAN`, `BLOCKED`, `DONE`). `TASKS.md` tidak memuat status. `DONE` wajib menautkan task file dan semua dependensinya sudah `DONE` (dijaga `check_plan.py`).
6. Perbarui `DECISIONS.md` bila ada keputusan baru, `DESIGN.md` untuk arsitektur, `GLOSARIUM.md` untuk istilah, `GUIDELINE.md` untuk standar, dan `docs/README.md` saat menambah dokumen yang perlu ditemukan.

## 15. Kondisi Aktual yang Melanggar Aturan (jangan diperbaiki di luar rencana)

Pelanggaran berikut **diketahui** dan dijadwalkan. Perbaiki lewat tugasnya, bukan sambil lalu, kecuali pada baris yang memang sedang diubah (§2.5). Angka snapshot awal 2026-12-19 diperbarui seiring verifikasi alat audit (2026-12-21):

| Aturan | Kondisi aktual (terukur) | Penjaga | Tugas |
|---|---|---|---|
| §5.1 otorisasi | 304 endpoint tulis dan 260 endpoint baca terautentikasi, semuanya ber-guard (2026-12-21) | `check_endpoint_guards.py` (baseline `endpoint_guards.json`) | — |
| §5.2 isolasi | 0 temuan hutang scope pada 250 tabel ber-scope (2026-12-21; sudah ditutup) | `scope_lint.py` (`scope_debt.json`) | F1.03 (DONE) |
| §5.2 isolasi | 4 endpoint ber-auth lama belum mengambil scope dari token (status 2026-12-19; cek PROGRESS) | — | F1.02 |
| §6.6 RLS | 0 tabel ber-scope tanpa RLS/kebijakan pada `db_debt.json` (2026-12-21; sudah ditutup) | `db_lint.py` (`db_debt.json`) | F1.04 (DONE) |
| §5.4 batas modul | 85 FK lintas modul (masih dibekukan di `db_debt.json`) | `db_lint.py` (`db_debt.json`) | F3.01 |
| §5.4 batas modul | 0 SQL lintas modul pada `db_debt.json` (2026-12-21) | `db_lint.py` | F3.02 |
| §5.4 batas modul | 15 crate modul mengimpor crate modul lain (snapshot 2026-12-19; mis. `wallet→invoicing,id_cards`, `pos→approvals,inventory,wallet`, `payroll→academic,attendance,employees,expenses`) | — | F3.03 |
| §5.4.1 dependensi | `ModuleCode::depends_on` berbeda dari manifest pada 8 modul (snapshot 2026-12-19, K-25) | `gen_module_manifests.py` mencetak selisih | F3.04 |
| §5.5.5 paginasi | 71 query `LIMIT 200` tanpa kursor (snapshot 2026-12-19) | — | F4.01 |
| §8.2 rahasia | sudah ditutup: `config.rs::production_config_issues` menolak rahasia dev di produksi | unit test `config.rs` | F1.01 (DONE) |
| §8.3 proses modul | sidecar belum memakai role DB per modul dan env bersih penuh | — | F3.05 |
| §8.4 masking | sudah ditutup: helper terpusat `edutren-shared/src/pii.rs` | `pii_log_lint.py` | F1.06 (DONE) |
| K-67 butir 8 | copot modul belum memeriksa data (snapshot 2026-12-19; cek PROGRESS) | — | F2.01 |
| K-67 butir 6 | image node modul belum ada; modul di server lain memakai paket biner (K-96) | — | F6.02 |
| §13 gate | `cargo test --workspace` hijau di F0.11 (status 2026-12-19; cek PROGRESS) | — | F0.11 (DONE) |

Rincian dan bukti: `docs/system-analysis/05-gap-and-recommendations.md` dan `07-endpoint-inventory.md` (keduanya ditulis ulang di F0.06).
