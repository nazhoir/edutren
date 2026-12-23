# Stok toko satu angka, jurnal pembelian, ajuan surat, dan ujian di web

## Informasi Task
- ID: 1798036168
- Tugas: permintaan pemilik; sisa dari [1798022314](1798022314_ISIAN_TERKUNCI_DAN_UJI_KLIK.md) dan [1798028509](1798028509_CRUD_14_CATATAN_PETUGAS.md)
- Keputusan terkait: K-80, K-79, K-19
- Status: DONE
- Dibuat: 2026-12-23T21:29:28+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
- Kasir memotong stok gudang, sedangkan pembelian menambah stok toko.
- Pembelian tidak masuk jurnal, dan akun jurnal otomatis tidak punya layar.
- Siswa dan wali tidak dapat mengajukan surat; petugas tidak dapat menjawab ajuan.
- Siswa tidak dapat mengerjakan ujian di web, dan esai tidak dapat dinilai.

## Fitur/Target
- [x] Penjualan, pembatalan, pembelian, dan koreksi mengubah satu angka stok.
- [x] Penerimaan, pelunasan, harga pokok, titipan, dan koreksi stok dijurnal.
- [x] Layar Akun jurnal otomatis dengan isi akun standar.
- [x] Ajuan surat dari portal siswa dan wali, jawaban petugas, dan notifikasinya.
- [x] Ruang ujian siswa: token, tenggat server, simpan berkala, sambung setelah putus.
- [x] Pemeriksaan jawaban dan poin esai oleh guru.
- [x] Program BK dengan pilihan di luar daftar membalas 422, bukan 500.

## Solusi & Rencana
- Migrasi `20261223000140_shop_stock_counts`, `…141_cbt_exam_room`, `…142_letter_request_replies`.
- Backend: `mod-pos/src/stock.rs`, `mod-accounting` (akun standar), `mod-letters/src/requests.rs`, `mod-cbt/src/{exam_room,grading}.rs`.
- Web: `app/exams/`, `app/panels/AttemptGradingPanel.svelte`, `app/screens/finance/JournalAccounts.svelte`, `app/portalTables.ts`.
- Uji: `backend/tests/tenant/tests/portal_and_shop.rs`.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x].
- Diperbaiki saat uji klik:
  - Token ujian berasal dari jam pembuatan, jadi ujian yang dibuat berdekatan bertoken sama dan dapat ditebak; kini acak.
  - Pengelola toko tidak dapat membuka mutasi stok, dan guru tidak dapat membuka kejadian anti-curang.
  - Sekolah tanpa surat yang dapat diajukan menampilkan formulir buntu; kini penjelasan.
  - Rincian hasil ujian tidak ikut baru setelah poin disimpan.
  - Tombol pindah soal terpisah baris pada lebar 375 px.
### Belum Dikerjakan
- Shift kasir belum ditotal dan belum ditautkan ke penjualan.
- Paket ujian LAN mengikuti K-71.
- Ujian yang dibuat sebelum perbaikan ini tetap memakai token lamanya.

## Gate
| Perintah | Hasil |
|---|---|
| `cargo test --workspace` | 205 berkas uji, 774 lulus, 0 gagal, 1 dilewati |
| `cargo clippy --workspace --all-targets -- -D warnings` | bersih |
| `cargo fmt --all --check` | bersih |
| `bun run check-types` | 0 galat |
| `bun test` (`apps/web`) | 407 lulus, 0 gagal |
| `bun run build` | berhasil |
| Gate Python CI | 16 dari 16 lulus |
| Uji klik Chromium: kasir, koreksi stok, pembelian, dan akun jurnal; isi jurnal diperiksa di basis data | lulus, tanpa galat konsol |
| Uji klik Chromium: ajuan surat siswa (375 px) dan wali, jawaban petugas, notifikasi | lulus |
| Uji klik Chromium: ujian siswa 375 px, koneksi putus, muat ulang, kumpul, nilai esai guru | lulus |
| Uji klik Chromium: ruang ujian dan penilaian di tema gelap | lulus |

## Riwayat Pengerjaan
- 2026-12-23T21:29:28+07:00 — backend, layar web, migrasi, uji, uji klik, dan dokumen.
- 2026-12-23T21:46:41+07:00 — perbaikan temuan gate dan clippy, uji klik ulang, seluruh gate.
