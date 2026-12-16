# WP-3.3 — Kecocokan Modul dengan Jenis Lembaga, Paket per Jenis

- **Tanggal**: 2026-12-15
- **Milestone**: M3
- **Tugas**: T-280, T-211, T-281, T-282
- **Keputusan terkait**: K-06 (satu modul Academic), K-27 (kapabilitas platform), K-28 (matriks kecocokan dokumen 08 §3.3)

## Tujuan

Lembaga punya **jenis terkontrol** dan **kapabilitas operasional**; setiap modul menyatakan
`applies_to`; registri menolak modul yang tidak berlaku dan katalog Apps Manager hanya
menampilkan modul yang cocok, dengan saran **paket per jenis** saat onboarding.

## Yang dikerjakan

### T-280 — Taksonomi jenis lembaga dan kapabilitas
- Migrasi `20261210000049_institution_types_capabilities.sql`:
  `core_institution_types` (kode, kategori, label, urutan; 22 jenis untuk lima kategori
  termasuk `DINIYAH`) dan `core_institution_capabilities` (scope `FOUNDATION`/`INSTITUTION`,
  regex kode, unik per scope) dengan RLS + `FORCE` + policy `edutren_scope_allowed`.
  `sub_type` lama dinormalkan (trim + uppercase), bukan divalidasi paksa agar lembaga lama
  tidak gagal migrasi.
- `POST /api/v1/institutions` menerima `sub_type` terkontrol (harus milik kategori yang
  dipilih, `INVALID_INSTITUTION_TYPE`) dan `capabilities` awal (divalidasi, disimpan dalam
  transaksi yang sama). `GET /api/v1/institution-types` jadi sumber daftar jenis untuk UI.
- `GET/PUT /api/v1/institutions/{id}/capabilities`: baca untuk admin, tulis hanya admin
  lembaga itu, admin yayasan pemiliknya, atau superadmin; tulis ber-audit
  (`CAPABILITIES_UPDATED`) dalam transaksi ber-konteks tenant.
- UI: onboarding memilih jenis dari daftar server (bukan teks bebas) + centang kapabilitas;
  Apps Manager punya panel "Kapabilitas lembaga" yang menyimpan lalu menyaring katalog ulang.

### T-211 — Mesin kecocokan jenis lembaga
- `edutren-shared/src/applicability.rs`: `evaluate(applies_to, facts)` murni untuk lingkup
  ruang kerja, kategori, jenis (`include`/`exclude`), dan kapabilitas wajib; hasil
  `{fit, installable, reason}` dengan kode galat `MODULE_NOT_APPLICABLE`. Yayasan melewati
  aturan kategori/jenis (tidak punya keduanya). 8 uji tabel: modul PT ditolak di sekolah
  formal, `boarding` menuntut kapabilitas, `fit` per kategori, siklus cakupan.
- `registry.workspace_facts` mengumpulkan kategori, `sub_type`, dan kapabilitas; `install_module`
  memanggil `ensure_applicable` atas **seluruh rencana** (prasyarat ikut dinilai) sebelum
  menulis.

### T-281 — Matriks applicability sebagai data dan filter Apps Manager
- `gen_module_manifests.py` membangkitkan `applies_to` dari matriks dokumen 08 §3.3:
  lima modul PT (`journal`, `lppm_activities`, `pddikti_connector`, `quality_assurance`,
  `repository`) hanya `HIGHER_ED`; `teaching_modules` tanpa PT; `student_affairs` formal/PT;
  `boarding` butuh kapabilitas `boarding`; `industry` butuh `vocational`. Label `fit`
  (`required`/`recommended`/`optional`/`hidden`) diisi per kategori.
- Skema manifest menerima kategori `DINIYAH` (kategori nyata di DB) di `categories` dan
  `fit`.
- `GET /api/v1/apps` menyaring modul yang tidak dapat dipasang dan mengurutkan
  wajib → disarankan → opsional. UI menampilkan lencana "Wajib"/"Disarankan" dan memakai
  katalog server sebagai sumber daftar (registry statis tetap untuk ikon/rute).

### T-282 — Paket per jenis lembaga
- `edutren-shared/src/bundles.rs`: empat paket (`formal`, `pesantren`, `non_formal`,
  `higher_ed`) berisi modul lazim per kategori; uji memastikan setiap modul paket ada di
  katalog dan paket formal tidak memuat modul PT.
- `GET /api/v1/apps/bundle` (saran untuk ruang kerja aktif) dan `POST /api/v1/apps/bundle/install`
  (admin; memasang tiap modul lewat resolver + mesin kecocokan, melewati yang tidak berlaku
  beserta alasannya). UI Apps Manager menampilkan sisa modul paket dan tombol "Pasang paket".

## Gate (tanpa build)

| Perintah | Hasil |
|---|---|
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --workspace --all-targets -j 1 -- -D warnings` | 0 |
| `cargo test --workspace --lib -j 1` | ok (edutren-shared 42 — 10 baru; edutren-core 49; modul ok) |
| Uji DB tenant per berkas `--test-threads=1` | 13 berkas ok; `billing` 6/6 lulus saat dijalankan per kasus |
| `inventory.py` + `check_endpoint_guards.py` | 200/200 tulis ber-guard+audit, 177/177 baca ber-guard |
| `db_lint.py` | OK (tabel baru ber-RLS + FORCE) |
| `scope_lint.py` | 121 temuan (baseline 122) |
| `check_plan.py` | 129/129 tugas, 46 WP |
| `gen_module_manifests.py --check` | 0 basi (35 + 4 platform) |
| `validate_manifests.py` (modul + platform) | OK |
| `gen_module_openapi.py --check` | 0 basi (257 path) |
| `gen_event_catalog.py --check` / `check_event_contracts.py` | mutakhir / 0 masalah |
| `check_module_conformance.py` | 35/35 |
| `edutren_pack.py self-test` / `gen_module_migration.py --self-test` | OK |
| `bun run check-types` | 5 paket ok, 0 error |

## Catatan dan batasan

- Matriks `applies_to` mengikuti usulan dokumen 08 §3.3. Dokumen itu menyebut "perlu
  persetujuan pemilik produk"; K-28 mencatat bahwa matriks ini berlaku sebagai default
  sampai pemilik produk mengubahnya, dan perubahannya cukup di generator (tanpa kode Rust).
- `fit` hanya memengaruhi urutan dan label; pemasangan tetap ditentukan
  `installable` (aturan keras). Modul `hidden` tidak tampil di katalog.
- Pemasangan paket bersifat "sebisanya": modul yang gagal (mis. galat dependensi) dilaporkan
  di `skipped`, bukan membatalkan seluruh paket. Mesin lifecycle transaksional penuh tetap
  T-213.
- UI `apps/+page.svelte` masih memakai registry statis untuk ikon/rute; penambahan modul
  baru tanpa kompilasi ulang akan tampil di katalog server tetapi butuh entri registry
  untuk kartu detail (batasan lama, bukan regresi WP ini).
- Uji berkas `billing` gagal bila dijalankan sebagai satu berkas di mesin ini karena batas
  port-forward Podman (banyak pool uji 10 koneksi yang tidak ditutup); setiap kasus lulus
  saat dijalankan sendiri. Bukan regresi kode.
