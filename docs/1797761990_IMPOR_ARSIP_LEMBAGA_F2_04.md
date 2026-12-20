# F2.04 — Impor arsip lembaga ke instalasi mandiri baru

- **Status**: DONE untuk impor dan uji ujung-ke-ujung dua database. Sisa: uji HTTP impor, tanda "telah keluar" di sisi
  yayasan, dan pembersihan arsip di sisi yayasan (lihat bagian Sisa).
- **Mulai/selesai**: 2026-12-20T17:12+07:00 / 2026-12-20T18:10+07:00
- **Pelaksana**: Claude (AI agent)
- **Keputusan**: K-67 (lembaga yang keluar memakai ekspor arsip + instalasi mandiri baru; satu instalasi = satu ruang kerja).

## Desain
- `org_archive::import_archive(state, ndjson, public_key)` (`backend/crates/edutren-core/src/org_archive.rs`):
  1. verifikasi arsip dulu (tanda tangan, format, SHA-256 tiap bagian) lewat `verify_archive`;
  2. tolak bila instalasi target sudah punya yayasan (`409 IMPORT_TARGET_NOT_STANDALONE`, sesuai K-67);
  3. tulis dalam satu transaksi sistem: bagian inti (`core:*`) dulu sesuai urutan induk-anak, lalu bagian modul
     (`module:*`), memakai `jsonb_populate_recordset ... ON CONFLICT DO NOTHING` seperti `archive::import`;
  4. `core_institutions` menjadi `governance_mode = STANDALONE`; kolom yang menunjuk yayasan asal
     (`foundation_id`, `owner_foundation_id`, `parent_institution_id`) dan akun asal (`installed_by_user_id`,
     `created_by`, `updated_by`, `verified_by`, `actor_user_id`) dikosongkan;
  5. berkas privat ditulis ke penyimpanan setelah commit, dengan SHA-256 dicocokkan.
- Nama tabel inti dan kode modul dari arsip hanya dipercaya bila ada di daftar tetap / katalog.
- Endpoint: `POST /api/v1/org-archive/import` (body `{"ndjson": "..."}`), hanya `is_superadmin`. Kunci publik dari
  `EDUTREN_ARCHIVE_PUBLIC_KEY`; tanpa kunci, `409 ARCHIVE_KEY_MISSING`.
- Pengambilan tabel inti di ekspor kini memakai transaksi sistem dengan predikat eksplisit per lembaga (lihat temuan
  di bawah).

## Temuan selama implementasi
- **Peran orang lintas pemilik**: `core_persons` hanya terlihat bila pemiliknya lembaga aktif (RLS
  `tenant_isolation_persons`), sedangkan `core_person_roles` terlihat per scope. Akibatnya arsip memuat peran orang
  yang orangnya tidak ikut (FK gagal saat impor). Perbaikan: pembacaan tabel inti memakai transaksi sistem dengan
  predikat per lembaga, sehingga orang yang punya peran di lembaga itu ikut diarsipkan. Kejadian ini tertangkap oleh
  uji dua database, bukan uji ekspor saja.
- **Target dua database**: database `edutren_test_target` dibuat di server dev yang sama dengan pemilik
  `edutren_migrator` dan ekstensi `pgcrypto`, `citext`, `btree_gist` (langkah sama dengan
  `infra/dev-db-test.sh --prod-roles`, tanpa menyentuh `edutren_test`). Uji menurunkan URL target dari `DATABASE_URL`
  dengan mengganti nama basis data, sehingga tidak ada rahasia yang dicetak.

## Perubahan
- `org_archive.rs`: `import_archive`, `ImportReport`, `detach_refs`, handler `import_handler`, validasi nama.
- `tests/tenant/tests/org_archive.rs`: uji `arsip_diekspor_lalu_diimpor_ke_instalasi_mandiri_baru`.

## Uji
| Perintah | Hasil |
|---|---|
| `infra/dev-test.sh cargo test -p edutren-tenant-tests --test org_archive` (superuser), dijalankan dua kali | 2 lulus, 2 lulus |
| peran produksi (`edutren_app` + `edutren_migrator`): `cargo test -p edutren-tenant-tests` penuh | 145 lulus, 0 gagal |
| `infra/dev-test.sh cargo test --workspace --no-fail-fast -j 2` | 545 lulus, 0 gagal |
| `cargo clippy --workspace --all-targets -- -D warnings` | OK |
| `cargo fmt --all -- --check` | OK |
| `check_endpoint_guards.py`, `scope_lint.py`, `db_lint.py`, `pii_log_lint.py` | OK, 0 temuan |
| `check_plan.py` | OK (79 tugas, 22 DONE) |

Catatan kejadian selama gate:
- Run workspace pertama gagal karena ICE rustc (`index out of bounds` di `rustc_incremental::persist::load`,
  cache incremental korup). Tindakan: menghapus `debug/incremental` di volume `edutren_target`, lalu build ulang.
  Hasil di atas berasal dari build ulang itu.
- Uji negatif `IMPORT_TARGET_NOT_STANDALONE` meninggalkan baris `core_foundations` "Yayasan Target" di
  `edutren_test_target`, sehingga run kedua gagal. Perbaikan: baris itu sekarang dihapus setelah asersi
  (dijalankan juga bila impor gagal seperti yang diharapkan), dan baris sisa dibersihkan manual.

Uji ujung-ke-ujung memeriksa: lembaga terimpor `STANDALONE` tanpa yayasan; jumlah baris tiap bagian di target sama
dengan manifest; digest data modul identik; lembaga lain tidak ikut; impor ulang tidak menyisipkan apa pun; target
berisi yayasan ditolak.

## Sisa
1. **Uji HTTP** impor (403 untuk non-superadmin, 409 bila kunci hilang atau target bukan mandiri).
2. **Tanda "telah keluar"** dan pengarsipan/penghapusan lembaga di sisi yayasan belum dibuat.
3. **Akun pengguna** tidak diarsipkan; kolom akun dikosongkan. Admin lembaga perlu masuk ulang di instalasi baru.
4. **Cache registri modul** pada instalasi target tidak dibuang otomatis setelah impor (TTL 5 detik menjaga batas).
5. **Verifikasi token lisensi** instalasi target belum diperiksa di jalur impor (lisensi diperiksa saat setup).
