# Gerbang Uji Andal

## Informasi Task
- ID: 1797691409
- Tugas: F0.11
- Keputusan terkait: —
- Status: DONE
- Dibuat: 2026-12-19T21:43:29+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
Sebelum tugas ini, `cargo test --workspace` gagal 4 dari 497 uji:
- `backend/tests/tenant/tests/crud_export.rs::ekspor_pegawai_memvaskan_nik` mengharapkan header ekspor lama.
  Ekspor pegawai (`backend/crates/modules/mod-employees/src/lib.rs`, `export_employees`) kini memuat kolom
  klasifikasi pegawai (kontrak K-66).
- `backend/tests/tenant/tests/module_scope.rs`: dua uji Yayasan gagal saat paralel karena berbagi katalog modul.
- `backend/tests/tenant/tests/service_accounts.rs::kunci_api_berperan_terbatas_dan_rotasi_langsung_berlaku`
  gagal sesekali (401 `API_KEY_INVALID`) saat paralel.
- Uji tenant menulis fixture ke `edutren_dev` lewat `DATABASE_URL`, sehingga basis data dev pemilik kotor.

## Fitur/Target
- [x] `cargo test --workspace` hijau tiga kali berturut-turut tanpa `--test-threads=1`.
- [x] Ekspektasi ekspor pegawai selaras dengan kontrak ekspor yang berlaku.
- [x] Uji yang mengubah katalog atau kunci bersama diserialkan atau diisolasi fixture-nya.
- [x] Uji memakai database uji sendiri (`edutren_test`), bukan `edutren_dev`.

## Solusi & Rencana
1. **Ekspektasi ekspor**: header di `crud_export.rs` diselaraskan dengan kontrak K-66:
   `nik_masked,nama,nomor_anggota,jenis_pegawai,kategori_tenaga_kerja,peran_fungsional,status_kepegawaian,pendidikan,jabatan,satminkal,verifikasi_data,status`.
   Kode ekspor tidak diubah.
2. **Serialisasi uji**: `module_scope.rs`, `module_packages.rs`, `scheduler.rs`, `service_accounts.rs`, dan
   `outbox.rs` memakai `static CATALOG_LOCK: tokio::sync::Mutex<()>` yang dikunci di awal setiap uji yang
   mengubah keadaan bersama. `scheduler.rs` juga menghapus baris `core_scheduled_jobs` sisa (`test.echo`,
   `test.fail`) sebelum insert, karena kolom `code` unik. `service_accounts.rs` memakai
   `#[tokio::test(flavor = "multi_thread", worker_threads = 2)]` pada uji yang relevan.
3. **Basis data uji**:
   - `infra/dev-db-test.sh [--reset]`: membuat `edutren_test` di container `edutren-db` dengan ekstensi
     `pgcrypto`, `citext`, `btree_gist`. Menolak nama yang tidak mengandung `test` dan menolak `edutren_dev`.
     `--reset` hanya men-drop `edutren_test`.
   - `infra/dev-test.sh <perintah>`: menjalankan perintah lewat `infra/dev-rust.sh` dengan `DATABASE_URL`
     menunjuk `edutren_test`. `backend/.env` tidak diubah, karena dotenvy tidak menimpa variabel yang sudah ada.
   - `infra/dev-db-reset.sh` tetap untuk DB dev pemilik dan tidak diubah.
4. **Format**: `rustfmt --edition 2024` dijalankan pada lima berkas uji yang diubah.

## Progress
### Sudah Dikerjakan
- Semua butir solusi 1–4 di atas.
- `edutren_dev` tidak disentuh oleh run uji: jumlah `core_users` ber-domain `@example.test` tetap 1156
  sebelum dan sesudah run. Fixture uji masuk ke `edutren_test` (39 baris setelah run pertama).

### Belum Dikerjakan
- Pembersihan fixture lama di `edutren_dev` (1156 pengguna `@example.test`, data dari run sebelum tugas ini).
  Butuh konfirmasi pemilik karena menghapus data dev (`infra/dev-db-reset.sh --ya`).
- Penjelasan akar sebab 401 sporadis `kunci_api_berperan_terbatas_dan_rotasi_langsung_berlaku` belum ditemukan.
  Uji ini lulus pada tiga run gerbang dan pada semua run setelah serialisasi. Dicatat sebagai risiko.

## Gate
| Perintah | Hasil |
|---|---|
| `infra/dev-rust.sh cargo fmt --all -- --check` | Gagal sebelum rustfmt pada lima berkas uji (baris kosong sisa penyisipan lock). Setelah `rustfmt` pada berkas itu: exit 0 |
| `infra/dev-rust.sh cargo clippy --workspace --all-targets -- -D warnings` | exit 0, 0 galat |
| `infra/dev-test.sh cargo test --workspace --no-fail-fast` (run 1) | exit 0, 497 lulus, 0 gagal |
| `infra/dev-test.sh cargo test --workspace --no-fail-fast` (run 2) | exit 0, 497 lulus, 0 gagal |
| `infra/dev-test.sh cargo test --workspace --no-fail-fast` (run 3) | exit 0, 497 lulus, 0 gagal |
| Sebelum tugas, `infra/dev-rust.sh cargo test --workspace` (run tiga berturut-turut sebelum pemisahan DB, tanpa `--test-threads=1`) | exit 0, 497 lulus, 0 gagal, tiga kali |
| Jumlah `core_users` `@example.test` di `edutren_dev` sebelum/sesudah run | 1156 / 1156 |

Log run: berkas di folder scratchpad sesi (`testdb1.log`, `testdb2.log`, `testdb3.log`).
