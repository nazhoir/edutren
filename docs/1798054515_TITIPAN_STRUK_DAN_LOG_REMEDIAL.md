# Pembayaran titipan, struk kasir, pembatalan setelah tutup shift, dan log remedial

## Informasi Task
- ID: 1798054515
- Tugas: permintaan pemilik
- Keputusan terkait: K-83, K-82, K-80
- Status: DONE
- Dibuat: 2026-12-24T02:35:15+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
- Utang ke penitip tercatat di jurnal saat barang terjual, tetapi tidak ada layar untuk melihat rincian dan membayarnya.
- Kasir belum dapat mencetak struk.
- Penjualan yang dibatalkan setelah shift ditutup tidak terlihat di shift itu, sehingga setoran bisa dicatat terlalu besar.
- Log remedial hanya terbaca admin.

## Fitur/Target
- [x] Penitip di data barang titipan; utangnya terkumpul per penitip.
- [x] Bayar penitip sekaligus lunas, dengan rincian barang, nomor `BT/...`, dan jurnal; dapat dibatalkan.
- [x] Struk 58 mm dan 80 mm dari layar kasir dan dari riwayat penjualan.
- [x] Shift mencatat penjualan yang dibatalkan setelah ditutup; batas setoran ikut turun.
- [x] Guru, kepala, dan admin membaca log remedial.

## Solusi & Rencana
- Backend: `mod-pos/src/consignment.rs`, `mod-pos/src/{lib,shifts,store,purchases,stock}.rs`, `mod-academic/src/lib.rs`.
- Migrasi: `20261223000145_shop_consignment_payouts.sql`.
- Web: `lib/app/screens/shop/{ConsignmentDues,PayConsignor,SetConsignor,Receipt}.svelte`, `lib/app/receipt.ts`, `lib/app/consignment.ts`, `lib/print/PrintSheet.svelte`.
- Uji: `portal_and_shop.rs`, `wp103_grades.rs`, `receipt.test.ts`, `consignment.test.ts`.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x].
- Diperbaiki saat uji klik:
  - Tombol "Batalkan penjualan" tampil bagi kasir dan pengelola toko, tetapi server selalu menolaknya. Keduanya kini boleh mengajukan; admin tetap yang menyetujui.
  - Barang tanpa penitip mengarah ke halaman yang tidak punya tombol Ubah. Penitip kini diisi langsung di layar Utang titipan.
  - Kasir melihat kode mentah, bukan nama penitip, di rincian produk.
  - Tombol di riwayat penjualan terdorong keluar layar. Kolom outlet, pemesan, dan tersinkron pindah ke rincian.

### Belum Dikerjakan
- Penjualan titipan sebelum migrasi 145 tidak masuk layar Utang titipan, karena penitipnya tidak tercatat saat itu.
- Uang diterima dan kembalian belum ada di kasir dan struk (G-01 di `docs/modules/pos.md`).
