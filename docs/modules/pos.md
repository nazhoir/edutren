# Kasir (Point of Sale) — `pos`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `pos` |
| Nama tampil | Kasir |
| Tier / kategori | Plugin / Operasional |
| Prefix API | `/api/v1/pos` |
| Crate | `mod-pos` |
| Rute web | `/store` (beranda dan menu pegawai toko, K-81), `/modules/pos` (riwayat), `/modules/pos/cashier` (custom `pos/cashier`, ada) |
| Menu | Plugin › Operasional › Kasir |
| Prasyarat (informasi) | `invoicing`, `inventory` (opsional: tanpa inventory, item ditulis nama) |
| Terkait | `wallet` (kartu/sidik jari), `services/pos-hardware-bridge` |
| Peran terkait | `CASHIER` (kasir), `STORE_MANAGER` (pengelola toko); keduanya memakai kerangka Toko sendiri (K-81) |
| Status implementasi | Backend: penjualan multi item, metode CASH/QRIS/WALLET_CARD/WALLET_FINGERPRINT, antrean offline (nonce), stok satu angka di produk toko (K-80), permintaan void lewat approval yang mengembalikan stok/dompet dan membalik jurnal, jurnal otomatis penjualan, harga pokok, pembelian, dan koreksi stok, dan pembayaran titipan. UI web: layar kasir, struk, produk, pembelian, koreksi stok, utang titipan. Mobile: - |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Kasir kantin, koperasi, dan toko lembaga yang tetap bekerja saat koneksi putus
(offline-first), dengan pembayaran tunai, QRIS, atau dompet (kartu/sidik jari).

**Termasuk.** Layar kasir, keranjang, pembayaran, struk, antrean offline + sinkron, riwayat
penjualan, retur/pembatalan, rekap shift.

**Tidak termasuk.** Stok & master barang (`inventory`), saldo dompet (`wallet`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Penjualan multi item | ≥ 1 item; jumlah & harga positif; total dihitung server. | Ada | FR-OPS-01 |
| F-02 | Metode bayar | CASH, QRIS, WALLET_CARD (UID kartu), WALLET_FINGERPRINT (template). | Ada | — |
| F-03 | Offline-first | `client_nonce` unik per transaksi → antrean dapat dikirim ulang tanpa ganda (`DUPLICATE_SALE`). | Ada | NFR offline |
| F-04 | Potong stok & harga master | `product_id` dari produk toko: harga dari master, stok dipotong dalam transaksi yang sama. Produk tanpa hitungan stok dijual tanpa batas. Barang `inventory` (`item_id`) dipakai hanya bila toko belum punya produk. | Ada | K-80 |
| F-05 | Pembayaran dompet | Debit dompet dengan otorisasi kartu/sidik jari/PIN. | Ada | — |
| F-06 | Layar kasir | Grid barang, cari, keranjang, metode bayar, uang diterima dan kembalian. Pindai barcode belum. | Sebagian | K-80, K-84 |
| F-07 | Struk | Cetak lewat dialog cetak peramban, kertas 58 mm atau 80 mm, dari layar kasir dan riwayat. Kirim struk belum. | Ada | K-83 |
| F-08 | Retur/batal | `POST /pos/{id}/void` membuat `mod_pos_void_requests` + approval kategori `pos` (`POS_VOID`); saat disetujui (`apply_void_decision`) stok kembali, saldo dompet dikembalikan, jurnal dibalik atomik. Kasir dan pengelola toko boleh mengajukan. | Ada | T-046, BR-FIN-01, K-83 |
| F-09 | Shift kasir | Buka shift, hitung laci dan tutup, setoran, selisih, verifikasi oleh orang lain. | Ada | K-82 |
| F-11 | Pemasok | Nama, jenis, kontak; pemasok yang tidak dipakai lagi dinonaktifkan. | Ada | K-79 |
| F-12 | Pembelian / restok | Beberapa barang dalam satu form, nomor otomatis, status, pembayaran. Stok bertambah saat barang diterima; penerimaan dan pelunasan dijurnal. | Ada | K-79, K-80 |
| F-13 | Koreksi stok | Hitung ulang di rak, atau barang rusak dan hilang; tercatat di mutasi dan jurnal. | Ada | K-80 |
| F-14 | Utang titipan | Barang titipan yang terjual menjadi utang ke penitipnya, lalu dibayar sekaligus; pembayaran dapat dibatalkan. | Ada | K-83 |
| F-10 | Detail & laporan | Detail penjualan dan barangnya ada; rekap harian per metode/kasir/barang belum. | Sebagian | K-83 |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Catatan |
|---|---|---|---|
| Penjualan | `mod_pos_sales` | unik `(scope_id, client_nonce)`; `sale_number` | metode 4 nilai; `synced_at`, `status`, `wallet_id`, `voided_at`, `void_reason` |
| Item penjualan | `mod_pos_sale_items` | - | `item_id` → `mod_inventory_items` (opsional), `item_name` bila tanpa inventory |
| Permintaan void | `mod_pos_void_requests` | unik pending per penjualan | `PENDING`, `APPLIED`, `REJECTED`; tautan `approval_id` |
| Utang titipan | `pos_consignment_dues` | — | satu baris per barang per penjualan; `quantity` negatif = dibatalkan setelah dibayar; `payout_id` kosong = belum dibayar; `sale_id` kosong = dicatat manual |
| Pembayaran titipan | `pos_consignment_payouts` | unik `payout_number` per ruang kerja | `PAID`, `CANCELLED`; `items` menyimpan rincian saat dibayar |

```mermaid
erDiagram
    mod_pos_sales ||--|{ mod_pos_sale_items : item
    mod_pos_sales ||--o{ mod_pos_void_requests : void
    mod_inventory_items ||--o{ mod_pos_sale_items : barang
```

### 4.3 Tabel pendukung toko (migrasi 20261210000044)

| Entitas | Tabel | Opsi/siklus | Rujukan |
|---|---|---|---|
| Kategori produk | `pos_categories` | — | — |
| Produk | `pos_products` | harga, stok | `pos_categories` |
| Outlet | `pos_outlets` | — | — |
| Pemasok | `pos_suppliers` | `ACTIVE/INACTIVE`; DISTRIBUTOR, PRODUSEN, KONSINYASI | — |
| Shift kasir | `pos_shifts` | buka/tutup, kas awal/akhir | `pos_outlets` |
| Pembelian | `pos_purchases` | `DRAFT/ORDERED/RECEIVED/CANCELLED`; `UNPAID/PAID` | `pos_suppliers`, `pos_outlets` |
| Item pembelian | `pos_purchase_items` | — | `pos_purchases`, `pos_products` |
| Pergerakan stok | `pos_stock_moves` | masuk/keluar/penyesuaian | `pos_products`, `pos_outlets` |

Semua tabel ini ditulis petugas toko lewat endpoint modul (§7.1 dan §7.2), tanpa izin admin (K-81); penjualan (`mod_pos_sales`) dan itemnya
tetap hanya lewat `POST /pos` supaya nonce idempoten dan saldo terjaga.

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-00 | `/store` | beranda toko: tombol kasir, penjualan hari ini, barang perlu diisi ulang | `StoreSell` atau `StoreManage` | Ada |
| H-01 | `/modules/pos` | list (riwayat penjualan) | `FinanceRead` | Sebagian |
| H-02 | `/modules/pos/cashier` | custom (layar kasir, layar penuh, offline) | `FinanceWrite` | Belum |
| H-03 | `/modules/pos/{id}` | detail (item, pembayaran, struk) | `FinanceRead` | Belum |
| H-04 | `/modules/pos/reports` | report | `FinanceRead` | Belum |

**H-02 Layar kasir:** kiri: cari/pindai barang (dari inventory) atau ketik nama+harga (tanpa inventory);
kanan: keranjang (ubah jumlah, hapus), total; tombol **Tunai** (input uang diterima → kembalian),
**QRIS**, **Kartu** (tap kartu lewat bridge), **Sidik jari**; indikator status antrean offline
("3 transaksi menunggu sinkron"); pintasan keyboard. Target sentuh 44px.

**H-01:** filter tanggal, metode, kasir; kolom Nomor, Waktu, Metode, Total (Rp), Status sinkron.
Kondisi kode: form generik satu item (item_id, jumlah, harga, metode, nonce, dompet, kartu).

## 6. Form dan Input

### FM-01 Penjualan — `POST /pos` (header `Idempotency-Key`)
| Label | Field | Input | Wajib | Validasi | Status |
|---|---|---|---|---|---|
| Item | `items[]` (`item_id` atau `item_name`, `quantity`, `price_minor`) | keranjang | ya, ≥ 1 | `EMPTY_SALE`, `INVALID_SALE_ITEM`, `ITEM_REQUIRED` (inventory aktif), `ITEM_NAME_REQUIRED` (tidak aktif) | Ada (UI satu item) |
| Metode | `payment_method` | tombol metode | ya | `INVALID_PAYMENT_METHOD` | Ada |
| Nonce | `client_nonce` | otomatis (UUID per transaksi di perangkat) | ya | `NONCE_REQUIRED`; unik (`DUPLICATE_SALE`) | Ada (UI: input teks) |
| Dompet | `wallet_id` | otomatis dari kartu/sidik jari | ya untuk WALLET_* | `WALLET_REQUIRED` | Ada |
| UID kartu | `card_uid` | dari pembaca RFID | ya untuk WALLET_CARD | `CARD_REQUIRED` | Ada |
| Sidik jari | `fingerprint_id` (alias `fingerprint_template`) | ID pendaftaran dari pemindai (K-68) | ya untuk WALLET_FINGERPRINT | `FINGERPRINT_REQUIRED`, `FINGERPRINT_TEMPLATE_NOT_ACCEPTED` | Ada (API) |
| PIN | `pin` | keypad | bila dompet mewajibkan | aturan dompet | Ada (API) |
### FM-02 Pemasok: `POST /pos/suppliers`, `PATCH /pos/suppliers/{id}`
Nama*, Jenis*, Nama kontak, Telepon, Alamat, Status.

### FM-03 Pembelian: `POST /pos/purchases`, `PATCH /pos/purchases/{id}`
| Label | Field | Input | Wajib | Validasi | Status |
|---|---|---|---|---|---|
| Outlet | `outlet_id` | picker | ya | `REFERENCE_NOT_FOUND` | Ada |
| Pemasok | `supplier_id` | picker | ya | `REFERENCE_NOT_FOUND` | Ada |
| Nomor pembelian | `purchase_number` | teks | tidak; nomor berikutnya bila kosong | unik (`DUPLICATE_VALUE`) | Ada |
| Tanggal pesan | `ordered_on` | tanggal | tidak; hari ini bila kosong | — | Ada |
| Barang | `items[]` (`product_id`, `quantity`, `cost_minor`) | baris berulang, total langsung tampil | tidak saat draf, ya saat dipesan | `POS_PRODUCT_NOT_IN_OUTLET`, `POS_PRODUCT_TWICE`, `POS_QUANTITY_INVALID`, `POS_COST_INVALID`, `POS_PURCHASE_FULL` | Ada |

Barang juga dapat ditambah, diubah, dan dihapus dari tab **Barang** selama pembelian masih draf.

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Konfirmasi | Endpoint | Status |
|---|---|---|---|---|---|
| A-01 | Riwayat penjualan | `FinanceRead` | — | `GET /pos` | Ada (tanpa izin baca khusus) |
| A-02 | Bayar (Tunai/QRIS/Kartu/Sidik jari) | `FinanceWrite` | ringkasan total | `POST /pos` | Ada |
| A-03 | Ajukan pembatalan penjualan | `StoreSell` atau `StoreManage` atau `FinanceWrite` | ya + alasan | `POST /pos/{id}/void` | Ada |
| A-04 | Cetak struk | `StoreSell` atau `StoreManage` atau `FinanceRead` | pilih lebar kertas | `GET /pos/{id}` | Ada |
| A-05 | Buka dan tutup shift | `StoreSell` | jumlah uang di laci | `POST /pos/shifts`, `POST /pos/shifts/{id}/close` | Ada (§7.1) |

### 7.1 Endpoint dari router gabungan

Endpoint berikut dipasang lewat `.merge(...)` di router modul dan baru terdata setelah inventaris mengikuti router gabungan (PR 63 modul). Ketentuannya sama dengan aksi di atas.

| Aksi | Izin | Endpoint | Galat utama | Status |
|---|---|---|---|---|
| Outlet: daftar, detail | `FinanceRead` atau `StoreManage` atau `StoreSell` | `GET /pos/outlets`, `GET /pos/outlets/{id}` | — | Ada |
| Outlet: tambah, ubah (termasuk tutup) | `StoreManage` | `POST /pos/outlets`, `PATCH /pos/outlets/{id}` | `VALUE_REQUIRED` | Ada |
| Kategori: daftar, detail | `StoreManage` atau `StoreSell` | `GET /pos/categories`, `GET /pos/categories/{id}` | — | Ada |
| Kategori: tambah, ubah, hapus | `StoreManage` | `POST /pos/categories`, `PATCH /pos/categories/{id}`, `DELETE /pos/categories/{id}` | — ; produknya tetap ada tanpa kategori | Ada |
| Produk: daftar, detail | `StoreManage` atau `StoreSell` | `GET /pos/products`, `GET /pos/products/{id}` | — | Ada |
| Produk: tambah, ubah harga dan data | `StoreManage` | `POST /pos/products`, `PATCH /pos/products/{id}` | `DUPLICATE_VALUE`, `POS_COST_INVALID`, `REFERENCE_NOT_FOUND`; stok hanya lewat koreksi stok | Ada |
| Shift: daftar, detail, milik sendiri yang terbuka | `FinanceRead` atau `StoreManage` atau `StoreSell` | `GET /pos/shifts`, `GET /pos/shifts/{id}`, `GET /pos/shifts/current` | — | Ada |
| Shift: penjualan di dalamnya | `FinanceRead` atau `StoreManage` atau `StoreSell` | `GET /pos?shift_id=` | — | Ada |
| Shift: buka | `StoreSell` | `POST /pos/shifts` | `REFERENCE_NOT_FOUND`, `POS_COST_INVALID`, `POS_OUTLET_CLOSED`, `POS_SHIFT_ALREADY_OPEN` | Ada |
| Shift: tutup | kasirnya sendiri atau `StoreManage` | `POST /pos/shifts/{id}/close` | `POS_SHIFT_NOT_YOURS`, `POS_SHIFT_NOTE_REQUIRED`, `POS_DEPOSIT_INVALID`, `STATUS_FINAL` | Ada |
| Shift: catat setoran | kasirnya sendiri atau `StoreManage` | `POST /pos/shifts/{id}/deposit` | `POS_DEPOSIT_INVALID`, `STATUS_FINAL` | Ada |
| Shift: verifikasi | `StoreManage` atau `FinanceWrite`, bukan kasirnya | `POST /pos/shifts/{id}/verify` | `POS_SHIFT_SELF_VERIFY`, `STATUS_FINAL` | Ada |

**Aturan shift (K-82)**

- Satu kasir hanya punya satu shift terbuka.
- Barang outlet hanya dijual di dalam shift outlet itu (`POS_SHIFT_REQUIRED`, `POS_SHIFT_OTHER_OUTLET`). Barang dari Inventaris tidak punya outlet, jadi shift tidak wajib.
- Uang yang seharusnya di laci = kas awal + penjualan tunai. QRIS dan kartu hanya masuk total penjualan.
- Selisih wajib diberi sebab saat ditutup, dan baru dijurnal setelah diverifikasi.
- Penjualan yang dibatalkan setelah shift ditutup tidak mengubah hitungan laci. Jumlahnya dicatat terpisah (`voided_total_minor`, `voided_cash_minor`), dan setoran paling banyak uang dihitung dikurangi tunai yang dikembalikan (K-83).

Uang diterima (`cash_received_minor`) hanya untuk tunai dan boleh kosong bila uangnya pas. Jumlah yang kurang dari total ditolak (`POS_CASH_SHORT`). Kembalian = uang diterima dikurangi total, tidak disimpan (K-84).

### 7.2 Pemasok dan pembelian

Baca `FinanceRead` atau `StoreManage`, tulis `StoreManage`.

| Aksi | Endpoint | Ketentuan | Status |
|---|---|---|---|
| Pemasok: daftar, detail | `GET /pos/suppliers`, `GET /pos/suppliers/{id}` | — | Ada |
| Pemasok: tambah, ubah, hapus | `POST /pos/suppliers`, `PATCH /pos/suppliers/{id}`, `DELETE /pos/suppliers/{id}` | hapus ditolak bila sudah dipakai (`ROW_IN_USE`) | Ada |
| Koreksi stok | `POST /pos/products/{id}/stock` | `OPNAME` atau `RUSAK`; `POS_QUANTITY_INVALID` | Ada |
| Mutasi stok: daftar, detail | `GET /pos/stock-moves`, `GET /pos/stock-moves/{id}` | filter produk | Ada |
| Pembelian: daftar, detail | `GET /pos/purchases`, `GET /pos/purchases/{id}` | — | Ada |
| Pembelian: tambah, ubah, hapus | `POST /pos/purchases`, `PATCH /pos/purchases/{id}`, `DELETE /pos/purchases/{id}` | ubah hanya draf; hapus hanya draf atau dibatalkan | Ada |
| Tandai dipesan, terima barang, batalkan, kembalikan ke draf | `POST /pos/purchases/{id}/status` | `STATUS_FINAL`, `POS_PURCHASE_EMPTY`, `POS_RECEIVED_BEFORE_ORDER` | Ada |
| Tandai dibayar atau belum dibayar | `POST /pos/purchases/{id}/payment` | hanya yang sudah dipesan atau diterima | Ada |
| Barang pembelian: daftar, detail | `GET /pos/purchase-items`, `GET /pos/purchase-items/{id}` | filter pembelian, produk | Ada |
| Barang pembelian: tambah, ubah, hapus | `POST /pos/purchase-items`, `PATCH /pos/purchase-items/{id}`, `DELETE /pos/purchase-items/{id}` | hanya draf; total dihitung ulang server | Ada |

### 7.3 Barang titipan (K-83, K-84)

Baca `FinanceRead` atau `StoreManage`, tulis `StoreManage`.

| Aksi | Endpoint | Ketentuan | Status |
|---|---|---|---|
| Utang per penitip | `GET /pos/consignment` | barang tanpa penitip tampil terpisah | Ada |
| Catat utang lama | `POST /pos/consignment/entries` | barang harus titipan (`POS_PRODUCT_NOT_CONSIGNED`); `POS_QUANTITY_INVALID`, `POS_COST_INVALID` | Ada |
| Hapus catatan utang lama | `DELETE /pos/consignment/entries/{id}` | hanya yang dicatat manual (`POS_CONSIGNMENT_FROM_SALE`) dan belum dibayar (`STATUS_FINAL`); jurnalnya dibalik | Ada |
| Bayar penitip | `POST /pos/consignment-payouts` | melunasi semua yang belum dibayar; `POS_CONSIGNMENT_CHANGED` bila jumlahnya sudah berubah, `POS_CONSIGNMENT_NOTHING_DUE` | Ada |
| Pembayaran: daftar, detail | `GET /pos/consignment-payouts`, `GET /pos/consignment-payouts/{id}` | filter penitip | Ada |
| Batalkan pembayaran | `POST /pos/consignment-payouts/{id}/cancel` | barangnya kembali menjadi utang; `STATUS_FINAL` | Ada |

- Penitip diisi di produk (`consignor_id`) dan hanya untuk barang titipan (`POS_CONSIGNOR_NOT_NEEDED`). Bila kosong, terisi saat barang diterima dari pemasok.
- Barang titipan milik satu penitip tidak dapat diterima dari pemasok lain (`POS_OTHER_CONSIGNOR`).
- Nilai utang = harga pokok saat terjual. Mengganti penitip berlaku untuk penjualan berikutnya.
- Penjualan yang dibatalkan setelah penitip dibayar menjadi kelebihan bayar dan dipotong dari pembayaran berikutnya.

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Sinkron antrean offline | Perangkat mengirim transaksi tertunda berurutan; duplikat (nonce sama) diabaikan dengan aman. | Ada (per transaksi lewat nonce) |
| B-02 | Ekspor penjualan | Per hari/kasir/metode/barang. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Penjualan | Ada `POST /pos` | Ada `GET /pos` | Ada `GET /pos/{id}` | **Tidak boleh** | **Tidak boleh**; batal = `POST /pos/{id}/void` (via approval) |
| Item penjualan | Ada (bersama penjualan) | Ada (di rincian penjualan) | — | Tidak boleh | Tidak boleh |
| Outlet dan produk | Ada | Ada | Ada | Ada | tidak dihapus; outlet ditutup, produk dinonaktifkan |
| Kategori produk | Ada | Ada | Ada | Ada | hapus |
| Pemasok | Ada | Ada | Ada | Ada | hapus bila belum dipakai; selain itu nonaktif |
| Pembayaran titipan | Ada | Ada | Ada | tidak boleh | **Tidak boleh**; batal = `POST /pos/consignment-payouts/{id}/cancel` |
| Pembelian dan barangnya | Ada | Ada | Ada | hanya `DRAFT` | hanya `DRAFT` atau `CANCELLED` |

## 10. Alur Status

Penjualan final saat dicatat. Target: `COMPLETED → VOIDED` (dengan reversal stok & dana).
Sinkron: `synced_at` terisi saat diterima server. Void: `COMPLETED` → `VOID_PENDING` (approval `POS_VOID`) → `VOIDED` bila disetujui atau kembali `COMPLETED` bila ditolak; stok, dompet, dan jurnal dipulihkan/dibalik saat `VOIDED`.

Pembelian: `DRAFT → ORDERED → RECEIVED`; draf boleh langsung diterima. `DRAFT/ORDERED → CANCELLED`, `ORDERED/CANCELLED → DRAFT`,
kecuali sudah dibayar. `RECEIVED` final karena stok sudah bertambah.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Penjualan ≥ 1 item valid. | `EMPTY_SALE`, `INVALID_SALE_ITEM` | Ada |
| R-02 | Metode valid; data otorisasi sesuai metode. | `INVALID_PAYMENT_METHOD`, `WALLET_REQUIRED`, `CARD_REQUIRED`, `FINGERPRINT_REQUIRED` | Ada |
| R-03 | Satu nonce satu penjualan. | `NONCE_REQUIRED`, `DUPLICATE_SALE` | Ada |
| R-04 | Produk toko dijual dengan harga master; stok yang dihitung tidak boleh kurang dari nol; satu penjualan satu outlet. | `POS_PRODUCT_NOT_FOUND`, `POS_PRODUCT_INACTIVE`, `INSUFFICIENT_STOCK`, `POS_SALE_TWO_OUTLETS` | Ada |
| R-05 | Pembayaran dompet mengikuti aturan dompet (saldo, batas harian, PIN, kartu dicabut). | aturan `wallet` | Ada |
| R-06 | Terima barang menambah stok outlet, memperbarui harga beli produk, dan mencatat pergerakan stok dalam satu transaksi. | `pos_stock_moves` bersumber `POS_PURCHASE` | Ada |

## 12. Hak Akses

Lihat `StoreSell`, `StoreManage`, atau `FinanceRead`; jual `StoreSell` atau `FinanceWrite`. Pembatalan
diajukan salah satu dari ketiganya dan disetujui `INSTITUTION_ADMIN`.

## 13. Integrasi, Audit, dan Notifikasi

- **Inventory:** hanya bila toko belum punya produk: potong stok transaksional + harga master (`item_price_tx`), kembalikan saat void (`restore_stock_tx`). **Wallet:** debit dompet, refund `REVERSAL` saat void. **Hardware bridge:** RFID & sidik jari.
- **Accounting:** jurnal `pos_sale` (debit CASH/WALLET_LIABILITY, kredit REVENUE) dibuat saat penjualan dan dibalik saat void (`reverse_source_journal_in_tx`). Juga `pos_sale_cost`, `pos_sale_consignment`, `pos_purchase`, `pos_purchase_payment` (tanpa barang titipan, yang baru menjadi utang saat terjual), `pos_stock_correction` (K-80), `pos_consignment_payout` (utang pada kas, K-83), dan `pos_consignment_entry` (harga pokok pada utang, untuk utang lama, K-84).
- **Approvals:** kategori `pos` (`POS_VOID`, peran `INSTITUTION_ADMIN`); efek lewat outbox handler `"pos"` → `apply_void_decision`. **Audit:** gateway + domain void.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Layar kasir belum memindai barcode. Uang kembali selesai (K-84). | Barang dicari menurut nama atau SKU. | P2 | T-111 |
| G-02 | ~~Struk belum ada.~~ | Selesai | P2 | K-83 |
| G-04 | ~~Pembelian belum membuat jurnal akuntansi.~~ | Selesai | P2 | K-80 |
| G-05 | ~~Penjualan memotong stok `inventory`, sedangkan pembelian menambah stok `pos_products`.~~ | Selesai | P1 | K-80 |
| G-03 | Laporan penjualan belum ada. Detail selesai (K-83). | Rekap harian manual. | P2 | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `pos` |
| Nama manifest | Kasir & Kantin |
| Tier | Plugin |
| Kategori | Operasional (`Operations`) |
| Crate | `mod-pos` |
| Prefix API | `/api/v1/pos` |
| Prasyarat (informasi, tidak ditegakkan) | `invoicing`, `inventory` |
| Peran terkait | `CASHIER` (Kasir Toko), `STORE_MANAGER` (Pengelola Toko) |
| UI web generik `/modules/pos` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/operations/screens/PosCashier.svelte`, `frontend/apps/web/src/lib/modules/operations/screens/shop/CloseShift.svelte`, `frontend/apps/web/src/lib/modules/operations/screens/shop/ConsignmentDues.svelte`, `frontend/apps/web/src/lib/modules/operations/screens/shop/OlderDebt.svelte`, `frontend/apps/web/src/lib/modules/operations/screens/shop/OpenShift.svelte`, `frontend/apps/web/src/lib/modules/operations/screens/shop/PayConsignor.svelte`, `frontend/apps/web/src/lib/modules/operations/screens/shop/SetConsignor.svelte`, `frontend/apps/web/src/routes/store/+page.svelte` |
| Jumlah endpoint / tabel | 51 / 13 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/pos` | `list` | staff | FinanceRead + StoreManage + StoreSell | SalesQuery | halaman `SaleRow` | — | — |
| POST | `/pos` | `create_sale` | staff | FinanceWrite atau StoreManage atau StoreSell | SaleRequest | `SaleRow` | gateway | wajib |
| GET | `/pos/{id}` | `show_sale` | staff | FinanceRead + StoreManage + StoreSell | path:Uuid | `SaleDetail` | — | — |
| POST | `/pos/{id}/void` | `request_void` | staff | FinanceWrite atau StoreManage atau StoreSell | VoidRequest | `Value` | gateway | — |
| GET | `/pos/outlets` | `list_outlets` | staff | terautentikasi (tanpa izin khusus) | — | daftar `OutletRow` | — | — |
| POST | `/pos/outlets` | `create_outlet` | staff | StoreManage | OutletRequest | `Value` | gateway | — |
| GET | `/pos/outlets/{id}` | `show_outlet` | staff | terautentikasi (tanpa izin khusus) | path:Uuid | `Value` | — | — |
| PATCH | `/pos/outlets/{id}` | `update_outlet` | staff | StoreManage | OutletRequest | `Value` | gateway | — |
| GET | `/pos/categories` | `list_categories` | staff | FinanceRead atau StoreManage atau StoreSell | ListQuery | halaman `Value` | — | — |
| POST | `/pos/categories` | `create_category` | staff | StoreManage | CategoryRequest | `Value` | gateway | — |
| GET | `/pos/categories/{id}` | `show_category` | staff | StoreManage atau StoreSell | path:Uuid | `Value` | — | — |
| PATCH | `/pos/categories/{id}` | `update_category` | staff | StoreManage | CategoryRequest | `Value` | gateway | — |
| DELETE | `/pos/categories/{id}` | `delete_category` | staff | StoreManage | path:Uuid | `Value` | gateway | — |
| GET | `/pos/products` | `list_products` | staff | StoreManage atau StoreSell | KeysetQuery | halaman `ProductRow` | — | — |
| POST | `/pos/products` | `create_product` | staff | StoreManage | CreateProductRequest | `Value` | gateway | — |
| GET | `/pos/products/{id}` | `show_product` | staff | StoreManage atau StoreSell | path:Uuid | `Value` | — | — |
| PATCH | `/pos/products/{id}` | `update_product` | staff | StoreManage | ProductRequest | `Value` | gateway | — |
| GET | `/pos/shifts` | `list_shifts` | staff | terautentikasi (tanpa izin khusus) | KeysetQuery | halaman `ShiftRow` | — | — |
| POST | `/pos/shifts` | `open_shift` | staff | StoreSell | OpenShiftRequest | `Value` | gateway | — |
| GET | `/pos/shifts/current` | `current_shift` | staff | terautentikasi (tanpa izin khusus) | — | opsional `ShiftRow` | — | — |
| GET | `/pos/shifts/{id}` | `show_shift` | staff | terautentikasi (tanpa izin khusus) | path:Uuid | `Value` | — | — |
| POST | `/pos/shifts/{id}/close` | `close_shift` | staff | StoreManage atau StoreSell | CloseShiftRequest | `Value` | gateway | — |
| POST | `/pos/shifts/{id}/deposit` | `deposit_shift` | staff | StoreManage atau StoreSell | DepositShiftRequest | `Value` | gateway | — |
| POST | `/pos/shifts/{id}/verify` | `verify_shift` | staff | FinanceWrite atau StoreManage | path:Uuid | `Value` | gateway | — |
| POST | `/pos/products/{id}/stock` | `correct_stock` | staff | StoreManage | CorrectStockRequest | `Value` | gateway | — |
| GET | `/pos/stock-moves` | `list_moves` | staff | FinanceRead atau StoreManage atau StoreSell | ListQuery | halaman `Value` | — | — |
| GET | `/pos/stock-moves/{id}` | `show_move` | staff | FinanceRead atau StoreManage | path:Uuid | `Value` | — | — |
| GET | `/pos/suppliers` | `list_suppliers` | staff | FinanceRead atau StoreManage atau StoreSell | ListQuery | halaman `Value` | — | — |
| POST | `/pos/suppliers` | `create_supplier` | staff | StoreManage | SupplierRequest | `Value` | gateway | — |
| GET | `/pos/suppliers/{id}` | `show_supplier` | staff | FinanceRead atau StoreManage | path:Uuid | `Value` | — | — |
| PATCH | `/pos/suppliers/{id}` | `update_supplier` | staff | StoreManage | SupplierRequest | `Value` | gateway | — |
| DELETE | `/pos/suppliers/{id}` | `delete_supplier` | staff | StoreManage | path:Uuid | `Value` | gateway | — |
| GET | `/pos/purchases` | `list_purchases` | staff | FinanceRead atau StoreManage atau StoreSell | ListQuery | halaman `Value` | — | — |
| POST | `/pos/purchases` | `create_purchase` | staff | StoreManage | NewPurchaseRequest | `Value` | gateway | — |
| GET | `/pos/purchases/{id}` | `show_purchase` | staff | FinanceRead atau StoreManage | path:Uuid | `Value` | — | — |
| PATCH | `/pos/purchases/{id}` | `update_purchase` | staff | StoreManage | PurchaseRequest | `Value` | gateway | — |
| DELETE | `/pos/purchases/{id}` | `delete_purchase` | staff | StoreManage | path:Uuid | `Value` | gateway | — |
| POST | `/pos/purchases/{id}/status` | `set_purchase_status` | staff | StoreManage | PurchaseStatusRequest | `Value` | gateway | — |
| POST | `/pos/purchases/{id}/payment` | `set_purchase_payment` | staff | StoreManage | PurchasePaymentRequest | `Value` | gateway | — |
| GET | `/pos/purchase-items` | `list_purchase_items` | staff | FinanceRead atau StoreManage atau StoreSell | ListQuery | halaman `Value` | — | — |
| POST | `/pos/purchase-items` | `create_purchase_item` | staff | StoreManage | PurchaseItemRequest | `Value` | gateway | — |
| GET | `/pos/purchase-items/{id}` | `show_purchase_item` | staff | FinanceRead atau StoreManage | path:Uuid | `Value` | — | — |
| PATCH | `/pos/purchase-items/{id}` | `update_purchase_item` | staff | StoreManage | PurchaseItemRequest | `Value` | gateway | — |
| DELETE | `/pos/purchase-items/{id}` | `delete_purchase_item` | staff | StoreManage | path:Uuid | `Value` | gateway | — |
| GET | `/pos/consignment` | `list_dues` | staff | terautentikasi (tanpa izin khusus) | — | daftar `ConsignorDue` | — | — |
| POST | `/pos/consignment/entries` | `create_entry` | staff | StoreManage | EntryRequest | `Value` | gateway | — |
| DELETE | `/pos/consignment/entries/{id}` | `delete_entry` | staff | StoreManage | path:Uuid | `Value` | gateway | — |
| GET | `/pos/consignment-payouts` | `list_payouts` | staff | FinanceRead atau StoreManage atau StoreSell | ListQuery | halaman `Value` | — | — |
| POST | `/pos/consignment-payouts` | `create_payout` | staff | StoreManage | PayoutRequest | `Value` | gateway | — |
| GET | `/pos/consignment-payouts/{id}` | `show_payout` | staff | terautentikasi (tanpa izin khusus) | path:Uuid | `Value` | — | — |
| POST | `/pos/consignment-payouts/{id}/cancel` | `cancel_payout` | staff | StoreManage | path:Uuid | `Value` | gateway | — |

### A.3 DTO request

**`SalesQuery`** — dipakai `GET /pos`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |
| `shift_id` | `Option<Uuid>` | tidak | Only the sales of this cashier shift. |

**`SaleRequest`** — dipakai `POST /pos`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `items` | `Vec<SaleItem>` | ya | — |
| `payment_method` | `String` | ya | — |
| `client_nonce` | `String` | ya | — |
| `wallet_id` | `Option<Uuid>` | tidak | — |
| `card_uid` | `Option<String>` | tidak | — |
| `fingerprint_template` | `Option<String>` | tidak | — |
| `pin` | `Option<String>` | tidak | — |
| `cash_received_minor` | `Option<i64>` | tidak | Cash the buyer handed over; left out when it was the exact amount. |

**`VoidRequest`** — dipakai `POST /pos/{id}/void`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `reason` | `String` | ya | — |

**`OutletRequest`** — dipakai `POST /pos/outlets`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `kind` | `String` | ya | — |
| `location` | `Option<String>` | tidak | — |
| `manager_employee_id` | `Option<Uuid>` | tidak | — |
| `opening_hours` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |

**`ListQuery`** — dipakai `GET /pos/categories`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `q` | `Option<String>` | tidak | — |
| `sort` | `Option<String>` | tidak | — |
| `dir` | `Option<String>` | tidak | — |
| `archived` | `Option<bool>` | tidak | — |
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CategoryRequest`** — dipakai `POST /pos/categories`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `description` | `Option<String>` | tidak | — |

**`KeysetQuery`** — dipakai `GET /pos/products`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateProductRequest`** — dipakai `POST /pos/products`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `outlet_id` | `Uuid` | ya | — |
| `sku` | `String` | tidak | Left empty, the next code of the workspace is used. |
| `name` | `String` | ya | — |
| `cost_minor` | `Option<i64>` | tidak | — |
| `price_minor` | `i64` | ya | — |
| `stock_qty` | `Option<i32>` | tidak | Goods on the shelf now. Left out, the stock of this product is not counted yet. |
| `category_id` | `Option<Uuid>` | tidak | — |
| `barcode` | `Option<String>` | tidak | — |
| `unit` | `Option<String>` | tidak | — |
| `min_stock` | `Option<i32>` | tidak | — |
| `is_consignment` | `Option<bool>` | tidak | — |
| `consignor_id` | `Option<Uuid>` | tidak | — |

**`ProductRequest`** — dipakai `PATCH /pos/products/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `outlet_id` | `Uuid` | ya | — |
| `sku` | `String` | ya | — |
| `name` | `String` | ya | — |
| `cost_minor` | `Option<i64>` | tidak | — |
| `price_minor` | `i64` | ya | — |
| `category_id` | `Option<Uuid>` | tidak | — |
| `barcode` | `Option<String>` | tidak | — |
| `unit` | `Option<String>` | tidak | — |
| `min_stock` | `Option<i32>` | tidak | — |
| `is_consignment` | `Option<bool>` | tidak | — |
| `consignor_id` | `Option<Option<Uuid>>` | tidak | Counts from the next sale on; what was sold before is still owed to the previous one. |
| `status` | `Option<String>` | tidak | — |

**`OpenShiftRequest`** — dipakai `POST /pos/shifts`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `outlet_id` | `Uuid` | ya | — |
| `opening_cash_minor` | `Option<i64>` | tidak | — |

**`CloseShiftRequest`** — dipakai `POST /pos/shifts/{id}/close`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `closing_cash_minor` | `i64` | ya | Money counted in the drawer. |
| `deposited_minor` | `Option<i64>` | tidak | Handed over right away; left out when that happens later. |
| `note` | `Option<String>` | tidak | Required when the drawer does not match the sales. |

**`DepositShiftRequest`** — dipakai `POST /pos/shifts/{id}/deposit`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `deposited_minor` | `i64` | ya | — |

**`CorrectStockRequest`** — dipakai `POST /pos/products/{id}/stock`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `kind` | `String` | ya | `OPNAME` (the goods were counted) or `RUSAK` (goods broke or got lost). |
| `quantity` | `i32` | ya | Counted goods for `OPNAME`, lost goods for `RUSAK`. |
| `note` | `Option<String>` | tidak | — |

**`SupplierRequest`** — dipakai `POST /pos/suppliers`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `kind` | `String` | ya | — |
| `contact_name` | `Option<String>` | tidak | — |
| `phone` | `Option<String>` | tidak | — |
| `address` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |

**`NewPurchaseRequest`** — dipakai `POST /pos/purchases`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `outlet_id` | `Uuid` | ya | — |
| `supplier_id` | `Uuid` | ya | — |
| `purchase_number` | `Option<String>` | tidak | Without one, the next number is given. |
| `ordered_on` | `Option<NaiveDate>` | tidak | — |
| `note` | `Option<String>` | tidak | — |
| `items` | `Vec<PurchaseLine>` | tidak | — |

**`PurchaseRequest`** — dipakai `PATCH /pos/purchases/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `outlet_id` | `Uuid` | ya | — |
| `supplier_id` | `Uuid` | ya | — |
| `purchase_number` | `Option<String>` | tidak | — |
| `ordered_on` | `Option<NaiveDate>` | tidak | — |
| `note` | `Option<String>` | tidak | — |

**`PurchaseStatusRequest`** — dipakai `POST /pos/purchases/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |
| `received_on` | `Option<NaiveDate>` | tidak | — |

**`PurchasePaymentRequest`** — dipakai `POST /pos/purchases/{id}/payment`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `payment_status` | `String` | ya | — |

**`PurchaseItemRequest`** — dipakai `POST /pos/purchase-items`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `purchase_id` | `Uuid` | ya | — |
| `product_id` | `Uuid` | ya | — |
| `quantity` | `i32` | ya | — |
| `cost_minor` | `Option<i64>` | tidak | Without one, the product's current cost is used. |

**`EntryRequest`** — dipakai `POST /pos/consignment/entries`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `supplier_id` | `Uuid` | ya | — |
| `product_id` | `Uuid` | ya | — |
| `quantity` | `i64` | ya | — |
| `cost_minor` | `i64` | ya | What the consignor gets for one of them. |

**`PayoutRequest`** — dipakai `POST /pos/consignment-payouts`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `supplier_id` | `Uuid` | ya | — |
| `expected_minor` | `i64` | ya | The amount on the screen. A sale may have come in since, and then nothing is paid. |
| `paid_on` | `Option<NaiveDate>` | tidak | Today when it is left out. |
| `note` | `Option<String>` | tidak | — |

### A.4 DTO response

- **`SaleRow`**: `id`, `sale_number`, `payment_method`, `total_minor`, `client_nonce`, `status`, `created_at`, `outlet_id`?, `buyer_name`?, `synced_at`?, `shift_id`?, `cash_received_minor`?
- **`SaleDetail`**: `sale`, `outlet_name`?, `outlet_location`?, `cashier_name`?, `voided_at`?, `void_reason`?, `items`
- **`OutletRow`**: `id`, `name`, `kind`, `location`?, `status`, `manager_employee_id`?, `opening_hours`?
- **`ProductRow`**: `id`, `outlet_id`, `sku`, `name`, `cost_minor`, `price_minor`, `stock_qty`, `status`, `category_id`?, `barcode`?, `unit`, `min_stock`, `is_consignment`, `consignor_id`?, `track_stock`
- **`ShiftRow`**: `id`, `outlet_id`, `cashier_user_id`, `opening_cash_minor`, `sales_total_minor`, `status`, `opened_at`, `closed_at`?, `expected_cash_minor`, `closing_cash_minor`?, `difference_minor`?, `deposited_minor`?, `note`?, `voided_total_minor`, `voided_cash_minor`
- **`ConsignorDue`**: `supplier_id`?, `supplier_name`?, `total_minor`, `items`

### A.5 Tabel dan kolom

**`mod_pos_sale_items`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `sale_id` | `UUID` | ya | — | — | `mod_pos_sales` |
| `item_id` | `UUID` | ya | — | — | `mod_inventory_items` |
| `quantity` | `BIGINT` | ya | — | — | — |
| `price_minor` | `BIGINT` | ya | — | — | — |
| `item_name` | `VARCHAR(160)` | tidak | — | — | — |
| `product_id` | `UUID` | tidak | — | — | `pos_products` |

**`mod_pos_sales`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `sale_number` | `VARCHAR(80)` | ya | — | — | — |
| `payment_method` | `VARCHAR(20)` | ya | — | `CASH`, `QRIS`, `WALLET_CARD`, `WALLET_FINGERPRINT` | — |
| `total_minor` | `BIGINT` | ya | — | — | — |
| `client_nonce` | `VARCHAR(120)` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `synced_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'COMPLETED' | — | — |
| `outlet_id` | `UUID` | tidak | — | — | `pos_outlets` |
| `shift_id` | `UUID` | tidak | — | — | `pos_shifts` |
| `buyer_name` | `VARCHAR(160)` | tidak | — | — | — |
| `wallet_id` | `UUID` | tidak | — | — | — |
| `voided_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `void_reason` | `TEXT` | tidak | — | — | — |
| `cash_received_minor` | `BIGINT` | tidak | — | — | — |

Unik: `UNIQUE (scope_id, client_nonce)`

**`mod_pos_void_requests`** — migrasi `20261210000076_wp102_pos_void.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `sale_id` | `UUID` | ya | — | — | `mod_pos_sales` |
| `reason` | `TEXT` | ya | — | — | — |
| `approval_id` | `UUID` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'PENDING' | `PENDING`, `APPLIED`, `REJECTED`, `CANCELLED` | — |
| `requested_by_user_id` | `UUID` | tidak | — | — | `core_users` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `applied_at` | `TIMESTAMPTZ` | tidak | — | — | — |

**`pos_categories`** — migrasi `20261210000044_pos_store_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(100)` | ya | — | — | — |
| `description` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`pos_consignment_dues`** — migrasi `20261223000145_shop_consignment_payouts.sql`; RLS: ya; One row per product of a sale, and its negative when that sale is voided. The rows without a payout are what the shop still owes.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `product_id` | `UUID` | ya | — | — | `pos_products` |
| `sale_id` | `UUID` | ya | — | — | `mod_pos_sales` |
| `supplier_id` | `UUID` | tidak | — | — | `pos_suppliers` |
| `quantity` | `BIGINT` | ya | — | — | — |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `payout_id` | `UUID` | tidak | — | — | `pos_consignment_payouts` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`pos_consignment_payouts`** — migrasi `20261223000145_shop_consignment_payouts.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `payout_number` | `VARCHAR(50)` | ya | — | — | — |
| `supplier_id` | `UUID` | ya | — | — | `pos_suppliers` |
| `paid_on` | `DATE` | ya | — | — | — |
| `total_minor` | `BIGINT` | ya | — | — | — |
| `items` | `JSONB` | ya | — | — | — |
| `status` | `VARCHAR(10)` | ya | 'PAID' | `PAID`, `CANCELLED` | — |
| `note` | `VARCHAR(500)` | tidak | — | — | — |
| `paid_by_user_id` | `UUID` | tidak | — | — | `core_users` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`pos_outlets`** — migrasi `20261210000044_pos_store_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `kind` | `VARCHAR(20)` | ya | — | `KOPERASI`, `KANTIN`, `TOKO_KITAB`, `MINIMARKET` | — |
| `location` | `VARCHAR(200)` | tidak | — | — | — |
| `manager_employee_id` | `UUID` | tidak | — | — | `mod_employees` |
| `opening_hours` | `VARCHAR(120)` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'OPEN' | `OPEN`, `CLOSED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`pos_products`** — migrasi `20261210000044_pos_store_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `outlet_id` | `UUID` | ya | — | — | `pos_outlets` |
| `category_id` | `UUID` | tidak | — | — | `pos_categories` |
| `sku` | `VARCHAR(50)` | ya | — | — | — |
| `barcode` | `VARCHAR(80)` | tidak | — | — | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `unit` | `VARCHAR(12)` | ya | 'PCS' | `PCS`, `PAK`, `BOTOL`, `BOX`, `KG`, `LUSIN`, `EKS` | — |
| `cost_minor` | `BIGINT` | ya | 0 | — | — |
| `price_minor` | `BIGINT` | ya | — | — | — |
| `stock_qty` | `INTEGER` | ya | 0 | — | — |
| `min_stock` | `INTEGER` | ya | 5 | — | — |
| `is_consignment` | `BOOLEAN` | ya | FALSE | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `track_stock` | `BOOLEAN` | ya | FALSE | — | — |
| `consignor_id` | `UUID` | tidak | — | — | `pos_suppliers` |

Unik: `UNIQUE (scope_id, sku)`

**`pos_purchase_items`** — migrasi `20261210000044_pos_store_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `purchase_id` | `UUID` | ya | — | — | `pos_purchases` |
| `product_id` | `UUID` | ya | — | — | `pos_products` |
| `quantity` | `INTEGER` | ya | — | — | — |
| `cost_minor` | `BIGINT` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`pos_purchases`** — migrasi `20261210000044_pos_store_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `purchase_number` | `VARCHAR(50)` | tidak | — | — | — |
| `outlet_id` | `UUID` | ya | — | — | `pos_outlets` |
| `supplier_id` | `UUID` | ya | — | — | `pos_suppliers` |
| `ordered_on` | `DATE` | ya | — | — | — |
| `received_on` | `DATE` | tidak | — | — | — |
| `total_minor` | `BIGINT` | ya | 0 | — | — |
| `payment_status` | `VARCHAR(16)` | ya | 'UNPAID' | `UNPAID`, `PAID` | — |
| `status` | `VARCHAR(16)` | ya | 'DRAFT' | `DRAFT`, `ORDERED`, `RECEIVED`, `CANCELLED` | — |
| `note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`pos_shifts`** — migrasi `20261210000044_pos_store_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `outlet_id` | `UUID` | ya | — | — | `pos_outlets` |
| `cashier_user_id` | `UUID` | ya | — | — | `core_users` |
| `opened_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `closed_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `opening_cash_minor` | `BIGINT` | ya | 0 | — | — |
| `sales_total_minor` | `BIGINT` | ya | 0 | — | — |
| `expected_cash_minor` | `BIGINT` | ya | 0 | — | — |
| `closing_cash_minor` | `BIGINT` | tidak | — | — | — |
| `difference_minor` | `BIGINT` | tidak | — | — | — |
| `deposited_minor` | `BIGINT` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'OPEN' | `OPEN`, `CLOSED`, `DEPOSITED`, `VERIFIED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `note` | `VARCHAR(500)` | tidak | — | — | — |
| `voided_total_minor` | `BIGINT` | ya | 0 | — | — |
| `voided_cash_minor` | `BIGINT` | ya | 0 | — | — |

**`pos_stock_moves`** — migrasi `20261210000044_pos_store_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `product_id` | `UUID` | ya | — | — | `pos_products` |
| `moved_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `kind` | `VARCHAR(20)` | ya | — | `PEMBELIAN`, `PENJUALAN`, `RETUR`, `OPNAME`, `RUSAK`, `KONSINYASI` | — |
| `quantity` | `INTEGER` | ya | — | — | — |
| `reference` | `VARCHAR(120)` | tidak | — | — | — |
| `note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`pos_suppliers`** — migrasi `20261210000044_pos_store_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `kind` | `VARCHAR(20)` | ya | — | `DISTRIBUTOR`, `PRODUSEN`, `KONSINYASI` | — |
| `contact_name` | `VARCHAR(120)` | tidak | — | — | — |
| `phone` | `VARCHAR(30)` | tidak | — | — | — |
| `address` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_pos_sale_items.sale_id` | `mod_pos_sales` | `pos` | tidak |
| `mod_pos_sale_items.item_id` | `mod_inventory_items` | `inventory` | ya |
| `mod_pos_sale_items.product_id` | `pos_products` | `pos` | tidak |
| `mod_pos_sales.outlet_id` | `pos_outlets` | `pos` | tidak |
| `mod_pos_sales.shift_id` | `pos_shifts` | `pos` | tidak |
| `mod_pos_void_requests.sale_id` | `mod_pos_sales` | `pos` | tidak |
| `mod_pos_void_requests.requested_by_user_id` | `core_users` | `core` | tidak |
| `pos_consignment_dues.product_id` | `pos_products` | `pos` | tidak |
| `pos_consignment_dues.sale_id` | `mod_pos_sales` | `pos` | tidak |
| `pos_consignment_dues.supplier_id` | `pos_suppliers` | `pos` | tidak |
| `pos_consignment_dues.payout_id` | `pos_consignment_payouts` | `pos` | tidak |
| `pos_consignment_payouts.supplier_id` | `pos_suppliers` | `pos` | tidak |
| `pos_consignment_payouts.paid_by_user_id` | `core_users` | `core` | tidak |
| `pos_outlets.manager_employee_id` | `mod_employees` | `employees` | ya |
| `pos_outlets.person_id` | `core_persons` | `core` | tidak |
| `pos_products.outlet_id` | `pos_outlets` | `pos` | tidak |
| `pos_products.category_id` | `pos_categories` | `pos` | tidak |
| `pos_products.consignor_id` | `pos_suppliers` | `pos` | tidak |
| `pos_purchase_items.purchase_id` | `pos_purchases` | `pos` | tidak |
| `pos_purchase_items.product_id` | `pos_products` | `pos` | tidak |
| `pos_purchases.outlet_id` | `pos_outlets` | `pos` | tidak |
| `pos_purchases.supplier_id` | `pos_suppliers` | `pos` | tidak |
| `pos_shifts.outlet_id` | `pos_outlets` | `pos` | tidak |
| `pos_shifts.cashier_user_id` | `core_users` | `core` | tidak |
| `pos_stock_moves.product_id` | `pos_products` | `pos` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `CARD_REQUIRED` | — | Pembayaran kartu memerlukan card_uid. | POST /pos |
| `DUPLICATE_SALE` | — | Transaksi dengan nonce ini sudah tercatat. | POST /pos |
| `EMPTY_SALE` | — | Penjualan harus punya item. | POST /pos |
| `FINGERPRINT_REQUIRED` | — | Pembayaran sidik jari memerlukan fingerprint_id dari perangkat. | POST /pos |
| `INSUFFICIENT_STOCK` | — | Stok {} tinggal {}. | POST /pos |
| `INVALID_PAYMENT_METHOD` | — | Metode harus CASH, QRIS, WALLET_CARD, atau WALLET_FINGERPRINT. | POST /pos |
| `INVALID_SALE_ITEM` | — | Jumlah dan harga item tidak valid. | POST /pos |
| `ITEM_NAME_REQUIRED` | — | item_name wajib diisi saat Inventory tidak aktif. | POST /pos |
| `ITEM_REQUIRED` | — | item_id wajib diisi saat Inventory aktif. | POST /pos |
| `NONCE_REQUIRED` | — | client_nonce wajib diisi untuk antrean offline. | POST /pos |
| `POS_CASH_SHORT` | — | Uang yang diterima kurang dari total belanja. | POST /pos |
| `POS_CONSIGNMENT_CHANGED` | — | Utang ke penitip ini baru saja berubah. Muat ulang, lalu periksa jumlahnya lagi. | POST /pos/consignment-payouts |
| `POS_CONSIGNMENT_FIXED` | — | Barang ini sudah ada di pembelian, jadi pilihan barang titipan tidak dapat diubah. Buat barang baru dengan kode lain. | PATCH /pos/products/{id} |
| `POS_CONSIGNMENT_FROM_SALE` | — | Utang ini berasal dari penjualan. Batalkan penjualannya bila keliru. | DELETE /pos/consignment/entries/{id} |
| `POS_CONSIGNMENT_NOTHING_DUE` | — | Tidak ada yang perlu dibayar ke penitip ini. | POST /pos/consignment-payouts |
| `POS_CONSIGNOR_NOT_NEEDED` | — | Penitip hanya diisi untuk barang titipan. | PATCH /pos/products/{id}; POST /pos/products |
| `POS_COST_INVALID` | — | Isi harga pokok lebih dari Rp 0. | POST /pos/consignment/entries |
| `POS_DEPOSIT_INVALID` | — | Setoran harus lebih dari 0 dan tidak melebihi uang di laci setelah dikurangi penjualan yang dibatalkan. | POST /pos/shifts/{id}/close; POST /pos/shifts/{id}/deposit |
| `POS_ITEM_MOVED` | — | Barang tidak dapat dipindah ke pembelian lain. | PATCH /pos/purchase-items/{id} |
| `POS_OTHER_CONSIGNOR` | — | {product} adalah barang titipan {consignor}. Buat barang sendiri untuk pemasok ini, atau ganti penitipnya di data barang. | POST /pos/purchases/{id}/status |
| `POS_OUTLET_CLOSED` | — | Outlet ini sedang ditutup. Pilih outlet yang dibuka. | POST /pos/shifts |
| `POS_PRODUCT_INACTIVE` | — | {} sudah tidak dijual. | POST /pos |
| `POS_PRODUCT_NOT_CONSIGNED` | — | Pilih produk yang bertanda Barang titipan. | POST /pos/consignment/entries |
| `POS_PRODUCT_NOT_FOUND` | — | Produk tidak ditemukan di toko ini. Muat ulang layar kasir. | POST /pos |
| `POS_PURCHASE_EMPTY` | — | Tambahkan barang yang dibeli dulu. | POST /pos/purchases/{id}/status |
| `POS_PURCHASE_HAS_ITEMS` | — | Barang di pembelian ini milik outlet sebelumnya. Hapus barangnya dulu. | PATCH /pos/purchases/{id} |
| `POS_QUANTITY_INVALID` | — | Jumlah terlalu besar. | POST /pos/consignment/entries; POST /pos/products/{id}/stock |
| `POS_RECEIVED_BEFORE_ORDER` | — | Tanggal terima tidak boleh sebelum tanggal pesan. | POST /pos/purchases/{id}/status |
| `POS_SALE_TWO_OUTLETS` | — | Satu penjualan hanya untuk barang dari satu outlet. | POST /pos |
| `POS_SHIFT_ALREADY_OPEN` | — | — | POST /pos/shifts |
| `POS_SHIFT_NOTE_REQUIRED` | — | Uang di laci kurang dari catatan penjualan. Hitung ulang, atau tulis sebabnya di sini. | POST /pos/shifts/{id}/close |
| `POS_SHIFT_NOT_YOURS` | — | Ini shift kasir lain. Hanya kasirnya atau pengelola toko yang dapat menutup dan menyetornya. | POST /pos/shifts/{id}/close; POST /pos/shifts/{id}/deposit |
| `POS_SHIFT_OTHER_OUTLET` | — | Shift Anda terbuka di outlet lain. Tutup dulu, lalu buka shift di outlet ini. | POST /pos |
| `POS_SHIFT_REQUIRED` | — | Buka shift kasir dulu sebelum menjual barang toko. | POST /pos |
| `POS_SHIFT_SELF_VERIFY` | — | Shift Anda sendiri diperiksa orang lain: pengelola toko, bendahara, atau admin. | POST /pos/shifts/{id}/verify |
| `PRICE_REQUIRED` | — | price_minor wajib diisi saat Inventory tidak aktif. | POST /pos |
| `REASON_REQUIRED` | — | Alasan pembatalan wajib diisi. | POST /pos/{id}/void |
| `ROW_NOT_FOUND` | — | Data tidak ditemukan pada ruang kerja ini. | DELETE /pos/purchase-items/{id}; PATCH /pos/purchase-items/{id} |
| `SALE_NOT_FOUND` | — | Penjualan tidak ditemukan. | GET /pos/{id}; POST /pos/{id}/void |
| `SALE_NOT_VOIDABLE` | — | Penjualan ini tidak dapat dibatalkan. | POST /pos/{id}/void |
| `STATUS_FINAL` | — | Utang ini sudah dibayar. Batalkan pembayarannya dulu bila keliru. | DELETE /pos/consignment/entries/{id}; POST /pos/purchases/{id}/status |
| `VOID_PENDING` | — | Penjualan ini masih punya permintaan pembatalan yang menunggu keputusan. | POST /pos/{id}/void |
| `WALLET_REQUIRED` | — | Pembayaran dompet memerlukan wallet_id. | POST /pos |

### A.8 Konfigurasi UI web generik

Judul: **Kasir & Kantin** — layar `/pos/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `kasir` | Layar kasir | `mod_pos_sales` | ya |
| `shift` | Shift kasir & setoran | `pos_shifts` | ya |
| `penjualan` | Riwayat penjualan | `mod_pos_sales` | ya |
| `produk` | Produk & harga | `pos_products` | ya |
| `stok` | Stok & opname | `pos_products` | ya |
| `mutasi-stok` | Mutasi stok | `pos_stock_moves` | ya |
| `kategori` | Kategori produk | `pos_categories` | ya |
| `pembelian` | Pembelian / restok | `pos_purchases` | ya |
| `item-pembelian` | Item pembelian | `pos_purchase_items` | tidak (tab anak/tautan) |
| `titipan` | Utang titipan | `pos_consignment_payouts` | ya |
| `pembayaran-titipan` | Pembayaran titipan | `pos_consignment_payouts` | ya |
| `pemasok` | Pemasok | `pos_suppliers` | ya |
| `outlet` | Outlet | `pos_outlets` | ya |
| `laporan` | Laporan toko | `mod_pos_sales` | ya |

<!-- AUTO:END -->
