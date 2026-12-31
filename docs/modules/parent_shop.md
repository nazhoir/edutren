# Toko Online Wali — `parent_shop`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `parent_shop` |
| Nama tampil | Toko Online Wali |
| Tier / kategori | Plugin / Operasional |
| Prefix API | `/api/v1/parent_shop`, `/api/v1/portal/parent_shop` |
| Crate | `mod-services` |
| Skema data | `m_parent_shop` |
| Menu | Plugin › Operasional › Toko Online Wali |
| Prasyarat | — |
| Status implementasi | Backend dan UI web generik tersedia. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Wali memesan kebutuhan santri dari katalog, lalu koperasi menyiapkan dan menyerahkan.

**Termasuk.** Produk, pesanan staf dan portal wali, rincian pesanan, status pesanan.

**Tidak termasuk.** Kasir langsung (`pos`), pembayaran online (`payments`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Katalog | Produk, harga, stok. | Ada |
| F-02 | Pesanan wali | Wali memesan untuk anaknya dari portal. | Ada |
| F-03 | Pesanan staf | Petugas mencatat pesanan. | Ada |
| F-05 | Kabar pesanan | Wali diberi tahu saat pesanan siap diambil atau dibatalkan. | Ada |
| F-06 | Pembayaran | Dicatat saat barang diserahkan: tunai, transfer, atau QRIS. | Ada |
| F-07 | Batal oleh wali | Selama belum disiapkan; stok kembali. | Ada |
| F-04 | Status pesanan | Disiapkan, diserahkan, dibatalkan (stok kembali). | Ada |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Rincian pesanan | `shp_order_items` | Rincian pesanan | — |
| Pesanan wali | `shp_orders` | Pesanan wali | `PENDING`, `READY`, `DELIVERED`, `CANCELLED` |
| Produk yang bisa dipesan wali | `shp_products` | Produk yang bisa dipesan wali | `ACTIVE`, `INACTIVE` |

Relasi: `shp_order_items.order_id` → `shp_orders`; `shp_order_items.product_id` → `shp_products`; `shp_orders.buyer_person_id` → `core_persons`. Rujukan ke modul lain memakai kolom rujukan tanpa FK lintas modul.

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/parent_shop/orders` (Pesanan) | daftar + form | `shp_orders` |
| H-02 | `/modules/parent_shop/products` (Produk) | daftar + form | `shp_products` |
| H-03 | `/modules/parent_shop/order-items` (Rincian pesanan) | daftar (baca saja) | `shp_order_items` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_shop_product | `POST /parent_shop/products` | `name` (wajib), `price_minor` (wajib), `stock`, `description` | `INVALID_PRODUCT`, `ROW_NOT_FOUND` | Ada (API) |
| FM-02 create_shop_order | `POST /parent_shop/orders` | `buyer_name` (wajib), `buyer_person_id`, `recipient_name`, `note`, `items` (wajib) | `ORDER_ITEMS_REQUIRED`, `INVALID_QTY`, `PRODUCT_NOT_FOUND`, `PRODUCT_INACTIVE`, `OUT_OF_STOCK`, `ROW_NOT_FOUND` | Ada (API) |
| FM-03 set_shop_order_status | `POST /parent_shop/orders/{id}/status` | `status` (wajib) | `ORDER_NOT_FOUND`, `INVALID_ORDER_TRANSITION`, `INVALID_STATUS`, `ROW_NOT_FOUND` | Ada (API) |
| FM-04 portal_create_shop_order | `POST /portal/parent_shop/orders` | `recipient_name`, `note`, `items` (wajib) | `ORDER_ITEMS_REQUIRED`, `INVALID_QTY`, `PRODUCT_NOT_FOUND`, `PRODUCT_INACTIVE`, `OUT_OF_STOCK`, `ROW_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list shop products | `StoreManage` + `StoreSell` | `GET /parent_shop/products` | Ada (API) |
| A-02 | create shop product | `StoreManage` | `POST /parent_shop/products` | Ada (API) |
| A-03 | list shop orders | `StoreManage` + `StoreSell` | `GET /parent_shop/orders` | Ada (API) |
| A-04 | create shop order | `StoreSell` | `POST /parent_shop/orders` | Ada (API) |
| A-05 | set shop order status | `StoreSell` | `POST /parent_shop/orders/{id}/status` | Ada (API) |
| A-06 | list shop order items | `StoreManage` + `StoreSell` | `GET /parent_shop/order-items` | Ada (API) |
| A-07 | portal shop products | terautentikasi (portal, data milik sendiri) | `GET /portal/parent_shop/products` | Ada (API) |
| A-08 | portal shop orders | terautentikasi (portal, data milik sendiri) | `GET /portal/parent_shop/orders` | Ada (API) |
| A-09 | portal create shop order | `PortalSelf` | `POST /portal/parent_shop/orders` | Ada (API) |
| A-10 | batalkan pesanan sendiri | `PortalSelf` | `POST /portal/parent_shop/orders/{id}/cancel` | Ada; ditolak bila pesanan sudah siap diambil, stok dikembalikan |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `shp_order_items` | Ada | Ada | — | Belum (arsip lewat status) |
| `shp_orders` | Ada | Ada | — | Belum (arsip lewat status) |
| `shp_products` | Ada | Ada | status/aksi | Belum (arsip lewat status) |

## 10. Alur Status

Pesanan: PENDING → READY → DELIVERED; PENDING/READY → CANCELLED.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Harga diambil dari katalog, bukan dari klien. | handler `place_order` | Ada |
| R-02 | Stok tidak boleh minus. | `OUT_OF_STOCK` | Ada |
| R-03 | Perpindahan status mengikuti alur. | `INVALID_ORDER_TRANSITION` | Ada |

## 12. Hak Akses

Izin yang dipakai: `PortalSelf`, `StoreManage`, `StoreSell`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.
 Rute portal hanya mengembalikan data milik pengguna atau anak walinya.

## 13. Integrasi, Audit, dan Notifikasi

Pembayaran dicatat pada pesanan (`payment_method`, `paid_at`). Notifikasi wali: `parent_shop.order.updated`. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Pembayaran belum lewat dompet atau tagihan. | Pesanan dibayar di koperasi. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `parent_shop` |
| Nama manifest | Toko Online Wali |
| Tier | Plugin |
| Kategori | Operasional (`Operations`) |
| Crate | `mod-services` |
| Prefix API | `/api/v1/parent_shop`, `/api/v1/portal/parent_shop` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/parent_shop` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/services/shop/GuardianShop.svelte` |
| Jumlah endpoint / tabel | 10 / 3 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/parent_shop/products` | `list_shop_products` | staff | StoreManage + StoreSell | ListQuery | halaman `Value` | — | — |
| POST | `/parent_shop/products` | `create_shop_product` | staff | StoreManage | ProductRequest | `Value` | gateway | — |
| GET | `/parent_shop/orders` | `list_shop_orders` | staff | StoreManage + StoreSell | ListQuery | halaman `Value` | — | — |
| POST | `/parent_shop/orders` | `create_shop_order` | staff | StoreSell | OrderRequest | `Value` | gateway | — |
| POST | `/parent_shop/orders/{id}/status` | `set_shop_order_status` | staff | StoreSell | OrderStatusRequest | `Value` | gateway | — |
| GET | `/parent_shop/order-items` | `list_shop_order_items` | staff | StoreManage + StoreSell | ListQuery | halaman `Value` | — | — |
| GET | `/portal/parent_shop/products` | `portal_shop_products` | portal | terautentikasi (tanpa izin khusus) | — | Response | — | — |
| GET | `/portal/parent_shop/orders` | `portal_shop_orders` | portal | terautentikasi (tanpa izin khusus) | — | Response | — | — |
| POST | `/portal/parent_shop/orders` | `portal_create_shop_order` | portal | PortalSelf | PortalOrderRequest | `Value` | gateway | — |
| POST | `/portal/parent_shop/orders/{id}/cancel` | `portal_cancel_shop_order` | portal | PortalSelf | path:Uuid | `Value` | gateway | — |

### A.3 DTO request

**`ListQuery`** — dipakai `GET /parent_shop/products`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |
| `q` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `parent_id` | `Option<Uuid>` | tidak | — |

**`ProductRequest`** — dipakai `POST /parent_shop/products`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `price_minor` | `i64` | ya | — |
| `stock` | `Option<i32>` | tidak | — |
| `description` | `Option<String>` | tidak | — |

**`OrderRequest`** — dipakai `POST /parent_shop/orders`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `buyer_name` | `String` | ya | — |
| `buyer_person_id` | `Option<Uuid>` | tidak | — |
| `recipient_name` | `Option<String>` | tidak | — |
| `note` | `Option<String>` | tidak | — |
| `items` | `Vec<OrderItemRequest>` | ya | — |

**`OrderStatusRequest`** — dipakai `POST /parent_shop/orders/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |
| `payment_method` | `Option<String>` | tidak | Required when the order is handed over. |

**`PortalOrderRequest`** — dipakai `POST /portal/parent_shop/orders`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `recipient_name` | `Option<String>` | tidak | — |
| `note` | `Option<String>` | tidak | — |
| `items` | `Vec<OrderItemRequest>` | ya | — |

### A.4 DTO response

_Tidak ada DTO response terstruktur._

### A.5 Tabel dan kolom

**`shp_order_items`** — migrasi `20261210000105_module_parent_shop.sql`; RLS: ya; Rincian pesanan.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `order_id` | `UUID` | ya | — | — | `shp_orders` |
| `product_id` | `UUID` | ya | — | — | `shp_products` |
| `qty` | `INTEGER` | ya | — | — | — |
| `price_minor` | `BIGINT` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`shp_orders`** — migrasi `20261210000105_module_parent_shop.sql`; RLS: ya; Pesanan wali.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `order_no` | `VARCHAR(40)` | ya | — | — | — |
| `buyer_person_id` | `UUID` | tidak | — | — | `core_persons` |
| `buyer_name` | `VARCHAR(160)` | ya | — | — | — |
| `recipient_name` | `VARCHAR(160)` | tidak | — | — | — |
| `total_minor` | `BIGINT` | ya | 0 | — | — |
| `note` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'PENDING' | `PENDING`, `READY`, `DELIVERED`, `CANCELLED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `payment_method` | `VARCHAR(16)` | tidak | — | — | — |
| `paid_at` | `TIMESTAMPTZ` | tidak | — | — | — |

Unik: `UNIQUE (scope_type, scope_id, order_no)`

**`shp_products`** — migrasi `20261210000105_module_parent_shop.sql`; RLS: ya; Produk yang bisa dipesan wali.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `description` | `TEXT` | tidak | — | — | — |
| `price_minor` | `BIGINT` | ya | — | — | — |
| `stock` | `INTEGER` | ya | 0 | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `shp_order_items.order_id` | `shp_orders` | `parent_shop` | tidak |
| `shp_order_items.product_id` | `shp_products` | `parent_shop` | tidak |
| `shp_orders.buyer_person_id` | `core_persons` | `core` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `INVALID_ORDER_TRANSITION` | — | Status pesanan ini tidak bisa diubah ke pilihan itu. Muat ulang lalu coba lagi. | POST /parent_shop/orders/{id}/status; POST /portal/parent_shop/orders/{id}/cancel |
| `INVALID_PRODUCT` | — | Harga dan stok tidak boleh negatif. | POST /parent_shop/products |
| `INVALID_QTY` | — | Jumlah barang harus lebih dari nol. | POST /parent_shop/orders; POST /portal/parent_shop/orders |
| `INVALID_STATUS` | — | Status tidak dikenal. Pilihan: {}. | POST /parent_shop/orders/{id}/status; POST /portal/parent_shop/orders/{id}/cancel |
| `ORDER_ALREADY_READY` | — | Pesanan sudah disiapkan. Hubungi koperasi untuk membatalkannya. | POST /portal/parent_shop/orders/{id}/cancel |
| `ORDER_ITEMS_REQUIRED` | — | Pesanan harus berisi 1 sampai 50 barang. | POST /parent_shop/orders; POST /portal/parent_shop/orders |
| `ORDER_NOT_FOUND` | — | Pesanan tidak ditemukan. | POST /parent_shop/orders/{id}/status; POST /portal/parent_shop/orders/{id}/cancel |
| `OUT_OF_STOCK` | — | Stok {name} tinggal {stock}. | POST /parent_shop/orders; POST /portal/parent_shop/orders |
| `PAYMENT_METHOD_REQUIRED` | — | Pilih cara wali membayar pesanan ini. | POST /parent_shop/orders/{id}/status |
| `PRODUCT_INACTIVE` | — | {name} sedang tidak dijual. | POST /parent_shop/orders; POST /portal/parent_shop/orders |
| `PRODUCT_NOT_FOUND` | — | Produk tidak ditemukan. | POST /parent_shop/orders; POST /portal/parent_shop/orders |
| `ROW_NOT_FOUND` | — | Data tidak ditemukan. | POST /parent_shop/orders; POST /parent_shop/orders/{id}/status; POST /parent_shop/products; POST /portal/parent_shop/orders; POST /portal/parent_shop/orders/{id}/cancel |

### A.8 Konfigurasi UI web generik

Judul: **Toko Online Wali** — layar `/parent_shop/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `pesanan` | Pesanan | `shp_orders` | ya |
| `produk` | Produk | `shp_products` | ya |
| `rincian-pesanan` | Rincian pesanan | `shp_order_items` | tidak (tab anak/tautan) |

<!-- AUTO:END -->
