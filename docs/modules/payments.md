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

**Tujuan.** Wali, peserta didik, dan pendaftar membayar dari rumah: lewat transfer ke rekening sekolah, dan lewat VA atau QRIS setelah payment gateway terhubung (K-126).

**Termasuk.** Rekening tujuan, bukti transfer dan pemeriksaannya, daftar kanal pembayaran, pembuatan charge gateway untuk tagihan, riwayat charge.

**Tidak termasuk.** Pembuatan tagihan (`invoicing`), konfigurasi kunci gateway (pengaturan kapabilitas).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Kanal pembayaran | Kanal yang aktif untuk lembaga. | Ada |
| F-04 | Rekening tujuan | Rekening bank atau nomor e-wallet sekolah, dengan petunjuk untuk wali. Lembaga tanpa rekening memakai rekening Yayasan. | Ada |
| F-05 | Bukti transfer | Wali atau peserta didik mengunggah bukti dari portal. Tagihan berkurang setelah bendahara menerimanya; bila ditolak, alasannya dikirim ke pengirim. | Ada |
| F-02 | Charge gateway | Membuat pembayaran online untuk satu tagihan. | Ada |
| F-03 | Riwayat charge | Daftar charge (baca saja). | Ada |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Rekening tujuan | `mod_payment_accounts` | Nomor unik per ruang kerja. | tampil atau disembunyikan |
| Bukti transfer | `mod_payment_confirmations` | Satu yang menunggu per tagihan. | `PENDING`, `APPROVED`, `REJECTED` |
| mod_invoice_payment_charges | `mod_invoice_payment_charges` |  | `PENDING`, `PAID`, `EXPIRED`, `FAILED` |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-02 | `/modules/payments/transfers` (Konfirmasi transfer) | daftar + dialog periksa | `mod_payment_confirmations` |
| H-03 | `/modules/payments/accounts` (Rekening tujuan) | daftar + form, keadaan gateway | `mod_payment_accounts` |
| H-04 | `/guardian/invoices`, `/student/invoices` (Bayar lewat transfer) | dialog portal | `mod_payment_confirmations` |
| H-01 | `/modules/payments/gateway-charges` (Tagihan gateway) | daftar (baca saja) | `mod_invoice_payment_charges` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-02 rekening | `POST`, `PATCH /invoicing/payment-accounts` | bank, nomor, atas nama, petunjuk, tampil | `ACCOUNT_EXISTS`, `INVALID_ACCOUNT_NUMBER` | Ada |
| FM-03 bukti transfer | `POST /portal/invoicing/{id}/transfers` | rekening, nominal, tanggal, pengirim, bukti, catatan | `TRANSFER_PROOF_REQUIRED`, `TRANSFER_PENDING` | Ada |
| FM-01 create_gateway_charge | `POST /invoicing/{id}/gateway-charge` | — | — | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | payment channels handler | `FinanceRead` | `GET /invoicing/payment-channels` | Ada (API) |
| A-03 | Periksa bukti transfer | `FinanceWrite` | `POST /invoicing/transfers/{id}/review` | Ada |
| A-04 | Lihat rekening | `FinanceRead`; portal untuk wali dan peserta didik | `GET /invoicing/payment-accounts`, `GET /invoicing/payment-accounts/usable`, `GET /portal/invoicing/payment-accounts` | Ada |
| A-05 | Tambah, ubah, hapus rekening | `FinanceWrite` | `POST /invoicing/payment-accounts`, `PATCH /invoicing/payment-accounts/{id}`, `DELETE /invoicing/payment-accounts/{id}` | Ada |
| A-06 | Lihat bukti transfer | `FinanceRead` | `GET /invoicing/transfers`, `GET /invoicing/transfers/{id}/proof` | Ada |
| A-02 | create gateway charge | `FinanceWrite` | `POST /invoicing/{id}/gateway-charge` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `mod_payment_accounts` | Ada | Ada | Ada | Ada (bila belum menerima pembayaran) |
| `mod_payment_confirmations` | Ada (portal) | Ada | lewat keputusan | Tidak boleh |
| `mod_invoice_payment_charges` | — | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Charge: `PENDING → PAID/EXPIRED/FAILED` (dari callback gateway).

Bukti transfer: `PENDING → APPROVED/REJECTED`. Bukti yang ditolak dapat dikirim ulang.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Charge hanya untuk tagihan yang masih punya sisa dan tidak dibatalkan. | `INVOICE_NOT_PAYABLE`, `ALREADY_PAID`, `INVALID_CHARGE_AMOUNT` | Ada |
| R-03 | Pembayaran `TRANSFER` selalu disertai bukti, juga di loket dan cicilan. | `TRANSFER_PROOF_REQUIRED` | Ada |
| R-04 | VA dan QRIS ditolak selama gateway belum terhubung. | `CHANNEL_UNAVAILABLE` | Ada |
| R-05 | Bukti yang sama dengan bukti lain diberi peringatan saat diperiksa. | `same_proof` | Ada |
| R-06 | Tagihan dengan bukti yang masih diperiksa tidak dapat dibatalkan. | `TRANSFER_PENDING` | Ada |
| R-02 | Kunci gateway tidak pernah tampil di UI. | kapabilitas `payments_gateway` | Ada |

## 12. Hak Akses

Izin yang dipakai: `FinanceRead`, `FinanceWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Rekening dan bukti transfer bekerja tanpa payment gateway. Bendahara (atau admin bila belum ada bendahara) dikabari saat bukti masuk, pengirim dikabari hasilnya. VA dan QRIS memerlukan kapabilitas payment gateway; penyedianya menunggu keputusan pemilik (K-10). Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Rekonsiliasi otomatis belum lengkap. | Charge kedaluwarsa perlu dicek manual. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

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
| Jumlah endpoint / tabel | 12 / 0 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/invoicing/payment-channels` | `payment_channels_handler` | staff | FinanceRead | — | `PaymentChannelsDto` | — | — |
| GET | `/invoicing/payment-accounts` | `list` | staff | FinanceRead | KeysetQuery | halaman `InvoiceRow` | — | — |
| POST | `/invoicing/payment-accounts` | `create` | staff | FinanceWrite | CreateRequest | `InvoiceRow` | domain + gateway | — |
| GET | `/invoicing/payment-accounts/usable` | `list_usable` | staff | FinanceRead | — | daftar `PayToAccount` | — | — |
| PATCH | `/invoicing/payment-accounts/{id}` | `update` | staff | FinanceWrite | AccountRequest | `AccountRow` | domain + gateway | — |
| DELETE | `/invoicing/payment-accounts/{id}` | `remove` | staff | FinanceWrite | path:Uuid | `AccountRow` | domain + gateway | — |
| GET | `/invoicing/transfers` | `list` | staff | FinanceRead | KeysetQuery | halaman `InvoiceRow` | — | — |
| GET | `/invoicing/transfers/{id}/proof` | `proof` | staff | FinanceRead | path:Uuid | `MediaLinkDto` | — | — |
| POST | `/invoicing/transfers/{id}/review` | `review` | staff | FinanceWrite | ReviewRequest | `TransferRow` | domain + gateway | — |
| POST | `/invoicing/{id}/gateway-charge` | `create_gateway_charge` | staff | FinanceWrite | — | `ChargeRow` | gateway | — |
| GET | `/portal/invoicing/payment-accounts` | `portal_accounts` | portal | terautentikasi (tanpa izin khusus) | — | daftar `PayToAccount` | — | — |
| POST | `/portal/invoicing/{id}/transfers` | `portal_submit` | portal | FinanceWrite + PortalSelf | TransferRequest | `InvoiceRow` | domain + gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /invoicing/payment-accounts`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateRequest`** — dipakai `POST /invoicing/payment-accounts`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `items` | `Vec<InvoiceItem>` | ya | — |
| `title` | `Option<String>` | tidak | What the family reads on the list, e.g. "SPP Januari 2027". |
| `due_on` | `Option<chrono::NaiveDate>` | tidak | 30 days from today when empty. |

**`AccountRequest`** — dipakai `PATCH /invoicing/payment-accounts/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `bank_name` | `Option<String>` | tidak | Required for a new account; left out of a change, they stay as they are. |
| `account_number` | `Option<String>` | tidak | — |
| `account_holder` | `Option<String>` | tidak | — |
| `note` | `Option<String>` | tidak | — |
| `is_active` | `Option<bool>` | tidak | Shown to families; on when left out. |

**`ReviewRequest`** — dipakai `POST /invoicing/transfers/{id}/review`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `decision` | `String` | ya | `APPROVED` or `REJECTED`. |
| `amount_minor` | `Option<i64>` | tidak | What really came in, when it differs from what the family typed. |
| `reason` | `Option<String>` | tidak | Told to the family; required for a rejection. |

**`TransferRequest`** — dipakai `POST /portal/invoicing/{id}/transfers`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `account_id` | `Uuid` | ya | — |
| `amount_minor` | `i64` | ya | — |
| `paid_on` | `NaiveDate` | ya | — |
| `sender_name` | `String` | ya | — |
| `proof_file_key` | `String` | ya | — |
| `note` | `Option<String>` | tidak | — |

### A.4 DTO response

- **`PaymentChannelsDto`**: `channels`, `unavailable`
- **`InvoiceRow`**: `id`, `scope_type`, `scope_id`, `invoice_number`, `student_id`, `total_minor`, `paid_minor`, `status`, `channel`?, `created_at`, `title`?, `due_on`?
- **`AccountRow`**: `id`, `bank_name`, `account_number`, `account_holder`, `note`?, `is_active`, `created_at`
- **`TransferRow`**: `id`, `invoice_id`, `invoice_number`, `invoice_title`?, `student_id`, `student_name`?, `account_label`, `amount_minor`, `paid_on`, `sender_name`, `note`?, `status`, `review_note`?, `reviewed_at`?, `payment_id`?, `created_at`, `open_minor`, `same_proof`
- **`ChargeRow`**: `id`, `invoice_id`, `provider`, `provider_ref`, `channel`, `amount_minor`, `status`, `instructions`?, `created_at`, `paid_at`?

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ACCOUNT_EXISTS` | — | Nomor rekening ini sudah ada di daftar. | PATCH /invoicing/payment-accounts/{id} |
| `ACCOUNT_IN_USE` | — | Rekening ini sudah menerima pembayaran. Ubah lalu matikan \ | DELETE /invoicing/payment-accounts/{id}; POST /portal/invoicing/{id}/transfers |
| `ACCOUNT_NOT_FOUND` | — | Rekening tidak ditemukan. | DELETE /invoicing/payment-accounts/{id}; PATCH /invoicing/payment-accounts/{id}; POST /portal/invoicing/{id}/transfers |
| `ALREADY_PAID` | — | Tagihan sudah lunas. | POST /invoicing/transfers/{id}/review |
| `EMPTY_INVOICE` | — | Tagihan harus punya item. | POST /invoicing/payment-accounts |
| `FILE_NOT_FOUND` | — | Berkas tidak ditemukan. | POST /portal/invoicing/{id}/transfers |
| `INVALID_ACCOUNT_NUMBER` | — | Nomor rekening harus 5 sampai 30 angka. | PATCH /invoicing/payment-accounts/{id} |
| `INVALID_CHANNEL` | — | Kanal harus CASH, TRANSFER, VA, QRIS, atau WALLET. | POST /invoicing/transfers/{id}/review |
| `INVALID_IDEMPOTENCY_KEY` | — | Idempotency-Key wajib 1-120 karakter. | POST /invoicing/transfers/{id}/review |
| `INVALID_INVOICE_ITEM` | — | Setiap item harus punya label dan jumlah positif. | POST /invoicing/payment-accounts |
| `INVALID_PAYMENT` | — | Jumlah pembayaran harus positif. | POST /invoicing/transfers/{id}/review; POST /portal/invoicing/{id}/transfers |
| `INVOICE_NOT_FOUND` | — | Tagihan tidak ditemukan. | POST /invoicing/payment-accounts; POST /invoicing/transfers/{id}/review; POST /portal/invoicing/{id}/transfers |
| `INVOICE_NOT_PAYABLE` | — | Tagihan yang dibatalkan atau dikreditkan tidak dapat dibayar. | POST /invoicing/transfers/{id}/review; POST /portal/invoicing/{id}/transfers |
| `REASON_REQUIRED` | — | Tulis alasannya agar wali tahu apa yang harus diperbaiki. | POST /invoicing/transfers/{id}/review |
| `RECEIPT_NOT_FOUND` | — | Kuitansi tidak ditemukan. | DELETE /invoicing/payment-accounts/{id}; POST /invoicing/payment-accounts; POST /portal/invoicing/{id}/transfers |
| `STUDENT_NOT_FOUND` | — | Siswa tidak ditemukan. | POST /invoicing/payment-accounts |
| `TRANSFER_PENDING` | — | Bukti transfer sebelumnya untuk tagihan ini masih diperiksa. Tunggu kabar dari bagian keuangan. | POST /portal/invoicing/{id}/transfers |
| `TRANSFER_PROOF_REQUIRED` | — | Unggah bukti transfernya dulu. | POST /portal/invoicing/{id}/transfers |
| `TRANSFER_REVIEWED` | — | Bukti transfer ini sudah diperiksa. | POST /invoicing/transfers/{id}/review |

### A.8 Konfigurasi UI web generik

Judul: **Pembayaran Online** — layar `/payments/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `konfirmasi` | Konfirmasi transfer | `mod_payment_confirmations` | ya |
| `rekening` | Rekening tujuan | `mod_payment_accounts` | ya |
| `tagihan-gateway` | Tagihan gateway | `mod_invoice_payment_charges` | ya |

<!-- AUTO:END -->
