# F4.11 — Audit impor data massal (validasi dan pembatalan)

- **Status**: SEBAGIAN (audit). Lingkup F4.11 belum terpenuhi: pembatalan impor tidak ada, wali dan saldo awal keuangan belum ada impornya, dan kriteria uji 10.000 baris belum lulus (perkiraan ukuran body melebihi batas).
- **Waktu**: 2026-12-20T23:50:17+07:00
- **Dasar**: `docs/implementation-plan/TASKS.md` F4.11 — impor siswa, GTK, wali, saldo awal keuangan dari XLSX/CSV: pratinjau, validasi per baris, transaksi tunggal, laporan galat, pembatalan impor. Kriteria: uji impor 10.000 baris di bawah batas waktu yang ditetapkan di NFR.

- **Pembaruan 2026-12-22**: templat Excel, pratinjau, dan galat per baris selesai untuk siswa, pegawai, wali, dan tabel lain; lihat [1797957832](1797957832_IMPOR_EXCEL.md). Yang masih terbuka: pembatalan impor, saldo awal keuangan, dan angka waktu NFR. Matriks di bawah menggambarkan keadaan saat audit.

## Matriks lingkup vs kode
| Kebutuhan | Siswa (`POST /students/import`) | GTK (`POST /employees/import`) | Wali | Saldo awal keuangan |
|---|---|---|---|---|
| Pratinjau | tidak (G-07) | ya: `dry_run` default `true` | belum ada | belum ada (B-02 Belum) |
| Validasi per baris | semua baris divalidasi dulu, tetapi hanya baris pertama yang salah yang dilaporkan, tanpa nomor baris | ya: `issues` dengan `line`, `field`, `message` | — | — |
| Transaksi tunggal | ya (satu `tx`, commit di akhir) | ya (rollback bila `dry_run` atau ada galat) | — | — |
| Laporan galat | tidak; NIK ganda dilewati diam-diam (`ON CONFLICT DO NOTHING`) | ya | — | — |
| Pembatalan impor | tidak ada | tidak ada | — | — |

## Bukti kode
- `backend/crates/modules/mod-students/src/lib.rs` `import_students`: `validate(row)?` dalam loop mengembalikan galat pertama saja. Setelah itu baris disisipkan dalam satu transaksi.
- `backend/crates/modules/mod-employees/src/reports.rs` `import`: `ImportQuery.dry_run` default `true`; `tx.rollback()` bila `dry_run` atau `issues` tidak kosong.
- Batas body global `MAX_BODY_BYTES = 2 MiB` (`backend/bins/edutren-server/src/main.rs`); tidak ada `DefaultBodyLimit` khusus untuk impor siswa atau pegawai. Timeout permintaan 60 detik.
- Tidak ada uji impor di `backend/tests` untuk siswa atau pegawai.

## Temuan
1. **Ukuran payload 10.000 baris siswa (perkiraan).** Satu baris contoh (17 kolom) menghasilkan sekitar 3,8 MiB untuk 10.000 baris, di atas batas 2 MiB. Ini perkiraan dari JSON, belum diukur dengan permintaan nyata; uji nyata diperlukan.
2. **Batas waktu NFR tidak didefinisikan untuk impor.** Kriteria F4.11 merujuk ke "batas waktu yang ditetapkan di NFR". `docs/03-requirements/non-functional-requirements.md` tidak memuat angka waktu untuk impor. NFR-PERF-02 hanya memuat uji memori (100.000 baris, RSS tidak linear) dan mengharuskan pemrosesan per blok. Implementasi impor siswa memuat seluruh baris dalam memori dan satu transaksi.
3. **Pembatalan impor tidak ada.** Tidak ada ID batch, tidak ada tabel riwayat impor, dan tidak ada endpoint pembatalan pada kedua modul.
4. **Wali dan saldo awal keuangan belum ada impornya.** `docs/modules/wallet.md` B-02 "Impor saldo awal/topup" berstatus Belum.
5. **Impor siswa tanpa laporan galat per baris** (sudah tercatat sebagai G-07 di `docs/modules/students.md`).

## Yang sudah benar
- Validasi berjalan sebelum penyisipan; satu baris tidak valid tidak menyisakan data parsial (siswa dan pegawai).
- Pegawai: `dry_run` memungkinkan pratinjau tanpa menulis; laporan galat memuat nomor baris dan field.

## Perubahan
- Tidak ada perubahan kode atau dokumen modul di audit ini.

## Belum / keputusan
- Keputusan pemilik: (a) batas waktu impor 10.000 baris (angka konkret untuk NFR), (b) apakah impor besar dijalankan asinkron dengan tugas latar (sejalan dengan NFR-PERF-03 "tugas massal berjalan asinkron"), (c) apakah pembatalan berbentuk batch (undo) atau hanya dry-run sebelum commit.
- Uji nyata: impor 10.000 baris siswa dan pegawai melalui gateway (ukur status 413, waktu, dan RSS).
- Implementasi wali, saldo awal keuangan, dan pembatalan batch belum dimulai.
