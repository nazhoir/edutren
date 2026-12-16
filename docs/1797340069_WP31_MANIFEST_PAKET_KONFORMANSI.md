# WP-3.1 — Manifest modul dari kode, paket bertanda tangan, kontrak, standar DB, konformansi

## Informasi Task
- ID: 1797340069
- WP: WP-3.1
- Tugas: T-215, T-201, T-202, T-203, T-204, T-205
- Status: DONE (dengan catatan di bagian Belum Dikerjakan)
- Dibuat: 2026-12-15T20:07:45+07:00
- Agent/Pengembang: DeepSeek V4 (AI agent)

## Deskripsi Permasalahan

Sebelum WP ini, `docs/system-analysis/specs/` hanya berisi **contoh** manifest;
kode tidak punya `module.json`, paket modul, kontrak OpenAPI per modul, katalog
event, maupun standar DB yang dapat diperiksa mesin. Kondisi awal:

- Registri modul ada di `edutren-shared/src/modules.rs` (`depends_on`), rute di
  `module_routes.rs`; tidak ada manifest per modul yang dapat divalidasi skema.
- `validate_manifests.py` hanya memindai `target/*.json` dan mewajibkan nama
  berkas berawalan `id`, sehingga manifest di `backend/crates/modules/` belum
  terbaca.
- `edutren-core/src/module_artifacts.rs` hanya memverifikasi `.sha256` dari satu
  origin; tidak ada tanda tangan publisher dan tidak ada katalog `index.json`.
- `CoreApiDoc` hanya memuat endpoint inti; modul tidak punya anotasi `utoipa`,
  jadi `/api/docs/openapi.json` tidak pernah memuat modul.
- Event approval lewat outbox belum punya nama/versi/kontrak yang diperiksa.
- Generator migrasi modul (tenant + `ENABLE`/`FORCE` RLS + indeks keyset) belum ada.
- Tidak ada laporan konformansi per modul; butir dokumen 09 §8 diperiksa manual.

## Fitur/Target
- [x] T-215: 35 manifest (`<id>.module.json`) dibangkitkan dari kode di crate
      pemiliknya; koreksi dependensi target dokumen 09 §9 tercatat.
- [x] T-201: paket `.pmod` + checksum + tanda tangan Ed25519 + `index.json`
      bertanda tangan; verifikasi offline (`edutren_pack.py`). Gateway
      memverifikasi `index.json` bila `EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY` diisi.
- [x] T-202: OpenAPI per modul + penggabungan di `/api/docs/openapi.json` hanya
      untuk modul yang dilayani build; izin manifest dipakai sebagai
      `x-edutren-permission`; uji menolak operasi tanpa izin di manifest.
- [x] T-203: konvensi nama event `<modul>.<entitas>.<kejadian>.v<n>`; katalog
      dibangkitkan dari manifest; skema + contoh payload; uji kompatibilitas dan
      uji konsumen toleran di `edutren-shared`.
- [x] T-204: generator migrasi modul (tenant, `ENABLE` + `FORCE` RLS, policy
      `edutren_scope_allowed`, indeks keyset) dengan self-test.
- [x] T-205: `check_module_conformance.py` membuat laporan per modul
      (`docs/modules/conformance.md`) dan menjadi gerbang CI.

## Solusi & Rencana

### T-215 — manifest dari kode
- `tools/analysis/gen_module_manifests.py` membaca `module_facts.json`
  (rute, guard, tabel, relasi, UI) dan menulis 35 berkas
  `backend/crates/modules/<crate>/<id>.module.json`.
- Satu crate dapat memuat beberapa modul (`mod-website` = `website`+`blog`,
  `mod-qa` = `quality_assurance`+`lppm_activities`), maka nama berkas
  `<id>.module.json` dan validator diubah memakai `rglob`.
- `dependencies.requires/recommends` memakai **target** dokumen 09 §9, bukan
  `ModuleCode::depends_on`. Selisih dicetak saat generator dijalankan (8 modul):
  `accounting`, `letters`, `payroll`, `pos`, `student_affairs`,
  `teaching_modules`, `time_off`, `wallet`. Runtime belum berubah (registri
  masih konstanta sampai WP-3.2/T-210).
- Izin manifest diturunkan dari guard rute (`AcademicRead` → `<modul>.read`,
  `Manage` → `.manage`, portal → `.portal`, rute berbasis peran →
  `.role_access`) sehingga setiap guard punya izin yang dideklarasikan.
- `--check` untuk CI; self-test memastikan dependensi dikenal, tanpa siklus, dan
  `requires` ∩ `recommends` kosong.

### T-201 — paket dan indeks bertanda tangan
- `tools/modules/edutren_pack.py`: `build` (zip deterministik + `.sha256` +
  `.sig`), `index` (`index.json` + `index.json.sig`), `verify`, `self-test`.
- `edutren-core/src/module_artifacts.rs`: `fetch_index_checksum` mengunduh
  `index.json` + `.sig`, memverifikasi Ed25519 (`ring`) atas isi apa adanya,
  lalu mengambil sha256 artefak dari entri yang namanya cocok. Kode galat baru:
  `MODULE_INDEX_SIGNATURE_INVALID`, `MODULE_INDEX_INVALID`,
  `MODULE_ARTIFACT_NOT_LISTED`, `MODULE_CHECKSUM_INVALID`,
  `MODULE_ARTIFACT_KEY_INVALID`.
- Konfigurasi baru `EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY` (hex Ed25519). Bila
  kosong, jalur lama `.sha256` dipakai dengan `tracing::warn!` (kompatibilitas,
  lihat Belum Dikerjakan).
- Uji vektor tetap Ed25519: tanda tangan sah diterima; isi diubah, kunci lain,
  kunci/ttd bukan hex, format index ≠ 1 ditolak.

### T-202 — API, galat, OpenAPI gabungan
- `tools/analysis/gen_module_openapi.py` membangkitkan
  `backend/crates/modules/<crate>/api/<id>.openapi.json` dari rute nyata; setiap
  operasi memuat `x-edutren-module` dan `x-edutren-permission`; rute publik
  tanpa izin.
- `edutren-core/src/module_openapi.rs` (`merged`) menggabungkan `CoreApiDoc`
  dengan `module_openapi_paths.json` (dibangkitkan) untuk modul yang diminta;
  path inti menang bila bertabrakan. `main.rs` menyajikannya di
  `/api/docs/openapi.json` (tetap hanya non-produksi).
- Uji: modul tak terpasang tidak muncul; setiap operasi modul punya izin
  berawalan modulnya; path inti bertahan.
- Konvensi galat didokumentasikan di `docs/modules/01-konvensi-api-event-db.md`;
  kode yang ada memakai pola `<DOMAIN>_<ALASAN>` (mis. `MODULE_NOT_ENABLED`).
- Uji silang: `check_module_conformance.py` memastikan setiap
  `x-edutren-permission` ada di `permissions` manifest dan `api_prefix` terisi.

### T-203 — event
- `tools/analysis/gen_event_catalog.py` membangun
  `docs/system-analysis/specs/events-catalog.json` dari
  `contracts.events_published/consumed`; memeriksa nama, penerbit, konsumen, dan
  konsumen wajib yang tidak ada di `requires`.
- Skema + contoh payload approval di
  `backend/crates/modules/mod-approvals/contracts/`; manifest `approvals`
  menerbitkan `approvals.request.submitted.v1` dan
  `approvals.request.decided.v1`; konsumen `expenses` (wajib), `employees`,
  `time_off`, `invoicing` (opsional).
- `tools/analysis/check_event_contracts.py`: validasi skema + contoh payload,
  lalu menolak perubahan tidak kompatibel terhadap
  `tools/analysis/event_contract_frozen.json` (properti wajib baru, properti
  hilang, tipe berubah, event dihapus).
- Uji di `edutren-shared/src/approval.rs`: struct membaca contoh payload dan tetap
  menerima properti tambahan (konsumen toleran); kunci idempotensi tidak berubah.

### T-204 — standar DB dan generator migrasi
- `tools/modules/gen_module_migration.py`: DDL per tabel dari `data.tables`
  manifest — `scope_type/scope_id`, `ENABLE` + `FORCE ROW LEVEL SECURITY`,
  policy `edutren_scope_allowed`, indeks `(scope_type, scope_id, created_at, id)`.
- Self-test memeriksa keempat unsur tiap tabel dan menolak kata kunci pecahan
  (`DOUBLE PRECISION`, `FLOAT8`, `FLOAT4`, `REAL`).
- Standar (uang `*_minor BIGINT`, FK lintas modul hanya ke `public_tables`,
  migrasi maju-saja, tabel ledger `protected_tables`) ditulis di
  `docs/modules/01-konvensi-api-event-db.md`.

### T-205 — konformansi di CI
- `tools/analysis/check_module_conformance.py` memeriksa: manifest + skema,
  sinkron dengan generator, paritas tabel, izin guard ↔ manifest, guard + audit
  endpoint tulis, OpenAPI sesuai manifest, RLS/FORCE, uang, privasi FK
  (FK hanya ke tabel yang dipublikasikan target), dan UI generik.
- Laporan: `docs/modules/conformance.md` (35/35 lulus) +
  `tools/analysis/out/module_conformance.json`.
- CI `analysis` menjalankan: manifest/OpenAPI/event `--check`, uji kontrak event,
  konformansi, self-test pack & generator migrasi, plus `validate_manifests.py`
  pada `backend/crates/modules`. `cryptography` ditambahkan ke dependensi pip.

## Berkas yang Berubah

Baru:
- `tools/analysis/gen_module_manifests.py`, `gen_module_openapi.py`,
  `gen_event_catalog.py`, `check_event_contracts.py`,
  `check_module_conformance.py`
- `tools/modules/edutren_pack.py`, `tools/modules/gen_module_migration.py`
- `backend/crates/modules/*/<id>.module.json` (35) dan
  `backend/crates/modules/*/api/<id>.openapi.json` (35)
- `backend/crates/edutren-core/src/module_openapi.rs`,
  `backend/crates/edutren-core/src/module_openapi_paths.json`
- `backend/crates/modules/mod-approvals/contracts/approval-envelope.v1.schema.json`,
  `...v1.example.json`
- `docs/system-analysis/specs/events-catalog.json`,
  `tools/analysis/event_contract_frozen.json`
- `docs/modules/conformance.md`, `docs/modules/01-konvensi-api-event-db.md`

Diubah:
- `backend/crates/edutren-core/src/module_artifacts.rs` (indeks bertanda tangan + uji)
- `backend/crates/edutren-core/src/config.rs` (`module_artifact_public_key`)
- `backend/crates/edutren-core/src/lib.rs` (`pub mod module_openapi`)
- `backend/crates/edutren-core/src/module_host.rs`,
  `backend/tests/authz/tests/matrix.rs` (field config baru)
- `backend/bins/edutren-server/src/main.rs` (OpenAPI gabungan)
- `backend/crates/edutren-shared/src/approval.rs` (uji kontrak)
- `docs/system-analysis/specs/validate_manifests.py` (`rglob`)
- `.github/workflows/ci.yml` (gerbang baru)

## Verifikasi (dijalankan 2026-12-15, tanpa build release)

| Perintah | Hasil |
|---|---|
| `cargo fmt --all -- --check` | lulus (exit 0) |
| `cargo clippy --workspace --all-targets -j 1 -- -D warnings` | lulus (exit 0) |
| `cargo test -p edutren-core -p edutren-shared --lib` | 45 + 23 lulus |
| `cargo test --workspace --lib -j 1` | lulus (exit 0; `-j 1` karena RAM mesin dev) |
| `cargo test -p edutren-tenant-tests -- --test-threads=1` | lulus (exit 0; `PoolTimedOut` sesekali, uji terkait diulang dan lulus) |
| `python tools/analysis/inventory.py` + `check_endpoint_guards.py` | tulis 200/200 ber-guard, baca 176/176 |
| `python tools/analysis/db_lint.py` | OK (tidak ada pelanggaran baru) |
| `python tools/analysis/scope_lint.py` | 121 temuan (baseline 122) |
| `python tools/analysis/check_plan.py` | OK (129 tugas, 46 WP) |
| `validate_manifests.py backend/crates/modules` | 35 OK (1 peringatan contoh lama: sha256 placeholder) |
| `gen_module_manifests.py --check` | 35 manifest, 0 basi |
| `gen_module_openapi.py --check` | 35 modul, 256 path, 0 basi |
| `gen_event_catalog.py --check` + `check_event_contracts.py` | 2 event, 0 masalah |
| `check_module_conformance.py` | 35/35 lulus |
| `edutren_pack.py self-test` | checksum/ttd salah ditolak, paket sah lolos |
| `gen_module_migration.py --self-test` | 2 tabel contoh, 35 baris SQL, lolos |
| `cargo check -p edutren-server --all-targets` | lulus (exit 0) |

## Keputusan yang Diambil
- Dependensi manifest memakai target dokumen 09 §9 (K-25, rekomendasi delegasi);
  selisih dengan `depends_on` runtime dicetak generator sampai WP-3.2 menyatukan
  registri.
- Satu manifest per modul di crate pemilik (bukan satu per crate) karena crate
  dapat melayani beberapa modul; nama `<id>.module.json` mengikuti aturan
  validator `id` = prefiks nama berkas.
- Tanda tangan paket/index bersifat **opt-in** lewat env kunci publik sampai
  kunci publisher benar-benar disebar (K-26).
- OpenAPI gabungan memuat modul yang dilayani build ini (embedded), bukan
  entitlement per ruang kerja; dokumen hanya disajikan non-produksi.

## Belum Dikerjakan / Catatan
- `runtime.model` semua manifest masih `embedded`; distribusi sidecar `.pmod`
  dan pemasangan dinamis adalah T-217/WP-4.2. `runtime.binary.targets` belum ada.
- `EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY` opsional; jalur `.sha256` lama masih
  dipakai bila kosong. Jadikan wajib setelah kunci publisher disebar (WP-4.x).
- `data.schema` = `m_<id>` dan `migrations_dir` masih menunjuk migrasi tunggal;
  runner migrasi per modul adalah T-221/T-224.
- Katalog event baru memuat event approval outbox; modul yang menambah event
  wajib mendeklarasikannya di manifest agar masuk katalog.
- T-215 menyebut 34 modul; kode saat ini memiliki 35 (Courses sudah ada).
- Hutang FK/SQL lintas modul lama tetap dibekukan (`db_debt.json`,
  `scope_debt.json`); WP ini hanya mencegah pelanggaran baru.
