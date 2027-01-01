# Persediaan (Inventory) — `inventory`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `inventory` |
| Nama tampil | Persediaan |
| Tier / kategori | Plugin / Operasional |
| Prefix API | `/api/v1/inventory` |
| Crate | `mod-inventory` |
| Rute web | `/modules/inventory` (barang), `/modules/inventory/warehouses`, `/modules/inventory/{id}` (target) |
| Menu | Plugin › Operasional › Persediaan |
| Dipakai oleh | `pos` (potong stok saat penjualan bila modul aktif; `mod_pos_sale_items.item_id`) |
| Status implementasi | Backend: gudang, barang, harga jual master (`PATCH /inventory/items/{id}/price`), stok, penyesuaian, potong & kembalikan stok untuk POS. UI web: generik (tambah barang, aksi Sesuaikan). Mobile: - |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Stok multi-gudang (koperasi, dapur asrama, ATK) dengan pencatatan perubahan stok dan
pemotongan otomatis dari penjualan POS bila toko belum punya produk sendiri (K-80).

**Termasuk.** Gudang, barang (SKU, satuan), saldo stok, penyesuaian (+/−), penerimaan, mutasi antar
gudang, kartu stok, stok minimum, opname.

**Tidak termasuk.** Aset tetap (`assets`), kasir (`pos`), pembelian ke pemasok (target).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Gudang | Kode unik per ruang kerja. | Ada | FR-OPS-02 |
| F-02 | Barang | SKU unik per ruang kerja, satuan (default `pcs`), milik satu gudang. | Ada | FR-OPS-02 |
| F-03 | Penyesuaian stok | Tambah/kurang stok (`quantity_delta` ≠ 0); stok tidak negatif. | Ada | — |
| F-04 | Potong stok POS | `deduct_stock_tx` dipanggil dalam transaksi penjualan; jumlah harus positif. Hanya bila toko belum punya produk sendiri. | Ada | T-022, K-80 |
| F-05 | Kartu stok | Riwayat setiap perubahan (sumber, jumlah, saldo, pelaku). | Belum (hanya saldo akhir) | — |
| F-06 | Penerimaan & mutasi | Barang masuk (dengan harga pokok), pindah antar gudang. | Belum | — |
| F-07 | Stok minimum | Peringatan bila di bawah minimum. | Belum | — |
| F-08 | Stok opname | Hitung fisik → selisih → penyesuaian massal dengan persetujuan. | Belum | — |
| F-09 | Harga jual | `price_minor` master barang untuk POS (`PATCH /inventory/items/{id}/price`, `FinanceWrite`); kategori barang belum. | Sebagian | T-046 |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Catatan |
|---|---|---|---|
| Gudang | `mod_inventory_warehouses` | unik `(scope_id, code)` | — |
| Barang | `mod_inventory_items` | unik `(scope_id, sku)` | `warehouse_id` → gudang; satuan default `pcs` |
| Stok | `mod_inventory_stock` | satu baris per barang | `quantity` (CHECK ≥ 0), `updated_at` |

Relasi: barang → gudang; stok → barang; masuk dari `mod_pos_sale_items.item_id` (lintas modul `pos`).

```mermaid
erDiagram
    mod_inventory_warehouses ||--o{ mod_inventory_items : gudang
    mod_inventory_items ||--|| mod_inventory_stock : saldo
    mod_inventory_items ||--o{ mod_pos_sale_items : terjual
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/inventory` | list barang + stok | `FinanceRead` | Sebagian |
| H-02 | `/modules/inventory/warehouses` | list + form | `FinanceRead` | Belum |
| H-03 | `/modules/inventory/{id}` | detail (ringkasan, kartu stok, penjualan) | `FinanceRead` | Belum |
| H-04 | `/modules/inventory/opname` (target, view belum diverifikasi) | custom (lembar hitung) | `FinanceWrite` | Belum |

**H-01:** cari SKU/nama; filter gudang, stok rendah/habis; kolom SKU, Nama, Gudang (nama), Stok,
Satuan; aksi **Sesuaikan stok**, **Lihat**; massal: ekspor, cetak label barcode. Kondisi kode: kolom SKU,
nama, ID gudang (UUID), jumlah; aksi Sesuaikan.

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Gudang | `POST /inventory/warehouses` | Kode (ya), Nama (ya) | `WAREHOUSE_INCOMPLETE`, `WAREHOUSE_EXISTS` | Ada (API) |
| FM-02 Barang | `POST /inventory/items` (alias `POST /inventory` dihapus 2026-12-21) | Gudang (`warehouse_id`, picker; ya), SKU (ya), Nama (ya), Satuan (`unit`; default pcs) | `ITEM_INCOMPLETE`, `WAREHOUSE_NOT_FOUND`, `SKU_EXISTS` | Ada (UI: UUID gudang) |
| FM-03 Sesuaikan stok | `POST /inventory/items/{id}/adjust` | Perubahan (`quantity_delta`, angka ±; ya), Alasan (target) | ≠ 0 (`NO_CHANGE`); stok tidak negatif; barang ada (`ITEM_NOT_FOUND`) | Ada (alasan Belum) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Lihat barang | `FinanceRead` | `GET /inventory/items` (alias `GET /inventory` dihapus 2026-12-21) | Ada (tanpa izin baca khusus) |
| A-02 | Tambah barang | `FinanceWrite` | `POST /inventory/items` (alias `POST /inventory` dihapus 2026-12-21) | Ada |
| A-03 | Lihat/tambah gudang | `FinanceRead` / `FinanceWrite` | `GET /inventory/warehouses`, `POST /inventory/warehouses` | Ada (API) |
| A-04 | Sesuaikan stok | `FinanceWrite` | `POST /inventory/items/{id}/adjust` | Ada |
| A-05 | Ubah/arsip barang & gudang | `FinanceWrite` | target `PATCH /inventory/items/{id}`, `PATCH /inventory/warehouses/{id}` | Belum |
| A-08 | Tetapkan harga jual | `FinanceWrite` | `PATCH /inventory/items/{id}/price` | Ada (API) |
| A-06 | Mutasi antar gudang | `FinanceWrite` | target `POST /inventory/transfers` | Belum |
| A-07 | Kartu stok | `FinanceRead` | target, belum ada di kode: `GET /inventory/items/{id}/movements` | Belum |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Impor barang + stok awal | CSV gudang (kode), SKU, nama, satuan, stok awal; kunci SKU. | Belum |
| B-02 | Opname massal | Unggah hasil hitung → pratinjau selisih → terapkan sebagai penyesuaian. | Belum |
| B-03 | Ekspor stok | Per gudang/tanggal. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Gudang | Ada | Ada | Belum | Belum | arsip Belum (hapus bila kosong) |
| Barang | Ada | Ada (beserta stok) | Belum | Belum | arsip Belum (hapus Tidak boleh bila pernah terjual) |
| Stok | otomatis saat barang dibuat | Ada (gabung barang) | — | via `POST /inventory/items/{id}/adjust` & POS | Tidak boleh |

## 10. Alur Status

Tidak ada status. Saldo stok berubah hanya lewat penyesuaian, penjualan POS, dan (target) penerimaan/mutasi/opname.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Kode gudang dan SKU unik per ruang kerja. | `WAREHOUSE_EXISTS`, `SKU_EXISTS` | Ada |
| R-02 | Penyesuaian tidak nol; stok tidak negatif. | `NO_CHANGE`, CHECK stok | Ada |
| R-03 | Potong stok POS positif dan ber-scope (barang tenant lain ditolak). | `INVALID_QUANTITY`, `ITEM_NOT_FOUND` (T-022) | Ada |
| R-04 | Setiap perubahan stok tercatat di kartu stok. | target | Belum |
| R-05 | Harga master tidak negatif; POS wajib memakai harga master (override hanya pengelola toko `StoreManage`); void mengembalikan stok. | `INVALID_PRICE`, `Forbidden` override, `restore_stock_tx` | Ada |

## 12. Hak Akses

Lihat `FinanceRead` (target; kode hanya login). Tulis `FinanceWrite` (ADMIN, peran keuangan, KASIR).
Target: peran gudang khusus (`WAREHOUSE_KEEPER`).

## 13. Integrasi, Audit, dan Notifikasi

- **POS:** `deduct_stock_tx` dalam transaksi penjualan; `restore_stock_tx` saat void disetujui; `item_price_tx` membaca nama + harga master; `ITEM_REQUIRED` di POS bila inventory aktif.
- **Accounting (target):** nilai persediaan dan HPP.
- **Audit:** gateway. **Notifikasi (target):** stok di bawah minimum.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Tidak ada kartu stok (riwayat perubahan). | Selisih stok tidak dapat ditelusuri. | P1 | — |
| G-02 | Penerimaan, mutasi, opname belum ada. | Operasional gudang manual. | P1 | — |
| G-03 | UI meminta UUID gudang; tidak ada halaman gudang/detail. | Pemakaian web sulit. | P1 | T-110 |
| G-04 | Rute ganda `/inventory` dan `/inventory/items`. Selesai 2026-12-21: alias `/inventory` dihapus; layar saldo stok memakai `/inventory/items`. | Kontrak membingungkan. | P3 | `docs/tasks/1797810000_RUTE_GANDA.md` |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `inventory` |
| Nama manifest | Inventaris |
| Tier | Plugin |
| Kategori | Operasional (`Operations`) |
| Crate | `mod-inventory` |
| Prefix API | `/api/v1/inventory` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/inventory` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/operations/screens/PosCashier.svelte` |
| Jumlah endpoint / tabel | 6 / 3 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/inventory/warehouses` | `list_warehouses` | staff | FinanceRead + StoreManage | — | daftar `WarehouseRow` | — | — |
| POST | `/inventory/warehouses` | `create_warehouse` | staff | FinanceWrite | WarehouseRequest | `WarehouseRow` | gateway | — |
| GET | `/inventory/items` | `list_items` | staff | FinanceRead + StoreManage | KeysetQuery | halaman `StockRow` | — | — |
| POST | `/inventory/items` | `create_item` | staff | FinanceWrite | ItemRequest | `StockRow` | gateway | — |
| POST | `/inventory/items/{id}/adjust` | `adjust` | staff | FinanceWrite | AdjustRequest | `StockRow` | gateway | — |
| PATCH | `/inventory/items/{id}/price` | `set_price` | staff | FinanceWrite | PriceRequest | `StockRow` | gateway | — |

### A.3 DTO request

**`WarehouseRequest`** — dipakai `POST /inventory/warehouses`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `code` | `String` | ya | — |
| `name` | `String` | ya | — |

**`KeysetQuery`** — dipakai `GET /inventory/items`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`ItemRequest`** — dipakai `POST /inventory/items`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `warehouse_id` | `Uuid` | ya | — |
| `sku` | `String` | tidak | Left empty, the next code of the workspace is used. |
| `name` | `String` | ya | — |
| `unit` | `Option<String>` | tidak | — |
| `price_minor` | `i64` | tidak | — |

**`AdjustRequest`** — dipakai `POST /inventory/items/{id}/adjust`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `quantity_delta` | `i64` | ya | — |

**`PriceRequest`** — dipakai `PATCH /inventory/items/{id}/price`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `price_minor` | `i64` | ya | — |

### A.4 DTO response

- **`WarehouseRow`**: `id`, `code`, `name`
- **`StockRow`**: `id`, `sku`, `name`, `unit`, `warehouse_id`, `price_minor`, `quantity`, `item_id`

### A.5 Tabel dan kolom

**`mod_inventory_items`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `warehouse_id` | `UUID` | ya | — | — | `mod_inventory_warehouses` |
| `sku` | `VARCHAR(60)` | ya | — | — | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `unit` | `VARCHAR(20)` | ya | 'pcs' | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `price_minor` | `BIGINT` | ya | 0 | — | — |

Unik: `UNIQUE (scope_id, sku)`

**`mod_inventory_stock`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `item_id` | `UUID` | ya | — | — | `mod_inventory_items` |
| `quantity` | `BIGINT` | ya | 0 | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`mod_inventory_warehouses`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `code` | `VARCHAR(40)` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |

Unik: `UNIQUE (scope_id, code)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_inventory_items.warehouse_id` | `mod_inventory_warehouses` | `inventory` | tidak |
| `mod_inventory_stock.item_id` | `mod_inventory_items` | `inventory` | tidak |
| `mod_pos_sale_items.item_id` (modul `pos`) | `mod_inventory_items` | `inventory` | masuk |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `INVALID_PRICE` | — | Harga barang tidak boleh negatif. | PATCH /inventory/items/{id}/price; POST /inventory/items |
| `INVALID_QUANTITY` | — | Jumlah potong stok harus positif. | POST /inventory/items/{id}/adjust |
| `ITEM_INCOMPLETE` | — | Nama barang wajib diisi. | POST /inventory/items |
| `ITEM_NOT_FOUND` | — | Barang tidak ditemukan. | PATCH /inventory/items/{id}/price; POST /inventory/items/{id}/adjust |
| `NO_CHANGE` | — | Perubahan stok tidak boleh nol. | POST /inventory/items/{id}/adjust |
| `SKU_EXISTS` | — | SKU sudah ada. | POST /inventory/items |
| `WAREHOUSE_EXISTS` | — | Kode gudang sudah ada. | POST /inventory/warehouses |
| `WAREHOUSE_INCOMPLETE` | — | Kode dan nama gudang wajib diisi. | POST /inventory/warehouses |
| `WAREHOUSE_NOT_FOUND` | — | Gudang tidak ditemukan. | POST /inventory/items; POST /inventory/warehouses |

### A.8 Konfigurasi UI web generik

Judul: **Inventaris** — layar `/inventory/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `stok` | Saldo stok | `mod_inventory_stock` | ya |
| `barang` | Barang | `mod_inventory_items` | ya |
| `gudang` | Gudang | `mod_inventory_warehouses` | ya |

<!-- AUTO:END -->
