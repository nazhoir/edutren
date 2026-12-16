# WP-5.2 — Runner migrasi per modul dan templat RLS dari manifest (T-221, T-224, T-204)

- Tanggal: 2026-12-16
- Milestone: M5
- Task: T-221, T-224, T-204 (sisa generator/T-204)
- Status: **SELESAI** untuk runner, registry, pemetaan `legacy`, generator tenancy, dan gerbang lint kebijakan RLS. Pemisahan fisik tabel modul ke skema/berkas per modul (P6/P7 dokumen 10) tetap di T-222.

## 1. Registry dan runner migrasi modul (T-221)

Migrasi `20261210000059_module_migrations.sql`:

```sql
core_module_migrations (module_id, version, name, checksum, legacy, applied_at, execution_ms)
PRIMARY KEY (module_id, version)
```

`backend/crates/edutren-core/src/migrate/mod.rs`:

| Fungsi | Isi |
|---|---|
| `load_dir(dir)` | membaca `*.sql`, nama wajib `NNNN_nama.sql` (angka > 0), checksum SHA-256 isi berkas, urut versi, versi ganda ditolak |
| `apply(pool, module_id, migrations)` | `pg_advisory_lock(hashtext('edutren:module-migrations:<id>'))` pada satu koneksi, satu transaksi per berkas (`SET LOCAL app.bypass_rls='on'`), catat checksum + durasi; versi tercatat dengan checksum berbeda → `409 MODULE_MIGRATION_CHECKSUM`; `legacy` dilewati |
| `apply_installed(pool, root)` | menerapkan `<root>/<module_id>/*.sql` untuk setiap subfolder; folder tidak ada = 0 |
| `backfill_legacy(pool, migrator)` | mencatat setiap baris `_sqlx_migrations` yang sukses sebagai `legacy = TRUE`, `module_id` ditentukan tabel yang dibuat migrasi menurut manifest `data.tables` (seri → id modul terkecil; tanpa tabel dikenal → `core`); idempoten |

Startup (`bins/edutren-server/src/main.rs`): setelah migrasi inti, `backfill_legacy` lalu `apply_installed(<EDUTREN_MODULES_DIR>/migrations)`. Migrasi data modul tunduk FORCE RLS, jadi runner memasang bypass per transaksi seperti `begin_system_tx`.

`module_catalog::DataInfo` sekarang membaca `tenant_column` dan `tables` dari manifest (sudah ada di manifest dan `module_manifests.json`, sebelumnya diabaikan serde).

## 2. Templat RLS/FORCE dari manifest (T-224/T-204)

- `tools/analysis/gen_module_migration.py <module_id> --table <tabel>` mencetak potongan tenancy standar dari `data.tables` manifest: kolom `scope_type`/`scope_id`, indeks keyset `(scope_type, scope_id, id)`, `ENABLE`+`FORCE ROW LEVEL SECURITY`, kebijakan `tenant_isolation_<tabel>` dengan `edutren_scope_allowed(scope_type, scope_id)`. Tabel yang tidak dideklarasikan ditolak kecuali `--allow-new`.
- `--self-test` membuktikan potongan itu dikenali parser lint sebagai ber-RLS, ber-FORCE, dan berkebijakan; potongan tanpa `CREATE POLICY` terdeteksi sebagai tabel ber-tenant tanpa kebijakan.
- `tools/analysis/db_lint.py` menambah pemeriksaan **`rls_no_policy`**: tabel ber-`scope_type`/`scope_id` tanpa kebijakan `edutren_scope_allowed` (harfiah atau lewat loop `FOREACH ... ARRAY[...]`) menggagalkan lint. Parser tenancy dipisah (`tenancy_facts`/`file_tenancy`) dan membaca FORCE dinamis secara berurutan seperti penerapan migrasi.
- Daftar beku diperbarui: 5 tabel ber-scope tanpa RLS/kebijakan (`core_context_memberships`, `core_mobile_brand_configs`, `core_workspace_domains`, `core_workspace_entitlements`, `core_workspace_modules`) tercatat sebagai hutang `rls_missing` + `rls_no_policy`, sesuai temuan T-020.

## 3. Uji

| Perintah | Hasil |
|---|---|
| `cargo test -p edutren-tenant-tests --test module_migrations -- --test-threads=1` | **5 lulus** |
| `cargo test -p edutren-core --lib -j 1` | 74 lulus (3 uji baru: nama berkas, tabel dari SQL, pemetaan modul) |
| `cargo clippy -p edutren-core -p edutren-server --all-targets -j 1 -- -D warnings` | 0 |
| `cargo fmt --all -- --check` | 0 |
| `python tools/analysis/gen_module_migration.py --self-test` | OK |
| `python tools/analysis/db_lint.py` | OK (baseline baru: `rls_no_policy` 5) |
| `python tools/analysis/check_module_conformance.py` | 35 modul lulus |
| `check_endpoint_guards.py` | 200/200 tulis, 177/177 baca |
| `scope_lint.py` | OK (121, baseline 122) |
| `check_plan.py` | 129/129 tugas, 46 WP |

Uji DB `module_migrations`:

- `runner_menerapkan_migrasi_dan_mencatat_checksum` — tabel modul dibuat, baris registry menyimpan nama/checksum SHA-256 (32 byte), penerapan ulang 0.
- `checksum_berubah_ditolak` — isi berkas diubah → `409 MODULE_MIGRATION_CHECKSUM`.
- `migrasi_gagal_tidak_meninggalkan_catatan` — SQL rusak → `400 MODULE_MIGRATION_FAILED`, tidak ada baris registry (transaksi per berkas).
- `migrasi_lama_dicatat_legacy_pada_modul_pemilik` — backfill idempoten, `academic` dan `core` punya baris `legacy`, jumlah baris `legacy` = jumlah `_sqlx_migrations` sukses.
- `folder_modul_terpasang_diterapkan` — `apply_installed` menerapkan subfolder modul, kedua kali 0, folder tidak ada 0.

## 4. Belum selesai / batas

- **Pemisahan fisik** tabel modul ke `crates/modules/*/migrations/` dan skema `m_*` (P6/P7 dokumen 10) belum dilakukan; semua DDL masih di `backend/migrations/` dan dicatat `legacy`. Runner sudah siap menerima migrasi modul saat itu terjadi.
- **Paket modul belum membawa folder migrasi**: `build-module-artifacts.sh` baru menyalin binary. Saat ada paket yang membawa `migrations/<module_id>/`, runner langsung menerapkannya tanpa perubahan kode.
- **Backfill `legacy` tidak menegakkan checksum berkas lama** (berkas inti tidak dibaca ulang); yang dijaga adalah checksum migrasi modul baru.
- **`rls_no_policy` untuk tabel anak** yang memakai kebijakan `EXISTS` ke induk (tanpa `edutren_scope_allowed`) akan dilaporkan; belum ada tabel seperti itu, tetapi templat T-204 menuntut `scope_*` di setiap tabel modul sehingga pola itu tidak dianjurkan.
