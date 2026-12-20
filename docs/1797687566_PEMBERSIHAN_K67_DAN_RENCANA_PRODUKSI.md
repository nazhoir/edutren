# Pembersihan K-67 dan Rencana Menuju Siap Produksi

## Informasi Task
| Atribut | Nilai |
|---|---|
| Tugas | F0.01, F0.02 (dilanjutkan F0.03–F0.10) |
| Diminta oleh | Pemilik, 2026-12-19 |
| Dikerjakan | Claude (AI agent) |
| Mulai | 2026-12-19T20:15:00+07:00 |
| Keputusan terkait | K-67 (model produk) |

## Deskripsi Permasalahan
Pemilik meminta: hapus seluruh berkas dan kode yang tidak sesuai keinginan (model produk K-67), termasuk berkas
Markdown yang tercatat maupun tidak dan kode usang; hapus semua task; susun ulang task dengan tujuan membangun
aplikasi sampai siap produksi, menggantikan task lama yang dinilai jelek dan tidak benar.

Jawaban pemilik atas pertanyaan cakupan (2026-12-19):
| Pertanyaan | Jawaban |
|---|---|
| Kode fitur yang dihapus | `mod-federation`; mode AFFILIATED + alur tautan/undangan/token integrasi Yayasan. Tiga layanan pendamping (`cbt-lan-node`, `face-recognition`, `neofeeder-bridge`) **dipertahankan**. |
| Dokumen rancangan lama (`docs/01`–`06`, narasi `system-analysis`, spesifikasi modul) | **Tulis ulang semuanya secara rinci** |
| `docs/00 REFERENCE` | **Tulis ulang dan sesuaikan** |

## Fitur/Target
1. Cadangan penuh pohon kerja sebelum menghapus (banyak perubahan belum di-commit).
2. Hapus task dan rencana lama; hapus berkas usang; cabut kode yang bertentangan dengan K-67.
3. Gerbang kode tetap hijau (atau kegagalan dicatat dengan penyebab).
4. Rencana baru F0–F7 + validator.
5. Dokumen ditulis ulang (F0.03–F0.10), dikerjakan bertahap dan dicatat di PROGRESS.

## Solusi & Rencana
### Cadangan
`/mnt/backup/project/01/edutren/_arsip/edutren-platform-pra-pembersihan-20261219.tar.zst` (33 MB, 1.360 berkas,
tanpa `target/`, `node_modules/`, `.git/`; jumlah berkas dicocokkan dengan pohon kerja). Memuat `backend/.env` lokal;
jangan dibagikan.

### Berkas yang dihapus
| Kelompok | Berkas |
|---|---|
| Task dan rencana lama | 99 task file `docs/<UNIX>_*.md`, `docs/01 Task.md`, `docs/system-analysis/TASKS.md`, `docs/implementation-plan/{00-MASTER-PLAN,PROGRESS,README}.md` (ditulis baru), `docs/screenshots/` |
| Windows / SaaS / spike | `infra/install.ps1`, `infra/scripts/{make-installer,ram-lite-check,start-stack}.ps1`, `infra/scripts/tailnet-proxy.mjs`, `infra/tools/docker-compose.exe`, `infra/docker-compose.saas.yml`, `infra/wasm-spike/` |
| Artefak usang | hasil benchmark `infra/loadtest/bench-*.json`, `k6-summary.json`; `tools/analysis/__pycache__/`; `docs/system-analysis/SYSTEM_WORKFLOW.drawio` + `tools/analysis/gen_drawio.py` |
| Modul federasi | `backend/crates/modules/mod-federation/`, `backend/tests/tenant/tests/federation.rs` |
| Alur tautan Yayasan antar-instalasi | `backend/crates/edutren-core/src/org/reconcile.rs`, `backend/tests/tenant/tests/org_reconcile.rs` |
| Profil runtime fiktif | `backend/crates/edutren-shared/src/profile.rs` (`lite/scale`, Redis/object storage tidak pernah diimplementasikan) |
| Stub demo web | `frontend/apps/web/src/lib/demo/`, `lib/shared/ui/form/{FieldInput,FormSections,EntityPicker}.svelte` (hanya dipakai `/demo` yang sudah dihapus) |

### Kode yang diubah
- **Kunci langganan mobile dicabut** (`middleware.rs`, `auth/mod.rs`, `state.rs`): `MOBILE_SUBSCRIPTION_REQUIRED` dan
  `WorkspaceEntitlement` dihapus; aplikasi resmi tanpa header merek bebas membuka ruang kerja mana pun milik akun;
  kunci merek white-label tetap (`load_brand_slug`, `BRAND_TENANT_MISMATCH`, lembaga MANAGED mewarisi merek Yayasan).
  `MeResponse.mobile_app_enabled` dan `FoundationDto.subscription_tier` dihapus (juga di `api-client`).
- **Organisasi** (`org/mod.rs`): rute `integration-token`, `organization-links/*` (invite, respond, preflight,
  reconcile, policy, detach), dan `public/foundation-integration/verify` dihapus; lembaga di instalasi Yayasan selalu
  `MANAGED`; lembaga mandiri wajib token lisensi Edutren (token integrasi Yayasan dihapus).
- **Berbagi data** (`sharing.rs`): pasangan Yayasan–lembaga dicari dari `core_institutions` MANAGED, bukan dari tabel tautan.
- **Federasi** dicabut dari workspace Cargo, gateway, `module-host`, `ModuleCode` (37 → 36), `module_routes.rs`,
  `MODULE_SCHEMAS`, uji, dan web (`governance.ts`, `adapter.ts`, `viewSlugs.ts`).
- **Migrasi baru** `20261210000093_k67_cleanup.sql`: hapus `core_workspace_entitlements`,
  `core_foundations.subscription_tier`/`integration_secret_hash`, skema `m_federation` + baris registri modulnya,
  `core_foundation_institution_links`, kolom `linked_foundation_*`; AFFILIATED → MANAGED dan CHECK baru.
- **Seed** (`seed.rs`): STAI contoh menjadi MANAGED, tanpa `subscription_tier`.
- **Web**: layar penyiapan ruang kerja hanya meminta token lisensi; tombol "Token integrasi" di halaman pengguna dihapus;
  label AFFILIATED dihapus; `relative()` memakai waktu sekarang (bukan tanggal acuan demo `DEMO_TODAY`);
  rute `/pegawai/baru` → `/employees/new`, `/pegawai/[id]` → `/employees/[id]`, tautan `/modules/employees/pegawai` →
  `/modules/employees/employees`.
- **Rujukan task lama** (T-xxx, WP-x.y) dihapus dari komentar/teks 180-an berkas kode dan alat (migrasi lama tidak disentuh).
- **Alat**: `gen_module_manifests.py` memakai slug URL Inggris dari `viewSlugs.ts` untuk `ui.web` (sebelumnya kunci
  Indonesia seperti `/modules/academic/periode`); `gen_writable_columns.py` dan `db_lint.py` memahami `DROP TABLE`/
  `DROP COLUMN`/`DROP SCHEMA`; `check_plan.py` ditulis ulang untuk format `F<n>.<nn>`; baseline
  `endpoint_guards.json` (221 endpoint tulis) dan `db_debt.json` diperbarui.
- **Infra**: `docker-compose.dev.yml` hanya PostgreSQL (Redis/MinIO dihapus); layanan Redis di CI dihapus;
  `APP_PROFILE` dihapus dari env/image; `infra/dev-web.sh` kini mencerminkan sumber (`rsync --delete`, sebelumnya
  berkas terhapus ikut ter-build) dan punya subperintah `check` (`check-types` + `test`, dengan `backend/`/`tools/`
  dipasang hanya-baca untuk uji paritas).

### Rencana baru
`docs/implementation-plan/00-MASTER-PLAN.md` (fase F0–F7, kriteria keluar, jalur kritis, kondisi awal terukur),
`TASKS.md` (72 tugas berkriteria selesai), `PROGRESS.md`.

## Progress
### Sudah Dikerjakan
- Cadangan, penghapusan, perubahan kode, migrasi, regenerasi artefak (lihat Solusi).
- Rencana baru dan validator.
### Belum Dikerjakan
- F0.04–F0.10 (penulisan ulang dokumen) — dikerjakan berikutnya, status di PROGRESS.
- F0.03 selesai (DECISIONS dan dokumen akar; lihat Riwayat).
- F0.11: satu uji usang + tiga uji rapuh paralel (lihat Riwayat).

## Riwayat Pengerjaan
- 2026-12-19T20:39:26+07:00 — penghapusan dan perubahan kode selesai. Bukti gerbang:
  - `infra/dev-rust.sh cargo fmt --all -- --check` → bersih.
  - `infra/dev-rust.sh cargo clippy --workspace --all-targets -- -D warnings` → lulus (exit 0).
  - `infra/dev-rust.sh cargo test --workspace --no-fail-fast` → 493 lulus, 4 gagal:
    `crud_export::ekspor_pegawai_memvaskan_nik` (ekspektasi header lama; ekspor kini memuat kolom klasifikasi pegawai —
    bukan dari perubahan sesi ini), `module_scope::{yayasan_menolak_aktivasi_modul_khusus_lembaga,
    yayasan_tidak_mengembalikan_modul_lembaga_sebagai_aktif_walau_ada_baris_lama}` dan
    `service_accounts::kunci_api_berperan_terbatas_dan_rotasi_langsung_berlaku` — ketiganya **lulus** saat berkasnya
    dijalankan `--test-threads=1` (race antar-uji paralel pada katalog/kunci bersama). Ditindaklanjuti F0.11.
  - `infra/dev-web.sh check` → `svelte-check` 0 galat/0 peringatan; 164 uji web lulus.
  - `python3 tools/analysis/gen_module_manifests.py --check` → 36 + 4 platform, 0 basi;
    `gen_module_openapi.py --check` → 36 modul, 286 path, 0 basi; `db_lint.py` OK; `scope_lint.py` 112 (baseline 112) OK;
    `check_endpoint_guards.py` OK (221 tulis); `check_plan.py` OK.
  - Catatan: `cargo test` menulis fixture ke DB dev (`edutren-db`) dan menerapkan migrasi `000093` ke DB dev.
- 2026-12-19T21:30:00+07:00 — F0.03: `DECISIONS.md` ditulis ulang menjadi keputusan berlaku (D-01…D-11, K-06…K-67 yang disebut kode; entri
  digantikan/tanpa rujukan kode dipindah ke Riwayat konsolidasi). `AGENTS.md`, `GUIDELINE.md` (§1–§15, §15 terukur),
  `GLOSARIUM.md`, `DESIGN.md`, `01-TARGET-STRUCTURE.md`, `02-ENGINEERING-STANDARDS.md`, `03-AGENT-WORKFLOW.md`,
  `docs/README.md` diselaraskan dengan F0–F7. Modul `federation` dihapus dari `docs/modules/`. Tautan rusak di
  `docs/system-analysis/` dan `docs/modules/conformance.md` diperbaiki.
  Bukti: `python3 tools/analysis/check_plan.py` → `fase: 8; tugas: 72; DONE: 2` OK; pemeriksa tautan dokumen → 0 rusak;
  K-xx/D-xx di kode (`grep -rhoE`) semua ada di DECISIONS; tidak ada `WP-`/`T-xxx`/`M<n>` di dokumen akar.
  Catatan: `DECISIONS.md` tetap memuat nama K-44/K-63 dsb. hanya di Riwayat konsolidasi.
  Dev: gateway dipasang ulang dari volume `edutren_target` (biner lama di `.prev`); `/health/ready` 200; web :3096 200.

