# Aset & Pemeliharaan — `assets`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `assets` |
| Nama tampil | Aset & Pemeliharaan |
| Tier / kategori | Plugin / Operasional |
| Prefix API | `/api/v1/assets` |
| Crate | `mod-assets` |
| Rute web | `/modules/assets`, `/modules/assets/{id}` (target), `/modules/assets/tickets`, `/modules/assets/loans` (view ada; status target) |
| Menu | Plugin › Operasional › Aset & Pemeliharaan |
| Status implementasi | Backend: aset, penyusutan garis lurus (hitung), tiket kerusakan (buat), peminjaman + pengembalian. UI web: generik (tambah aset, aksi Tiket & Pinjam). Mobile: — |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Inventaris aset tetap (sarana-prasarana) berlabel QR, penyusutan, tiket kerusakan dan
perawatan, serta peminjaman aset/ruang.

**Termasuk.** Daftar aset, kategori & lokasi, nilai perolehan dan penyusutan, label QR, tiket
kerusakan sampai selesai, peminjaman/pengembalian, penghapusan (disposal) aset.

**Tidak termasuk.** Persediaan habis pakai (`inventory`), jurnal penyusutan (`accounting`, target).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Register aset | Kode unik, nama, nilai perolehan (sen), umur manfaat (bulan), tanggal perolehan. | Ada | FR-OPS-03 |
| F-02 | Penyusutan garis lurus | Penyusutan bulanan = nilai ÷ umur; nilai buku tidak negatif. | Ada (hitung per aset) | — |
| F-03 | Tiket kerusakan | Laporan kerusakan dengan catatan; status OPEN → IN_PROGRESS → CLOSED. | Sebagian (buat saja; ubah status Belum) | — |
| F-04 | Peminjaman | Pinjam aset (peminjam, tenggat), kembalikan; aset DISPOSED tidak dapat dipinjam. | Ada | — |
| F-05 | Label QR | Cetak label QR per aset; pindai membuka detail/laporan kerusakan. | Belum | — |
| F-06 | Kategori & lokasi | Kategori aset, ruang/gedung, penanggung jawab. | Belum | — |
| F-07 | Penghapusan aset | Disposal dengan alasan + persetujuan. | Belum (status `DISPOSED` ada, endpoint tidak) | — |
| F-08 | Peminjaman ruang | Kalender pemesanan ruang tanpa bentrok. | Belum | 00 REFERENCE/03 |
| F-09 | Peminjam terhubung orang | Peminjam dipilih lewat NIK/nama, bukan teks bebas. | Belum | §11 standar |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Aset | `mod_assets` | unik `(scope_id, asset_code)` | `IN_USE`, `DAMAGED`, `DISPOSED` |
| Tiket kerusakan | `mod_asset_tickets` | — | `OPEN`, `IN_PROGRESS`, `CLOSED` |
| Peminjaman | `mod_asset_loans` | — | dipinjam / dikembalikan (`returned_at`) |
| Penyusutan | `mod_asset_depreciations` | — | baris per periode pembukuan |

Relasi: `mod_asset_tickets.asset_id`, `mod_asset_loans.asset_id`, dan
`mod_asset_depreciations.asset_id` → `mod_assets`. Target: peminjam →
`core_persons`, lokasi → tabel ruang.

```mermaid
erDiagram
    mod_assets ||--o{ mod_asset_tickets : tiket
    mod_assets ||--o{ mod_asset_loans : peminjaman
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/assets` | list + kartu (nilai perolehan, nilai buku, aset rusak) | `FinanceRead` | Sebagian |
| H-02 | `/modules/assets/{id}` | detail (Ringkasan, Penyusutan, Tiket, Peminjaman, Riwayat) | `FinanceRead` | Belum |
| H-03 | `/modules/assets/tickets` | list (kanban OPEN/IN_PROGRESS/CLOSED) | `FinanceRead` | Belum |
| H-04 | `/modules/assets/loans` | list (aktif, terlambat, selesai) | `FinanceRead` | Belum |
| H-05 | `/a/{asset_code}` (target, belum ada di kode) | custom (hasil pindai QR: info + Laporkan kerusakan) | login | Belum |

**H-01:** cari kode/nama; filter status, kategori, lokasi; kolom Kode, Nama, Nilai perolehan (Rp),
Nilai buku (Rp), Status, Tanggal perolehan; aksi baris **Laporkan kerusakan**, **Pinjamkan**, **Lihat**;
massal: cetak label QR, ekspor. Kondisi kode: kolom kode, nama, nilai (sen), status; aksi Tiket dan Pinjam.

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Tambah aset | `POST /assets` | Kode (`asset_code`; ya), Nama (ya), Nilai perolehan (`purchase_minor`, `MoneyInput`; ya), Umur manfaat bulan (`useful_life_months`; ya), Tanggal perolehan (`acquired_at`, tanggal; ya), Kategori/lokasi (target) | `ASSET_INCOMPLETE`, `INVALID_DATE`, `ASSET_CODE_EXISTS` | Ada |
| FM-02 Laporkan kerusakan | `POST /assets/{id}/tickets` | Catatan (`note`, area teks; ya), Foto (target) | `NOTE_REQUIRED` | Ada |
| FM-03 Pinjamkan | `POST /assets/{id}/loans` | Peminjam (`borrower`; ya; target picker orang), Tenggat (`due_at`, tanggal; ya) | `BORROWER_REQUIRED`, `INVALID_DATE`, `ASSET_DISPOSED` | Ada (peminjam teks) |
| FM-04 Proses tiket | `POST /assets/tickets/{id}/status` | Status (`OPEN`, `IN_PROGRESS`, `CLOSED`) | `ASSET_TICKET_NOT_FOUND`, `ASSET_DISPOSED` | Ada |
| FM-05 Hapuskan aset | `POST /assets/{id}/dispose` | Alasan (`reason`; ya) | `ASSET_ON_LOAN`, `ASSET_DISPOSED` | Ada |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Konfirmasi | Endpoint | Status |
|---|---|---|---|---|---|
| A-01 | Lihat daftar aset | `FinanceRead` | — | `GET /assets` | Ada (tanpa izin baca khusus) |
| A-02 | Tambah aset | `FinanceWrite` | — | `POST /assets` | Ada |
| A-03 | Lihat penyusutan | `FinanceRead` | — | `GET /assets/{id}/depreciation` | Ada (API) |
| A-04 | Laporkan kerusakan | `FinanceWrite` (target: semua staf) | — | `POST /assets/{id}/tickets` | Ada |
| A-05 | Pinjamkan | `FinanceWrite` | — | `POST /assets/{id}/loans` | Ada |
| A-06 | Kembalikan | `FinanceWrite` | ya | `POST /assets/loans/{id}/return` | Ada (API) |
| A-07 | Ubah aset | `FinanceWrite` | — | target `PATCH /assets/{id}` | Belum |
| A-08 | Proses tiket (kerjakan/selesai) | `FinanceWrite` atau `AssetManage` | — | `POST /assets/tickets/{id}/status` | Ada; aset kembali siap pakai setelah tiket terakhirnya selesai |
| A-09 | Hapuskan aset (disposal) | `FinanceWrite` atau `AssetManage` | ya: alasan wajib | `POST /assets/{id}/dispose` | Ada; ditolak selama aset dipinjam |
| A-10 | Cetak label QR | `FinanceRead` | — | target, belum ada di kode: `GET /assets/{id}/label` | Belum |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Impor aset | CSV kode, nama, nilai, umur, tanggal, kategori, lokasi; kunci kode aset. | Belum |
| B-02 | Cetak label QR massal | PDF lembar label (pilihan ukuran). | Belum |
| B-03 | Ekspor & laporan penyusutan | Nilai perolehan, akumulasi, nilai buku per tanggal. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Aset | Ada `POST /assets` | Ada `GET /assets` | Belum (penyusutan Ada) | Belum | Hapus fisik **Tidak boleh**; disposal Belum |
| Tiket | Ada `POST /assets/{id}/tickets` | Belum | Belum | Belum | Tidak boleh (tutup) |
| Peminjaman | Ada `POST /assets/{id}/loans` | Belum | Belum | kembali `POST /assets/loans/{id}/return` | Tidak boleh |

## 10. Alur Status

Aset: `IN_USE → DAMAGED` (tiket dibuka, target otomatis) `→ IN_USE` (tiket ditutup) `→ DISPOSED`
(final). Tiket: `OPEN → IN_PROGRESS → CLOSED`. Peminjaman: dipinjam → dikembalikan; terlambat bila
lewat `due_at` (tampilan).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Data aset lengkap; kode unik. | `ASSET_INCOMPLETE`, `ASSET_CODE_EXISTS` | Ada |
| R-02 | Nilai buku = nilai − penyusutan bulanan × bulan berjalan, minimal 0. | `book_value` | Ada |
| R-03 | Aset DISPOSED tidak dapat dipinjam. | `ASSET_DISPOSED` | Ada |
| R-04 | Aset sedang dipinjam tidak dapat dipinjam lagi. | target `ASSET_ON_LOAN` | Belum |
| R-05 | Tiket wajib catatan. | `NOTE_REQUIRED` | Ada |

## 12. Hak Akses

Lihat: `FinanceRead` (target; kode hanya login). Tulis: `FinanceWrite` (ADMIN, peran keuangan).
Target: laporan kerusakan oleh semua staf (`SelfService`), penanganan oleh sarpras.

## 13. Integrasi, Audit, dan Notifikasi

- **Accounting (target):** jurnal perolehan dan penyusutan bulanan.
- **Audit:** gateway. **Notifikasi (target):** sarpras — tiket baru; peminjam — tenggat.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Tiket tidak dapat diproses/ditutup; aset tidak otomatis DAMAGED. | Siklus perawatan tidak tercatat. | P1 | — |
| G-02 | Detail, ubah, disposal, label QR belum ada. | Inventaris tidak dapat dikelola penuh. | P1 | T-110 |
| G-03 | Peminjam teks bebas; tidak ada cegah pinjam ganda. | Data peminjaman tidak andal. | P2 | — |
| G-04 | `GET` tanpa izin baca khusus. | — | P2 | §10 standar |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `assets` |
| Nama manifest | Aset & Pemeliharaan |
| Tier | Plugin |
| Kategori | Operasional (`Operations`) |
| Crate | `mod-assets` |
| Prefix API | `/api/v1/assets` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | `FACILITY` (Staf Sarana Prasarana) |
| UI web generik `/modules/assets` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/app/panels/SmartDetailPanel.svelte` |
| Jumlah endpoint / tabel | 8 / 4 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/assets` | `list` | staff | AssetManage + FinanceRead | KeysetQuery | halaman `AssetRow` | — | — |
| POST | `/assets` | `create_asset` | staff | AssetManage atau FinanceWrite | CreateRequest | `AssetRow` | domain + gateway | — |
| GET | `/assets/{id}/depreciation` | `depreciation` | staff | AssetManage + FinanceRead | path:Uuid | `Value` | — | — |
| POST | `/assets/{id}/tickets` | `create_ticket` | staff | AssetManage atau FinanceWrite | TicketRequest | `Value` | domain + gateway | — |
| POST | `/assets/{id}/loans` | `create_loan` | staff | AssetManage atau FinanceWrite | LoanRequest | `Value` | domain + gateway | — |
| POST | `/assets/{id}/dispose` | `dispose_asset` | staff | AssetManage atau FinanceWrite | DisposeRequest | `Value` | domain + gateway | — |
| POST | `/assets/tickets/{id}/status` | `set_ticket_status` | staff | AssetManage atau FinanceWrite | TicketStatusRequest | `Value` | domain + gateway | — |
| POST | `/assets/loans/{id}/return` | `return_loan` | staff | AssetManage atau FinanceWrite | path:Uuid | `Value` | domain + gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /assets`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateRequest`** — dipakai `POST /assets`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `asset_code` | `String` | tidak | Left empty, the next code of the workspace is used. |
| `name` | `String` | ya | — |
| `purchase_minor` | `i64` | ya | — |
| `useful_life_months` | `i32` | ya | — |
| `acquired_at` | `String` | ya | — |

**`TicketRequest`** — dipakai `POST /assets/{id}/tickets`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `note` | `String` | ya | — |

**`LoanRequest`** — dipakai `POST /assets/{id}/loans`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `borrower` | `String` | ya | — |
| `due_at` | `String` | ya | — |

**`DisposeRequest`** — dipakai `POST /assets/{id}/dispose`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `reason` | `String` | ya | — |

**`TicketStatusRequest`** — dipakai `POST /assets/tickets/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

### A.4 DTO response

- **`AssetRow`**: `id`, `asset_code`, `name`, `purchase_minor`, `useful_life_months`, `acquired_at`, `status`

### A.5 Tabel dan kolom

**`mod_asset_depreciations`** — migrasi `20261210000053_asset_depreciations.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `asset_id` | `UUID` | ya | — | — | `mod_assets` |
| `period` | `DATE` | ya | — | — | — |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (asset_id, period)`

**`mod_asset_loans`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `asset_id` | `UUID` | ya | — | — | `mod_assets` |
| `borrower` | `VARCHAR(160)` | ya | — | — | — |
| `due_at` | `DATE` | ya | — | — | — |
| `returned_at` | `DATE` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `status` | `VARCHAR(16)` | ya | 'LOANED' | — | — |

**`mod_asset_tickets`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `asset_id` | `UUID` | ya | — | — | `mod_assets` |
| `note` | `TEXT` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'OPEN' | `OPEN`, `IN_PROGRESS`, `CLOSED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`mod_assets`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `asset_code` | `VARCHAR(60)` | ya | — | — | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `purchase_minor` | `BIGINT` | ya | — | — | — |
| `useful_life_months` | `INTEGER` | ya | — | — | — |
| `acquired_at` | `DATE` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'IN_USE' | `IN_USE`, `DAMAGED`, `DISPOSED` | — |

Unik: `UNIQUE (scope_id, asset_code)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_asset_depreciations.asset_id` | `mod_assets` | `assets` | tidak |
| `mod_asset_loans.asset_id` | `mod_assets` | `assets` | tidak |
| `mod_asset_tickets.asset_id` | `mod_assets` | `assets` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ASSET_CODE_EXISTS` | — | Kode aset sudah ada. | POST /assets |
| `ASSET_DAMAGED` | — | Aset ini masih rusak. Tutup tiket kerusakannya sebelum dipinjamkan. | POST /assets/{id}/loans |
| `ASSET_DISPOSED` | — | Aset ini sudah dihapuskan dari daftar. | POST /assets/tickets/{id}/status; POST /assets/{id}/dispose; POST /assets/{id}/loans; POST /assets/{id}/tickets |
| `ASSET_INCOMPLETE` | — | Nama, nilai, dan umur pakai aset wajib valid. | POST /assets |
| `ASSET_LOAN_DUE_PAST` | — | Jatuh tempo kembali tidak boleh sebelum hari ini. | POST /assets/{id}/loans |
| `ASSET_NOT_FOUND` | — | Aset tidak ditemukan. | GET /assets/{id}/depreciation; POST /assets; POST /assets/tickets/{id}/status; POST /assets/{id}/dispose; POST /assets/{id}/loans; POST /assets/{id}/tickets |
| `ASSET_ON_LOAN` | — | Aset ini masih dipinjam {holder}. Catat pengembaliannya dulu. | POST /assets/{id}/dispose; POST /assets/{id}/loans |
| `ASSET_TICKET_NOT_FOUND` | — | Tiket tidak ditemukan. | POST /assets/tickets/{id}/status |
| `INVALID_DATE` | — | Tanggal harus YYYY-MM-DD. | POST /assets; POST /assets/{id}/loans |
| `LOAN_NOT_FOUND` | — | Peminjaman tidak ditemukan atau sudah dikembalikan. | POST /assets/loans/{id}/return |

### A.8 Konfigurasi UI web generik

Judul: **Aset & Pemeliharaan** — layar `/assets/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `aset` | Daftar aset | `mod_assets` | ya |
| `tiket` | Tiket pemeliharaan | `mod_asset_tickets` | ya |
| `peminjaman` | Peminjaman aset | `mod_asset_loans` | ya |

<!-- AUTO:END -->
