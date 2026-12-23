# Tambah, ubah, dan hapus untuk 14 jenis catatan petugas

## Informasi Task
- ID: 1798028509
- Tugas: permintaan pemilik; lanjutan [1798022314](1798022314_ISIAN_TERKUNCI_DAN_UJI_KLIK.md), terkait F4.02 dan F4.04
- Keputusan terkait: K-79, K-19
- Status: DONE
- Dibuat: 2026-12-23T19:21:49+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
- 14 jenis data hanya dapat dibaca karena server tidak punya jalur simpannya.
- Data itu diisi petugas setiap hari, sedangkan jalur generik hanya untuk admin.

## Fitur/Target
- [x] Rapor: kokurikuler dan nilai ekstrakurikuler, satu per satu atau sekelas.
- [x] Pondok: inspeksi kamar, progres kitab, ujian tahfidz, anggota halaqah.
- [x] Kampus: cuti akademik dengan keputusan pimpinan, tracer study.
- [x] BK: rujukan, kontrak perilaku, layanan klasikal, catatan anekdotal.
- [x] Toko: pembelian beserta barangnya, status, pembayaran, dan stok; pemasok.
- [x] Kursus: presensi per pertemuan; pertemuan.
- [x] Semua dapat dikerjakan petugasnya sendiri tanpa akun admin.

## Solusi & Rencana
- Kerangka `edutren-core/src/records.rs`, isian bersama `input.rs`, nomor otomatis `edutren-shared/src/numbering.rs`.
- Endpoint: `mod-academic/src/report_extras.rs`, `mod-boarding/src/care.rs`, `mod-counseling/src/records.rs`, `mod-higher-ed/src/records.rs`, `mod-courses/src/sessions.rs`, `mod-pos/src/purchases.rs`.
- Migrasi `20261223000139_staff_records_once`: satu baris untuk satu kejadian.
- Web:
  - `writeAccess.ts` menentukan siapa melihat tombol tambah, ubah, dan hapus.
  - `screens/marks/` berisi lembar isian sekelas; `RosterDialog.svelte` dipakai rombel dan halaqah.
  - Tab anak di halaman detail dapat menambah, mengubah, dan menghapus barisnya.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x].
- Diperbaiki saat uji klik:
  - Alasan "tidak dapat diubah" tampil di banner hijau; kini banner peringatan.
  - Potongan id muncul sekejap sebelum nama selesai dimuat; kini tanda memuat.
  - Menghapus sesi kursus ikut menghapus presensinya tanpa pemberitahuan; kini disebut di konfirmasi.
  - Lembar isian pada lebar 375 px: tombol kosongkan dan tombol simpan turun baris.
### Belum Dikerjakan
- Jurnal pembelian, dua angka stok, dan galat 500 program BK: diselesaikan di [1798036168](1798036168_STOK_JURNAL_SURAT_UJIAN.md).

## Gate
| Perintah | Hasil |
|---|---|
| `cargo test --workspace` | 204 berkas uji, 764 lulus, 0 gagal, 1 dilewati |
| `cargo clippy --workspace --all-targets -- -D warnings` | bersih |
| `cargo fmt --all --check` | bersih |
| `bun run check-types` | 0 galat |
| `bun test` (`apps/web`) | 392 lulus, 0 gagal |
| `bun run build` | berhasil |
| Gate Python CI | 16 dari 16 lulus |
| Uji klik Chromium dengan akun petugas: pondok (21), diniyah (10), kampus (17), sekolah (19), BK (35), toko (19), kursus (14) | lulus, tanpa galat konsol |
| Uji klik Chromium: 375 px, tema terang dan gelap (masing-masing 15) | lulus |

## Riwayat Pengerjaan
- 2026-12-23T19:21:49+07:00 — backend, layar web, migrasi, uji, dan dokumen.
- 2026-12-23T19:26:12+07:00 — perapian tampilan HP, uji klik ulang, dan seluruh gate.
