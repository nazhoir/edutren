# Uang diterima, utang titipan lama, serta logo dan kerangka halaman

## Informasi Task
- ID: 1798056008
- Tugas: permintaan pemilik
- Keputusan terkait: K-84, K-83
- Status: DONE
- Dibuat: 2026-12-24T03:00:08+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
- Tinggi baris logo di sidebar berbeda dengan tinggi header halaman.
- Halaman verifikasi dokumen dan beberapa halaman lain memakai teks atau ikon umum, bukan logo Edutren.
- Teks "Ditenagai oleh" di bagian bawah tampak lepas dari halaman.
- Kasir menghitung kembalian sendiri, dan struk tidak memuatnya.
- Barang titipan yang terjual sebelum utangnya dihitung otomatis tidak dapat dibayar dari layar Utang titipan.

## Fitur/Target
- [x] Header sidebar dan header halaman sama tinggi, begitu juga blok pengguna dan footer.
- [x] Logo Edutren di verifikasi dokumen, halaman publik, galat, cek sesi, dan masuk lewat Edutren.
- [x] Footer berupa satu bilah di dasar layar: nama ruang kerja di kiri, logo di kanan.
- [x] Uang diterima dan kembalian di layar kasir, struk, dan rincian penjualan.
- [x] Utang titipan lama dicatat manual, dapat dihapus selama belum dibayar.

## Solusi & Rencana
- Backend: `mod-pos/src/{lib,consignment}.rs`.
- Migrasi: `20261224000146_shop_cash_and_older_dues.sql`.
- Web, kerangka: `lib/shared/ui/{AppFooter,PoweredByEdutren}.svelte`, `lib/app/{LiveShell,LivePortalShell,PublicShell,BrandedPage}.svelte`, `routes/sites/[slug]/+layout.svelte`.
- Web, toko: `lib/app/cash.ts`, `lib/app/screens/PosCashier.svelte`, `lib/app/screens/shop/{OlderDebt,ConsignmentDues,Receipt}.svelte`.
- Uji: `portal_and_shop.rs`, `cash.test.ts`, `receipt.test.ts`, `consignment.test.ts`.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x].
- Diperbaiki sekalian:
  - Halaman "Masuk lewat Edutren" kosong saat permintaannya diproses. Sekarang ada logo dan keterangan.
  - Situs lembaga di `/sites/...` tidak punya header dan footer. Sekarang memakai kerangka publik yang sama.
  - Bila jawaban server hilang, menekan tombol lagi mencatat penjualan atau utang lama dua kali. Sekarang percobaan ulang dikenali (`lib/app/attempt.ts`, `PosCashier.svelte`, `idempotency.rs`).

### Belum Dikerjakan
- Pindai barcode di layar kasir (G-01 di `docs/modules/pos.md`).
