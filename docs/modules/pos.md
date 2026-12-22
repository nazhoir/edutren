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
| Rute web | `/modules/pos` (riwayat), `/modules/pos/cashier` (custom `pos/cashier`, ada) |
| Menu | Plugin › Operasional › Kasir |
| Prasyarat (informasi) | `invoicing`, `inventory` (opsional: tanpa inventory, item ditulis nama) |
| Terkait | `wallet` (kartu/sidik jari), `services/pos-hardware-bridge` |
| Peran terkait | `CASHIER` (kasir) |
| Status implementasi | Backend: penjualan multi item, metode CASH/QRIS/WALLET_CARD/WALLET_FINGERPRINT, antrean offline (nonce), potong stok + harga master bila inventory aktif, permintaan void lewat approval yang mengembalikan stok/dompet dan membalik jurnal, jurnal otomatis (T-046/T-092). UI web: form generik satu item. Mobile: - |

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
| F-04 | Potong stok & harga master | Bila `inventory` aktif: `item_id` wajib, stok dipotong dalam transaksi yang sama, harga diambil dari master; override harga hanya `StoreManage`. | Ada | T-046 |
| F-05 | Pembayaran dompet | Debit dompet dengan otorisasi kartu/sidik jari/PIN. | Ada | — |
| F-06 | Layar kasir | Grid barang, cari/pindai barcode, keranjang, tombol bayar per metode, uang kembali. | Belum | — |
| F-07 | Struk | Cetak/kirim struk (printer termal). | Belum | — |
| F-08 | Retur/batal | `POST /pos/{id}/void` membuat `mod_pos_void_requests` + approval kategori `pos` (`POS_VOID`); saat disetujui (`apply_void_decision`) stok kembali, saldo dompet dikembalikan, jurnal dibalik atomik. | Ada (API) | T-046, BR-FIN-01 |
| F-09 | Shift kasir | Buka/tutup shift, setoran kas, selisih. | Belum | — |
| F-10 | Detail & laporan | Detail penjualan, rekap harian per metode/kasir/barang. | Belum | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Catatan |
|---|---|---|---|
| Penjualan | `mod_pos_sales` | unik `(scope_id, client_nonce)`; `sale_number` | metode 4 nilai; `synced_at`, `status`, `wallet_id`, `voided_at`, `void_reason` |
| Item penjualan | `mod_pos_sale_items` | - | `item_id` → `mod_inventory_items` (opsional), `item_name` bila tanpa inventory |
| Permintaan void | `mod_pos_void_requests` | unik pending per penjualan | `PENDING`, `APPLIED`, `REJECTED`; tautan `approval_id` |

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
| Pemasok | `pos_suppliers` | — | — |
| Shift kasir | `pos_shifts` | buka/tutup, kas awal/akhir | `pos_outlets` |
| Pembelian | `pos_purchases` | `DRAFT/RECEIVED/CANCELLED` | `pos_suppliers`, `pos_outlets` |
| Item pembelian | `pos_purchase_items` | — | `pos_purchases`, `pos_products` |
| Pergerakan stok | `pos_stock_moves` | masuk/keluar/penyesuaian | `pos_products`, `pos_outlets` |

Kedelapan tabel ditulis lewat `/api/v1/rows/pos/<tabel>`; penjualan (`mod_pos_sales`) dan itemnya
tetap hanya lewat `POST /pos` supaya nonce idempoten dan saldo terjaga.

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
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

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Konfirmasi | Endpoint | Status |
|---|---|---|---|---|---|
| A-01 | Riwayat penjualan | `FinanceRead` | — | `GET /pos` | Ada (tanpa izin baca khusus) |
| A-02 | Bayar (Tunai/QRIS/Kartu/Sidik jari) | `FinanceWrite` | ringkasan total | `POST /pos` | Ada |
| A-03 | Batalkan penjualan | `FinanceWrite` | ya + alasan | `POST /pos/{id}/void` | Ada (API) |
| A-04 | Cetak struk | `FinanceWrite` | — | target, belum ada di kode: `GET /pos/{id}/receipt` | Belum |
| A-05 | Buka/tutup shift | `FinanceWrite` | ya | target `POST /pos/shifts`, `.../close` | Belum |

### 7.1 Endpoint dari router gabungan

Endpoint berikut dipasang lewat `.merge(...)` di router modul dan baru terdata setelah inventaris mengikuti router gabungan (PR 63 modul). Ketentuannya sama dengan aksi di atas.

| Aksi | Izin | Endpoint | Galat utama | Status |
|---|---|---|---|---|
| list outlets | `StoreManage` atau `StoreSell` | `GET /pos/outlets` | — | Ada (API) |
| create outlet | `StoreManage` | `POST /pos/outlets` | — | Ada (API) |
| list products | `StoreManage` atau `StoreSell` | `GET /pos/products` | — | Ada (API) |
| create product | `StoreManage` | `POST /pos/products` | — | Ada (API) |
| list shifts | `FinanceRead` atau `StoreManage` atau `StoreSell` | `GET /pos/shifts` | — | Ada (API) |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Sinkron antrean offline | Perangkat mengirim transaksi tertunda berurutan; duplikat (nonce sama) diabaikan dengan aman. | Ada (per transaksi lewat nonce) |
| B-02 | Ekspor penjualan | Per hari/kasir/metode/barang. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Penjualan | Ada `POST /pos` | Ada `GET /pos` | Belum | **Tidak boleh** | **Tidak boleh**; batal = `POST /pos/{id}/void` (via approval) |
| Item penjualan | Ada (bersama penjualan) | Belum | Belum | Tidak boleh | Tidak boleh |

## 10. Alur Status

Penjualan final saat dicatat. Target: `COMPLETED → VOIDED` (dengan reversal stok & dana).
Sinkron: `synced_at` terisi saat diterima server. Void: `COMPLETED` → `VOID_PENDING` (approval `POS_VOID`) → `VOIDED` bila disetujui atau kembali `COMPLETED` bila ditolak; stok, dompet, dan jurnal dipulihkan/dibalik saat `VOIDED`.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Penjualan ≥ 1 item valid. | `EMPTY_SALE`, `INVALID_SALE_ITEM` | Ada |
| R-02 | Metode valid; data otorisasi sesuai metode. | `INVALID_PAYMENT_METHOD`, `WALLET_REQUIRED`, `CARD_REQUIRED`, `FINGERPRINT_REQUIRED` | Ada |
| R-03 | Satu nonce satu penjualan. | `NONCE_REQUIRED`, `DUPLICATE_SALE` | Ada |
| R-04 | Inventory aktif → item dari master + potong stok; tidak aktif → nama item wajib. | `ITEM_REQUIRED`, `ITEM_NAME_REQUIRED` | Ada |
| R-05 | Pembayaran dompet mengikuti aturan dompet (saldo, batas harian, PIN, kartu dicabut). | aturan `wallet` | Ada |

## 12. Hak Akses

Lihat `FinanceRead` (target); jual `FinanceWrite` (ADMIN, CASHIER/KASIR, peran keuangan); void
target butuh supervisor.

## 13. Integrasi, Audit, dan Notifikasi

- **Inventory:** potong stok transaksional + harga master (`item_price_tx`), kembalikan saat void (`restore_stock_tx`). **Wallet:** debit dompet, refund `REVERSAL` saat void. **Hardware bridge:** RFID & sidik jari.
- **Accounting:** jurnal `pos_sale` (debit CASH/WALLET_LIABILITY, kredit REVENUE) dibuat saat penjualan dan dibalik saat void (`reverse_source_journal_in_tx`).
- **Approvals:** kategori `pos` (`POS_VOID`, peran `INSTITUTION_ADMIN`); efek lewat outbox handler `"pos"` → `apply_void_decision`. **Audit:** gateway + domain void.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Layar kasir tidak ada (form generik satu item, nonce diketik). | Kasir tidak dapat dipakai di lapangan. | P1 | T-111 |
| G-02 | Struk dan shift belum ada; void sudah tersedia lewat approval (API). | Kesalahan transaksi dapat dikoreksi lewat approval; struk/shift manual. | P1 | - |
| G-03 | Detail & laporan penjualan belum ada. | Rekap harian manual. | P2 | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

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
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/app/screens/PosCashier.svelte` |
| Jumlah endpoint / tabel | 9 / 11 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/pos` | `list` | staff | FinanceRead + StoreManage + StoreSell | KeysetQuery | halaman `SaleRow` | — | — |
| POST | `/pos` | `create_sale` | staff | FinanceWrite atau StoreManage atau StoreSell | SaleRequest | `SaleRow` | gateway | wajib |
| POST | `/pos/{id}/void` | `request_void` | staff | FinanceWrite | VoidRequest | `Value` | gateway | — |
| GET | `/pos/outlets` | `list_outlets` | staff | StoreManage atau StoreSell | — | daftar `OutletRow` | — | — |
| POST | `/pos/outlets` | `create_outlet` | staff | StoreManage | CreateOutletRequest | `OutletRow` | gateway | — |
| GET | `/pos/products` | `list_products` | staff | StoreManage atau StoreSell | KeysetQuery | halaman `ProductRow` | — | — |
| POST | `/pos/products` | `create_product` | staff | StoreManage | CreateProductRequest | `ProductRow` | gateway | — |
| GET | `/pos/shifts` | `list_shifts` | staff | FinanceRead atau StoreManage atau StoreSell | KeysetQuery | halaman `ShiftRow` | — | — |
| POST | `/pos/shifts` | `open_shift` | staff | StoreSell | OpenShiftRequest | `ShiftRow` | gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /pos`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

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

**`VoidRequest`** — dipakai `POST /pos/{id}/void`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `reason` | `String` | ya | — |

**`CreateOutletRequest`** — dipakai `POST /pos/outlets`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `kind` | `String` | ya | — |
| `location` | `Option<String>` | tidak | — |

**`CreateProductRequest`** — dipakai `POST /pos/products`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `outlet_id` | `Uuid` | ya | — |
| `sku` | `String` | ya | — |
| `name` | `String` | ya | — |
| `cost_minor` | `Option<i64>` | tidak | — |
| `price_minor` | `i64` | ya | — |
| `stock_qty` | `Option<i32>` | tidak | — |
| `category_id` | `Option<Uuid>` | tidak | — |
| `barcode` | `Option<String>` | tidak | — |
| `unit` | `Option<String>` | tidak | — |
| `min_stock` | `Option<i32>` | tidak | — |
| `is_consignment` | `Option<bool>` | tidak | — |

**`OpenShiftRequest`** — dipakai `POST /pos/shifts`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `outlet_id` | `Uuid` | ya | — |
| `opening_cash_minor` | `Option<i64>` | tidak | — |

### A.4 DTO response

- **`SaleRow`**: `id`, `sale_number`, `payment_method`, `total_minor`, `client_nonce`, `status`, `created_at`
- **`OutletRow`**: `id`, `name`, `kind`, `location`?, `status`
- **`ProductRow`**: `id`, `outlet_id`, `sku`, `name`, `cost_minor`, `price_minor`, `stock_qty`, `status`
- **`ShiftRow`**: `id`, `outlet_id`, `cashier_user_id`, `opening_cash_minor`, `sales_total_minor`, `status`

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
| `status` | `VARCHAR(16)` | ya | 'PENDING' | `PENDING`, `APPLIED`, `REJECTED` | — |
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
| `pos_outlets.manager_employee_id` | `mod_employees` | `employees` | ya |
| `pos_outlets.person_id` | `core_persons` | `core` | tidak |
| `pos_products.outlet_id` | `pos_outlets` | `pos` | tidak |
| `pos_products.category_id` | `pos_categories` | `pos` | tidak |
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
| `INVALID_PAYMENT_METHOD` | — | Metode harus CASH, QRIS, WALLET_CARD, atau WALLET_FINGERPRINT. | POST /pos |
| `INVALID_SALE_ITEM` | — | Jumlah dan harga item tidak valid. | POST /pos |
| `ITEM_NAME_REQUIRED` | — | item_name wajib diisi saat Inventory tidak aktif. | POST /pos |
| `ITEM_REQUIRED` | — | item_id wajib diisi saat Inventory aktif. | POST /pos |
| `NONCE_REQUIRED` | — | client_nonce wajib diisi untuk antrean offline. | POST /pos |
| `NOT_FOUND` | — | Gerai atau kategori tidak ditemukan pada ruang kerja ini. | POST /pos/products |
| `PRICE_REQUIRED` | — | price_minor wajib diisi saat Inventory tidak aktif. | POST /pos |
| `REASON_REQUIRED` | — | Alasan pembatalan wajib diisi. | POST /pos/{id}/void |
| `SALE_NOT_FOUND` | — | Penjualan tidak ditemukan. | POST /pos/{id}/void |
| `SALE_NOT_VOIDABLE` | — | Penjualan ini tidak dapat dibatalkan. | POST /pos/{id}/void |
| `VOID_PENDING` | — | Penjualan ini masih punya permintaan void yang menunggu keputusan. | POST /pos/{id}/void |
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
| `pemasok` | Pemasok | `pos_suppliers` | ya |
| `outlet` | Outlet | `pos_outlets` | ya |
| `laporan` | Laporan toko | `mod_pos_sales` | ya |

<!-- AUTO:END -->
