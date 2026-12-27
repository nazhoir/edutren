# Pembayaran Online — `payments`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `payments` |
| Nama tampil | Pembayaran Online |
| Tier / kategori | Plugin / Keuangan |
| Prefix API | `/api/v1/invoicing` |
| Crate | `mod-invoicing` |
| Skema data | `m_invoicing` (milik modul induk `invoicing`) |
| Menu | Plugin › Keuangan › Pembayaran Online |
| Prasyarat | `invoicing` |
| Status implementasi | Backend dan UI web generik tersedia. |

Modul ini adalah **facet**: tabel dan handler tetap di modul induk `invoicing` (skema `m_invoicing`), tetapi menu, izin pasang, dan langganan dipisah sebagai modul sendiri. Rute di bawah prefix induk ditolak `MODULE_NOT_ENABLED` bila facet ini tidak aktif, walaupun modul induk aktif (`edutren-shared/src/facets.rs`, `module_guard`, `authorize_table_module`). Migrasi `20261210000099_module_facets.sql` mengaktifkan facet otomatis untuk lembaga yang sudah memakai modul induk. Memasang modul induk ikut memasang facet-nya; menonaktifkan atau mencopot modul induk ikut menonaktifkan atau mencopot facet-nya.

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Menerima pembayaran tagihan lewat VA, QRIS, e-wallet, dan minimarket dengan Payment Gateway.

**Termasuk.** Daftar kanal pembayaran, pembuatan charge gateway untuk tagihan, riwayat charge.

**Tidak termasuk.** Pembuatan tagihan (`invoicing`), konfigurasi kunci gateway (pengaturan kapabilitas).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Kanal pembayaran | Kanal yang aktif untuk lembaga. | Ada |
| F-02 | Charge gateway | Membuat pembayaran online untuk satu tagihan. | Ada |
| F-03 | Riwayat charge | Daftar charge (baca saja). | Ada |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| mod_invoice_payment_charges | `mod_invoice_payment_charges` |  | `PENDING`, `PAID`, `EXPIRED`, `FAILED` |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/payments/gateway-charges` (Tagihan gateway) | daftar (baca saja) | `mod_invoice_payment_charges` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_gateway_charge | `POST /invoicing/{id}/gateway-charge` | — | — | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | payment channels handler | `FinanceRead` | `GET /invoicing/payment-channels` | Ada (API) |
| A-02 | create gateway charge | `FinanceWrite` | `POST /invoicing/{id}/gateway-charge` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `mod_invoice_payment_charges` | — | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Charge: `PENDING → PAID/EXPIRED/FAILED` (dari callback gateway).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Charge hanya untuk tagihan yang masih punya sisa dan tidak dibatalkan. | `INVOICE_NOT_PAYABLE`, `ALREADY_PAID`, `INVALID_CHARGE_AMOUNT` | Ada |
| R-02 | Kunci gateway tidak pernah tampil di UI. | kapabilitas `payments_gateway` | Ada |

## 12. Hak Akses

Izin yang dipakai: `FinanceRead`, `FinanceWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Memerlukan kapabilitas payment gateway yang dikonfigurasi admin. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Rekonsiliasi otomatis belum lengkap. | Charge kedaluwarsa perlu dicek manual. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `payments` |
| Nama manifest | Pembayaran Online |
| Tier | Plugin |
| Kategori | Keuangan (`Finance`) |
| Crate | `mod-invoicing` |
| Prefix API | `/api/v1/invoicing` |
| Prasyarat (informasi, tidak ditegakkan) | `invoicing` |
| Peran terkait | — |
| UI web generik `/modules/payments` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/finance/screens/BillingItemForm.svelte`, `frontend/apps/web/src/lib/modules/finance/screens/BillingItems.svelte` |
| Jumlah endpoint / tabel | 2 / 0 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/invoicing/payment-channels` | `payment_channels_handler` | staff | FinanceRead | — | `PaymentChannelsDto` | — | — |
| POST | `/invoicing/{id}/gateway-charge` | `create_gateway_charge` | staff | FinanceWrite | — | `ChargeRow` | gateway | — |

### A.3 DTO request

_Tidak ada endpoint dengan body/query terstruktur._

### A.4 DTO response

- **`PaymentChannelsDto`**: `channels`, `unavailable`
- **`ChargeRow`**: `id`, `invoice_id`, `provider`, `provider_ref`, `channel`, `amount_minor`, `status`, `instructions`?, `created_at`, `paid_at`?

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

_Tidak ada kode galat khusus._

### A.8 Konfigurasi UI web generik

Judul: **Pembayaran Online** — layar `/payments/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `tagihan-gateway` | Tagihan gateway | `mod_invoice_payment_charges` | ya |

<!-- AUTO:END -->
