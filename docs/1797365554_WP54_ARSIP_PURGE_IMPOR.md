# WP-5.4 — Arsip, hapus permanen, impor data modul (T-225, T-214, T-227)

- Tanggal: 2026-12-16
- Milestone: M5
- Task: T-225 (arsip/impor/purge), T-214 (kebijakan copot), T-227 (backup per modul)
- Status: **SEBAGIAN** — arsip NDJSON berversi, hapus permanen berurutan FK, impor idempoten, `protected_tables`, persetujuan yayasan, cadangan/pemulihan `pg_dump -n m_<modul>`, dan role DB per modul `edutren_mod_<modul>` sudah berjalan dan teruji (2026-12-16). Retensi arsip otomatis, pencopotan level instance, dan autentikasi `peer` role modul (butuh PostgreSQL Linux) belum.

## 1. Arsip dan impor (T-225)

`backend/crates/edutren-core/src/archive.rs`:

| Fungsi | Isi |
|---|---|
| `export(pool, scope_type, scope_id, module)` | tabel modul dari manifest (`data.tables`) ∩ tabel ber-`scope_type`/`scope_id` ∩ bukan `uninstall.protected_tables`; baris diurutkan `to_jsonb` (deterministik tanpa mengandaikan PK); NDJSON: baris 1 manifest `edutren-archive/1` (modul, ruang kerja, waktu, `{name, rows, sha256}` per tabel), baris berikutnya `{"table", "rows"}`; checksum SHA-256 seluruh isi |
| `import(pool, ndjson)` | verifikasi format (`ARCHIVE_FORMAT_UNSUPPORTED`), checksum tiap tabel (`409 ARCHIVE_CHECKSUM`), dan ruang kerja setiap baris (`400 ARCHIVE_SCOPE_MISMATCH`) sebelum menulis; tulis per tabel `INSERT … SELECT * FROM jsonb_populate_recordset(…) ON CONFLICT DO NOTHING` dalam satu transaksi `app.bypass_rls='on'` (idempoten) |
| `purge(pool, scope_type, scope_id, module)` | urut anak→induk dari graf FK `pg_constraint` dalam satu transaksi; tabel di luar daftar modul dan `protected_tables` tidak disentuh; kegagalan rujukan dijawab `409 PURGE_BLOCKED` dengan nama tabel |

Urutan FK dihitung `topo_sort` (induk dulu untuk impor, kebalikannya untuk purge), siklus diurutkan menurut nama agar deterministik.

## 2. Antarmuka siklus hidup (T-214)

Tiga endpoint di `/api/v1/apps/{code}` (core, ADMIN):

| Endpoint | Perilaku |
|---|---|
| `POST /{code}/archive` | ekspor lalu simpan isi arsip di `core_tenant_archives` (checksum, jumlah baris, pembuat); data tetap utuh |
| `POST /{code}/purge` | wajib ada arsip modul pada ruang kerja itu (`409 ARCHIVE_REQUIRED`); hanya dari konteks **yayasan/superadmin** (`403 FOUNDATION_APPROVAL_REQUIRED` bila token lembaga); hapus permanen berurutan FK |
| `POST /{code}/import` | pulihkan dari arsip tersimpan (`{archive_id}`), aman diulang |

Semua aksi dicatat di `core_audit_logs` (`ARCHIVE:<modul>` / `PURGE:<modul>` / `IMPORT:<modul>`, `entity_table = core_tenant_archives`). Kebijakan nonaktifkan yang sudah ada (`BR-MOD-02` menolak copot selama ada dependen aktif) tidak berubah dan tetap menyimpan data, sehingga pasang ulang setelah nonaktifkan memulihkan data seperti sebelumnya.

Migrasi `20261210000062_tenant_archives.sql` membuat `core_tenant_archives` (RLS + FORCE + kebijakan `edutren_scope_allowed`), sehingga arsip satu ruang kerja tidak terbaca ruang kerja lain.

`module_catalog::CatalogManifest` kini membaca blok `uninstall` (`default_policy`, `allow_purge`, `protected_tables`) yang selama ini diabaikan serde.

## 3. Uji dan gerbang

| Perintah | Hasil |
|---|---|
| `cargo test -p edutren-tenant-tests --test archive_workspace -- --test-threads=1` | **2 lulus** (baru) |
| `cargo test -p edutren-core --lib -j 1` | 77 lulus (3 uji baru: urutan topo, validasi nama tabel, checksum) |
| `cargo clippy -p edutren-core --all-targets -j 1 -- -D warnings` | 0 |
| `cargo fmt --all -- --check` | 0 |
| `python tools/analysis/db_lint.py` | OK |
| `python tools/analysis/check_module_conformance.py` | 35 modul lulus |
| `check_endpoint_guards.py` | 200/200 tulis, 177/177 baca |
| `scope_lint.py` | OK |
| `check_plan.py` | 129/129 tugas, 46 WP |

Uji DB `archive_workspace.rs`:

- `arsip_purge_impor_roundtrip_dan_idempoten` — ekspor 2 siswa, purge menghapus 2 baris, ruang kerja lain utuh, impor memulihkan 2 baris, ekspor ulang menghasilkan hash per tabel **sama**, impor kedua tidak menambah baris.
- `arsip_ruang_kerja_lain_dan_checksum_berubah_ditolak` — manifest diubah ke ruang kerja lain → `ARCHIVE_SCOPE_MISMATCH`; isi tabel diubah → `ARCHIVE_CHECKSUM`; format `edutren-archive/2` → `ARCHIVE_FORMAT_UNSUPPORTED`; modul asing → `MODULE_UNKNOWN`.

## 4. Sisa dan batas

| Butir | Status |
|---|---|
| Retensi arsip (hapus arsip lama otomatis) | belum; `core_tenant_archives` tumbuh tanpa batas — `shortcut`, tambahkan job retensi saat volume arsip nyata |
| Penyimpanan arsip di file service | isi arsip disimpan di kolom `TEXT` (satu baris per arsip); pindah ke file service saat arsip puluhan MB |
| Arsip per tabel PII / `protected_tables` | filter `protected_tables` sudah dipakai, tetapi modul yang `allow_purge: false` belum ditolak eksplisit (belum ada manifest seperti itu) |
| Pencopotan level instance (T-214) | belum; perlu penghitung pemakai instance |
| T-227 `pg_dump -n m_<modul>` + role `edutren_mod_<modul>` | **SEBAGIAN**: skema per modul selesai (T-222d); cadangan/pemulihan satu modul (`m_appraisals`) berhasil di database uji + 36 role `edutren_mod_<modul>` lewat `infra/postgres/module-roles.sql` (isolasi skema teruji via `SET ROLE`); sisa autentikasi `peer` butuh PostgreSQL Linux (T-290 B) - lihat §5 |
| T-225 "berfungsi untuk lembaga yang lepas dari yayasan (BR-ORG-05)" | alur arsip per ruang kerja sudah mendukung; uji khusus pelepasan lembaga menyusul bersama T-255 (relasi lintas lembaga) |

## 5. Cadangan/pemulihan per modul dan role sidecar (T-227, 2026-12-16)

Prasyarat T-222(d) selesai: seluruh 210 tabel modul berada di 36 skema `m_<modul>`.

| Butir | Isi |
|---|---|
| `infra/postgres/module-roles.sql` | idempoten; untuk tiap skema `m_<modul>` membuat role `edutren_mod_<modul>` (LOGIN, NOINHERIT, NOBYPASSRLS, tanpa kata sandi), `GRANT USAGE` hanya di skema itu, DML semua tabel/urutan di skema itu, plus `ALTER DEFAULT PRIVILEGES` untuk tabel baru |
| Uji isolasi (DB dev) | `SELECT count(*) FROM pg_roles WHERE rolname LIKE 'edutren_mod_%'` = 36; `has_schema_privilege('edutren_mod_cbt','m_cbt','USAGE')` = t, `...('m_invoicing','USAGE')` = f; `has_table_privilege('edutren_mod_cbt','m_invoicing.mod_invoices','SELECT')` = f, `...('public.core_users','SELECT')` = f; `SET ROLE edutren_mod_cbt` lalu `SELECT count(*) FROM m_cbt.cbt_exams` = 0 (RLS tanpa konteks), `SELECT ... FROM m_invoicing.mod_invoices` = `permission denied for schema m_invoicing` |
| Uji pulih satu modul | `pg_dump -U edutren -d edutren_dev -Fc -n m_appraisals -f /tmp/m_appraisals.dump`; DB uji dibuat dari dump skema penuh, tabel `m_appraisals.*` di-drop, lalu `pg_restore -n m_appraisals --exit-on-error`; hasil: 2 tabel pulih, RLS+FORCE `t`, 2 policy, `edutren_app`/`edutren_mod_appraisals` USAGE+SELECT `t` |
| Temuan | `pg_dump -n m_<modul>` tidak menyertakan `CREATE SCHEMA`; bila skema belum ada di DB tujuan, buat skema + `GRANT USAGE` dulu (prosedur di runbook §2a) |
| Sisa | autentikasi `peer` (`pg_hba.conf`/`pg_ident.conf`, soket Unix) menunggu host PostgreSQL Linux (T-290 B); di dev uji memakai `SET ROLE` |

Uji dan gerbang sesi ini tidak menambah migrasi/kode Rust baru; `db_lint`/`scope_lint`/`check_plan` tetap OK.
