# Perapian Struktur Repo

## Informasi Task
- ID: 1798388006
- Tugas: permintaan pemilik (2026-12-27): rapikan struktur folder agar mudah dirawat
- Keputusan terkait: K-100
- Status: DONE
- Dibuat: 2026-12-27T23:13:26+07:00
- Agent/Pengembang: Claude (AI agent)

## Temuan Awal
- Bentuk satu server bermodul sudah tepat untuk pemasangan mandiri; memecahnya menjadi service terpisah menambah beban operasi lembaga.
- Berkas pemasangan dirujuk dari luar repo (panel Dokploy/Coolify, `/opt/edutren/infra/` di server, raw URL katalog modul). Atas keputusan pemilik semuanya dipindah; berkas compose memakai `name: infra` supaya volume server lama tetap (K-100 butir 3).
- `tools/analysis` semula tidak dipecah karena skripnya saling mengimpor; atas keputusan pemilik dipecah menjadi `analysis/`, `gen/`, `check/` (K-100 butir 9).

## Fitur/Target
Langkah 1 (`refactor/repo-layout`):
- [x] `Makefile` di akar repo; job analisis CI memanggil `make check-*`
- [x] Skrip dan berkas khusus dev pindah ke `infra/dev/`
- [x] 111 task file pindah ke `docs/tasks/`; tautan dan `check_plan.py` disesuaikan
- [x] `.gitattributes` menandai berkas hasil generator

Langkah 2 (`refactor/web-modules`):
- [x] `lib/shared/modules/*.ts` pindah ke `lib/modules/`; tiap modul punya berkas `<kode>.ts` sendiri, `views.ts` menggabungkan per kelompok
- [x] `lib/app/actions.ts` dipecah ke `lib/modules/<kelompok>/actions.ts` (85 tabel); pembantu bersama di `lib/app/actionFields.ts`
- [x] Layar dan panel khusus modul (rapor, surat, kartu identitas, website, ujian, jadwal, toko, Google Workspace, dsb.) pindah ke kelompoknya
- [x] `module_facts.py` membaca konfigurasi dari lokasi baru

Langkah 3 (`refactor/core-split`):
- [x] `edutren-core/src/sso.rs` (3.432 baris) dipecah: `sso/{mod,util,clients,flow,upstream,edutren_sso}.rs`
- [x] `mod-academic/src/lib.rs` (4.840 baris) dipecah: `scope`, `portal`, `structure`, `periods`, `schedules`, `assessment`, `teaching_assignments`, `report_cards`, `report_periods`; `lib.rs` tinggal router dan uji (227 baris)
- [x] `module_facts.py` dan `inventory.py` mengenali `pub(super) fn`/`pub(crate) fn`
- [x] Crate baru `edutren-modhost`, `edutren-licensing`, `edutren-auth` dari bagian inti yang tidak bergantung balik; `edutren-core` mengekspor ulang di path lama (K-100 butir 7)
- [x] Aturan lisensi murni dari `license.rs` pindah ke `edutren-licensing/src/policy.rs`; `license.rs` mengekspor ulang lewat `pub use edutren_licensing::policy::*`
- [x] Kode lisensi berbasis data pindah ke `edutren-licensing` (`store`, `console_store`, `lock`) di balik trait `LicenseConfig`/`LicenseHost`; inti tinggal implementasi trait, `lock_guard`, dan `ensure_purchased` (keputusan pemilik: "Move it out")
- [x] Empat sisi melingkar diputus (`module_runtime`, `oidc_clients`, `edutren_auth::jws`, `email_bridge`); `edutren-identity`, `edutren-module-gateway`, `edutren-api` di atas inti. Lisensi berbasis data tetap di inti (K-100 butir 7)

Langkah 2b (`refactor/app-folders`):
- [x] `lib/app` (132 berkas di satu folder) dibagi ke `shell/`, `data/`, `settings/`, `portal/`; berkas khusus modul (skala nilai, formulir PPDB, toko/kasir, kuitansi, soal, akun Google) pindah ke `lib/modules/<kelompok>/`

Langkah 4 (`refactor/api-types`, edutren-mobile `refactor/shared-api-types`):
- [x] 69 tipe kabel `@edutren/api-client` pindah ke `src/types.ts`; `index.ts` mengekspor ulang, jadi impor web tidak berubah
- [x] Mobile memakai `AuthTokenResponse`, `ContextMembership`, `MeResponse` dari salinan `lib/edutren-api.generated.ts`; CI mobile memeriksa salinannya


Langkah 5 (`refactor/tools-deploy`):
- [x] `tools/analysis` dipecah: generator ke `tools/gen/`, gerbang dan daftar beku ke `tools/check/`; `Makefile`, CI, dan 115 berkas rujukan disesuaikan
- [x] `infra/Dockerfile.{backend,web}` ke `infra/docker/`, `infra/module-db-roles.sh` ke `infra/postgres/`; berkas compose pindah ke `infra/compose/` dengan `name: infra` agar volume tetap; `.env` server dipindah sekali (`docker-compose.md` §8)

## Progress
- Langkah 1: `make check` lulus semua (keamanan, modul, rencana, berkas hasil generator); 0 tautan Markdown rusak.
- Langkah 2: registri modul, aksi, layar khusus (48), dan panel (18) dibandingkan sebelum/sesudah lewat foto JSON: identik. `module_facts.json` identik kecuali path berkas yang pindah. `make check` lulus, 485 uji web lulus, check-types 0 galat, build OK.
- Catatan (tidak diperbaiki, aturan 7): 4 pelanggaran format tanggal lama di kartu identitas, surat, dan rapor kini terlihat oleh uji keseragaman UI dan dicatat sebagai daftar `known` yang hanya boleh menyusut.
- Langkah 3: isi baris sebelum/sesudah dibandingkan (tak ada baris hilang selain pembungkusan rustfmt). `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, clippy `edutren-server --no-default-features` bersih; `cargo test --workspace --no-fail-fast` 843 lulus, 3 uji sso hanya butuh `DATABASE_URL` diset (lulus dengan nilai tiruan; CI menyetelnya). `make check` lulus. Uji yang butuh basis data berjalan di CI (DB dev lokal tidak tersedia). Dokumen modul kini juga mencatat kode galat dari fungsi `pub(crate)` yang dulu terlewat.
- Langkah 4: daftar ekspor `@edutren/api-client` sama (74 nama); check-types api-client, web (937 berkas), dan ui 0 galat. Mobile: check-types bersih, 25 uji lulus, `sync-api-types.mjs --check` lulus.
- Langkah 3b (crate): cargo fmt/clippy (termasuk `--no-default-features`) bersih; `cargo test --workspace` 843 lulus + 3 uji sso yang butuh `DATABASE_URL` (lulus dengan nilai tiruan); jumlah uji pustaka inti tetap 262 (inti 215, auth 4, licensing 16, modhost 27). `make check` lulus.
- Langkah 2b: 115 berkas dipindah, impor ditulis ulang; check-types 0 galat, 485 uji web lulus, build OK, `make check` lulus.
- Catatan host: selama pengerjaan sekali muncul berkas objek build rusak (`unsupported SHT_GROUP format`) dan sekali `cargo` berhenti dengan SIGSEGV; setelah build ulang hasil konsisten. Lihat peringatan memori di `AGENTS.local.md`.
- Langkah 3c (crate atas): cargo check, fmt, clippy workspace dan `--no-default-features` bersih; `make check` lulus; rute yang dibaca `gen_ui_capabilities.py` tetap 701 dan `capabilities.ts` tidak berubah. `cargo test` lokal tidak dapat dijalankan sampai selesai: rustc panic di pembaca metadata dan galat link karena artefak build rusak (host tidak stabil), jadi uji backend diandalkan pada CI.
