# WP-3.2 — Registri Katalog, Resolver Dependensi, Kapabilitas, Invalidasi Cache

- **Tanggal**: 2026-12-15
- **Milestone**: M3
- **Tugas**: T-210, T-212, T-245, T-121, T-120
- **Keputusan terkait**: K-06 (satu modul Academic), K-25 (dependensi manifest), K-26 (tanda tangan paket opt-in)

## Tujuan

Modul dapat dipasang dari katalog berbasis manifest (bukan enum tertutup), dependensi
dan kapabilitas dievaluasi sebelum perubahan, kanal pembayaran mengikuti modul penyedia,
dan perubahan status modul di satu instance terlihat di instance lain ≤ 5 detik.

## Yang dikerjakan

### T-210 — Tabel registri dan katalog dari manifest
- Migrasi `20261210000048_module_registry_catalog.sql`: `core_module_catalog`,
  `core_module_versions` (manifest JSONB, sha256, tanda tangan, status rilis),
  `core_instance_modules` (versi terpasang, state, runtime, skema); perluasan
  `core_workspace_modules` (`installed_version`, `state`, `data_policy`, `settings`).
  `is_enabled` tetap menjadi sumber perilaku; `state` metadata transisi sampai T-213.
- `edutren-core/src/module_catalog.rs`: katalog bawaan dari `module_manifests.json`
  (dibangkitkan `gen_module_manifests.py` dari 35 manifest crate + 4 manifest platform),
  pemetaan ke `ModuleSpec`, dan `has_capability(enabled, capability)`.
- `registry.rs`: `sync_catalog()` idempoten saat start (dipanggil `edutren-server`),
  `catalog()` membaca `core_module_versions` (rilis terbaru non-YANKED) dengan
  fallback konstanta bila tabel kosong.
- `apps/mod.rs`: `list_apps` dari katalog tabel; pasang/copot memakai id string,
  jadi modul baru muncul tanpa kompilasi ulang. `kind` ikut dikirim ke UI.

### T-212 — Resolver dependensi
- `edutren-shared/src/module_resolver.rs` (fungsi murni, tanpa DB): `requires`
  (rentang versi `*`, `=`, `^`, `~`, `>=`, `>`, `<=`, `<`), `recommends`, `conflicts`,
  kapabilitas `provides`/`requires` (wajib/opsional), prasyarat `inheritable` yang
  boleh dipenuhi instalasi yayasan, deteksi siklus, rencana pasang berurutan
  (prasyarat dulu), rencana copot, dan pesan siap tampil per kode:
  `MODULE_NOT_FOUND`, `MODULE_CYCLE`, `MODULE_CONFLICT`, `MODULE_DEPENDENCY_MISSING`,
  `MODULE_CAPABILITY_MISSING`, `MODULE_VERSION_INCOMPATIBLE`, `MODULE_DEPENDENT_ACTIVE`.
- BR-MOD-01/02 aktif: `install_module` memasang prasyarat keras dalam satu transaksi;
  `disable_module` menolak (409, BR-MOD-02) bila masih ada dependen keras aktif.
  Kapabilitas opsional tanpa penyedia hanya dilaporkan (`recommended`/tersembunyi), bukan galat.

### T-245 — Registri kapabilitas dan modul platform
- Empat manifest `kind: platform` di `edutren-core/platform-modules/`:
  `files` (`files.storage`), `notifications` (`notifications.send`),
  `payments_gateway` (`payments.gateway`), `webhooks` (`integration.webhooks`).
  Skema manifest dilonggarkan: `data.tables` boleh kosong untuk `kind: platform`.
- `invoicing` menyatakan kebutuhan opsional `payments.gateway`.
- `GET /api/v1/invoicing/payment-channels` mengembalikan kanal tersedia dan yang
  tersembunyi berdasarkan modul aktif; tanpa penyedia, VA/QRIS tidak ditawarkan
  (bukan galat). UI Apps memfilter pilihan kanal pada aksi "Catat pembayaran".

### T-121 — Invalidasi cache lintas instance
- `pg_notify('edutren_module_registry', '<scope>:<id>')` setelah pasang/copot;
  listener `LISTEN` di tiap instance membuang cache. `spawn_invalidation_listener`
  kini `async` dan menyelesaikan `LISTEN` sebelum start selesai (tidak ada jendela
  perubahan yang terlewat saat boot), lalu menyambung ulang di latar bila koneksi putus.
- TTL cache diturunkan 60 → 5 detik sebagai batas atas keterlambatan bila NOTIFY terlewat.
- Uji DB: dua registri, instance penulis mencopot modul, instance pembaca melihat
  perubahan < 5 detik.

### T-120 — Cakupan `ModuleCode::Academic`
- Keputusan K-06 ditegaskan: **satu** modul `academic`, profil per rumpun; modul khusus
  PT dengan integrasi/siklus rilis sendiri tetap terpisah (`pddikti_connector`,
  `repository`, `journal`, `quality_assurance`, `lppm_activities`). `higher_ed`
  tetap digerbang `ModuleCode::Academic`; tidak ada migrasi data atau kode baru.

## Gate (tanpa build)

| Perintah | Hasil |
|---|---|
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --workspace --all-targets -j 1 -- -D warnings` | 0 |
| `cargo test --workspace --lib -j 1` | ok (edutren-shared 32, edutren-core 49, modul-modul ok) |
| `cargo test -p edutren-tenant-tests -- --test-threads=1` | 14 berkas uji ok (termasuk `module_registry` 3/3) |
| `check_endpoint_guards.py` | 200/200 tulis, 176/176 baca ber-guard |
| `db_lint.py` / `scope_lint.py` | OK / 121 temuan (baseline 122) |
| `check_plan.py` | 129/129 tugas, 46 WP |
| `gen_module_manifests.py --check` | 0 basi (35 + 4 platform) |
| `validate_manifests.py` (modul + platform) | OK |
| `gen_module_openapi.py --check` | 0 basi (257 path) |
| `gen_event_catalog.py --check` / `check_event_contracts.py` | mutakhir / 0 masalah |
| `check_module_conformance.py` | 35/35 |
| `edutren_pack.py self-test` / `gen_module_migration.py --self-test` | OK |
| `bun run check-types` | 5 paket ok, 0 error |

## Catatan dan batasan

- `state`/`data_policy`/`settings` di `core_workspace_modules` baru disiapkan; mesin
  lifecycle penuh (dry-run, kompensasi, audit operasi) tetap T-213.
- `core_module_catalog`/`core_module_versions` bersifat global (bukan per tenant);
  `core_instance_modules` mengikuti pola tabel inti lain. `sync_catalog` menulis
  dengan koneksi pool biasa (tidak ber-RLS), sebagaimana tabel inti lain yang belum
  ber-RLS.
- Modul platform belum punya binary/rute sendiri; manifest + kapabilitasnya yang
  menjadi kontrak (implementasi penyedia `payments.gateway` = WP-10.2).
- `scope_lint` turun 1 temuan karena `catalog()` memakai predikat `status`; baseline
  sengaja tidak diperbarui agar penurunan terlihat (jalankan `--update` saat ingin menyamakan).
- Invalidasi cache tetap memakai koneksi `LISTEN` per instance; jumlah instance
  produksi kecil sehingga belum perlu pub/sub terpisah.
