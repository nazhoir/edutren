# Isian yang terkunci dan uji klik menyeluruh

## Informasi Task
- ID: 1798022314
- Tugas: permintaan pemilik; lanjutan [1797991909](1797991909_UI_UX_DAN_PAPAN_JADWAL.md), terkait F4.02
- Keputusan terkait: K-78 (mengubah K-53 butir 4 untuk kolom yang disebut)
- Status: DONE
- Dibuat: 2026-12-23T17:38:34+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
- Harga, kuota, dan waktu tidak dapat diubah setelah data dibuat pada layar yang hanya punya jalur generik.
- Modul ajar dan soal CBT tidak dapat diubah setelah disimpan.
- Siswa kelompok penugasan tidak dapat ditambah dari layar.
- Banyak alur belum pernah diklik dari awal sampai tersimpan. Uji klik menemukan aksi yang selalu ditolak server, isian yang hilang tanpa pesan, dan data yang tampil sebagai id.

## Fitur/Target
- [x] Kolom harga, kuota, dan waktu dapat diubah sampai datanya final.
- [x] Modul ajar dan soal CBT dapat diubah; soal terkunci setelah ada jawaban.
- [x] Dialog **Bagi siswa** membagi satu kelas ke beberapa guru.
- [x] Dialog **Atur anggota** mengisi satu rombel sekaligus, termasuk memindahkan siswa.
- [x] Form hanya menampilkan isian yang diterima server dan menandai yang wajib.
- [x] Halaman detail dengan tab anak, tambah dari tab, dan tombol aksi.
- [x] Portal guru, siswa, dan wali menampilkan nama, bukan id, untuk semua layar.
- [x] Formulir SKPI diuji dari isian sampai cetak.

## Solusi & Rencana
- Jalur generik: `TYPED_VALUES`, `CLASS_RECORD` (`gen_writable_columns.py`), `NOT_CREATABLE`, `EDITABLE_WHILE` (`generic_crud.rs`).
- Kontrak isian: `BODY_FIELDS`, `BODY_REQUIRED`, `ACTION_BODY` di `capabilities.ts`, dibangkitkan dari struct Rust.
- Rombel: `edutren-core/src/classes.rs` menjadi satu-satunya penulis keanggotaan; dipakai dialog rombel, formulir siswa, dan impor Excel.
- Portal: `portal_self::staff_actor`, `add_names`; `portalTables.ts` di web.
- Migrasi:
  - `…133_attendance_recent`: indeks daftar presensi.
  - `…134_skpi_without_copies`: SKPI membaca data akademik langsung.
  - `…135_record_attachments`: berkas pada catatan.
  - `…136_class_name_per_institution`: nama rombel unik per lembaga.
  - `…137_home_class_follows_membership`: rombel dari formulir siswa menjadi keanggotaan.
  - `…138_leave_days_on_employee`: hari cuti lama dipindah ke id pegawai.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x].
- Cacat lama yang ditemukan uji klik dan ikut diperbaiki:
  - Rombel di formulir siswa tidak pernah masuk ke jadwal, nilai, dan tagihan.
  - Presensi pegawai dari layar tidak dihitung pada slip gaji, karena cuti dan gaji memakai id orang.
  - Semua layar portal pegawai menolak guru (403).
  - Siswa tidak dapat meminta konseling (500).
  - Portal dompet mengirim hash PIN dan sidik jari.
  - Beri akses berkas BK selalu ditolak karena format tanggal.
  - Tombol koreksi tagihan, isi saldo, dan bayar angsuran tampil pada status yang pasti ditolak.
  - Lembaga tidak dapat membuka rincian tahun ajaran, semester, dan mapel milik yayasan yang ada di daftarnya (404).
  - Status penilaian kinerja dan beberapa status lain tampil sebagai kode; "Diputuskan oleh" tampil sebagai id.
- `tools/analysis/inventory.py` mengenali `portal_self::staff_actor` sebagai penjaga izin, sama seperti `portal_self::actor`.
### Belum Dikerjakan
- 14 jenis data tanpa jalur tulis di server: diselesaikan di [1798028509](1798028509_CRUD_14_CATATAN_PETUGAS.md).
- Ajuan surat dari portal dan ujian CBT di web: diselesaikan di [1798036168](1798036168_STOK_JURNAL_SURAT_UJIAN.md).

## Gate
| Perintah | Hasil |
|---|---|
| `cargo test --workspace --no-fail-fast` | 203 berkas uji, 745 lulus, 0 gagal, 1 dilewati |
| `cargo clippy --workspace --all-targets -- -D warnings` | bersih |
| `cargo fmt --all -- --check` | bersih |
| `bun run check-types` | 0 galat |
| `bun test` (`apps/web`) | 377 lulus, 0 gagal |
| `bun run build` | berhasil |
| Gate Python CI (guard, scope, db, plan, manifest, OpenAPI, event, spesifikasi, ikon) | 16 dari 16 lulus |
| Uji klik Chromium: atur anggota (12), bagi siswa (10), cuti, gaji, PKL, dispensasi, tugas (8), klaim, PDDikti, BK, SKPI | lulus |
| Uji klik Chromium: portal siswa (24 layar), wali (17), guru (23) | lulus, tanpa galat konsol |
| Uji klik Chromium: halaman detail beserta tabnya pada akun admin, kampus, pondok, dan kursus | tanpa galat |
| Uji klik Chromium: 375 px tema gelap (6 layar) | lulus |
| Endpoint baca pada 8 akun | hanya layanan lisensi yang 503, karena URL-nya tidak diisi di lingkungan uji |

## Riwayat Pengerjaan
- 2026-12-23T17:38:34+07:00 — backend, layar web, migrasi, dan dokumen; uji klik alur yang belum pernah dicoba.
- 2026-12-23T18:00:05+07:00 — baca satu baris warisan yayasan, label status, nama pemutus, dan spesifikasi modul; seluruh gate diulang.
