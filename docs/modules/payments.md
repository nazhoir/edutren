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

**Tujuan.** Wali, peserta didik, dan pendaftar membayar dari rumah: lewat transfer ke rekening sekolah (K-126), atau online lewat Midtrans, Xendit, dan DOKU milik sekolah (K-127).

**Termasuk.** Rekening tujuan, bukti transfer dan pemeriksaannya, koneksi penyedia, pilihan kanal online, halaman pembayaran per tagihan, dan riwayatnya.

**Tidak termasuk.** Pembuatan tagihan (`invoicing`), pengembalian uang dan biaya layanan (di dashboard penyedia).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Kanal loket | Cara bayar yang dicatat petugas: tunai, transfer, dan dompet bila modulnya aktif. | Ada |
| F-04 | Rekening tujuan | Rekening bank atau nomor e-wallet sekolah, dengan petunjuk untuk wali. Lembaga tanpa rekening memakai rekening Yayasan. | Ada |
| F-05 | Bukti transfer | Wali atau peserta didik mengunggah bukti dari portal. Tagihan berkurang setelah bendahara menerimanya; bila ditolak, alasannya dikirim ke pengirim. | Ada |
| F-06 | Koneksi penyedia | Midtrans, Xendit, dan DOKU; boleh ketiganya. Kunci dicoba dulu, lalu disegel. Lembaga tanpa koneksi memakai milik Yayasan. | Ada |
| F-07 | Pilihan kanal online | Setiap kanal dinyalakan sendiri dan diberi penyedia. | Ada |
| F-02 | Pembayaran online | Halaman pembayaran untuk satu tagihan, dari portal atau sebagai tautan dari bendahara. Berlaku 24 jam; boleh dicicil. | Ada |
| F-03 | Riwayat pembayaran online | Daftar dengan aksi Periksa status. | Ada |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Rekening tujuan | `mod_payment_accounts` | Nomor unik per ruang kerja. | tampil atau disembunyikan |
| Bukti transfer | `mod_payment_confirmations` | Satu yang menunggu per tagihan. | `PENDING`, `APPROVED`, `REJECTED` |
| Koneksi penyedia | `mod_payment_gateways` | Satu per penyedia per ruang kerja. Kunci tersegel, tidak bisa dibaca lewat jalur generik, tidak ikut arsip. | `ACTIVE`, `ERROR` |
| Kanal online | `mod_payment_channels` | Barisnya ada berarti kanalnya menyala. | — |
| Pembayaran online | `mod_invoice_payment_charges` | Satu halaman pembayaran di penyedia. | `PENDING`, `PAID`, `EXPIRED`, `FAILED`, `UNAPPLIED` |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-02 | `/modules/payments/transfers` (Konfirmasi transfer) | daftar + dialog periksa | `mod_payment_confirmations` |
| H-03 | `/modules/payments/accounts` (Rekening tujuan) | daftar + form, keadaan pembayaran online | `mod_payment_accounts` |
| H-04 | `/guardian/invoices`, `/student/invoices` (Bayar lewat transfer) | dialog portal | `mod_payment_confirmations` |
| H-05 | `/modules/payments/gateway` (Payment gateway) | kartu per penyedia + pilihan kanal | `mod_payment_gateways`, `mod_payment_channels` |
| H-01 | `/modules/payments/online-payments` (Pembayaran online) | daftar + periksa status | `mod_invoice_payment_charges` |
| H-06 | `/guardian/invoices`, `/student/invoices` (Bayar online) | dialog portal | `mod_invoice_payment_charges` |
| H-07 | `/modules/invoicing/invoices` (Buat tautan bayar online) | dialog | `mod_invoice_payment_charges` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-02 rekening | `POST`, `PATCH /invoicing/payment-accounts` | bank, nomor, atas nama, petunjuk, tampil | `ACCOUNT_EXISTS`, `INVALID_ACCOUNT_NUMBER` | Ada |
| FM-03 bukti transfer | `POST /portal/invoicing/{id}/transfers` | rekening, nominal, tanggal, pengirim, bukti, catatan | `TRANSFER_PROOF_REQUIRED`, `TRANSFER_PENDING` | Ada |
| FM-04 koneksi | `PUT /invoicing/gateways/{provider}` | uji coba atau sungguhan; Server Key (Midtrans); Secret Key dan Webhook Verification Token (Xendit); Client ID dan Secret Key (DOKU) | `KEY_REQUIRED`, `KEY_INVALID`, `GATEWAY_KEY_REFUSED`, `GATEWAY_UNREACHABLE`, `GATEWAY_PAYMENTS_OPEN` | Ada |
| FM-05 kanal | `PUT /invoicing/online-channels` | kanal dan penyedianya; yang tidak dikirim dimatikan | `INVALID_CHANNEL` | Ada |
| FM-01 pembayaran online | `POST /invoicing/{id}/gateway-charge`, `POST /portal/invoicing/{id}/gateway-charge` | cara bayar, nominal (kosong = sisa tagihan) | `CHANNEL_UNAVAILABLE`, `INVALID_PAYMENT`, `AMOUNT_NOT_WHOLE`, `GATEWAY_REJECTED`, `INVOICE_NOT_PAYABLE` | Ada |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Kanal loket | `FinanceRead` | `GET /invoicing/payment-channels` | Ada (API) |
| A-03 | Periksa bukti transfer | `FinanceWrite` | `POST /invoicing/transfers/{id}/review` | Ada |
| A-04 | Lihat rekening | `FinanceRead`; portal untuk wali dan peserta didik | `GET /invoicing/payment-accounts`, `GET /invoicing/payment-accounts/usable`, `GET /portal/invoicing/payment-accounts` | Ada |
| A-05 | Tambah, ubah, hapus rekening | `FinanceWrite` | `POST /invoicing/payment-accounts`, `PATCH /invoicing/payment-accounts/{id}`, `DELETE /invoicing/payment-accounts/{id}` | Ada |
| A-06 | Lihat bukti transfer | `FinanceRead` | `GET /invoicing/transfers`, `GET /invoicing/transfers/{id}/proof` | Ada |
| A-02 | Buat tautan bayar online | `FinanceWrite` | `POST /invoicing/{id}/gateway-charge` | Ada |
| A-07 | Lihat koneksi dan kanal | `FinanceRead` | `GET /invoicing/gateways`, `GET /invoicing/online-channels` | Ada |
| A-08 | Hubungkan, ganti kunci, periksa, putuskan penyedia | `FinanceWrite` | `PUT /invoicing/gateways/{provider}`, `POST /invoicing/gateways/{provider}/check`, `POST /invoicing/gateways/{provider}/disconnect` | Ada |
| A-09 | Simpan pilihan kanal | `FinanceWrite` | `PUT /invoicing/online-channels` | Ada |
| A-10 | Periksa status pembayaran | `FinanceWrite` | `POST /invoicing/online-payments/{id}/check` | Ada |
| A-11 | Bayar online dari portal | wali atau peserta didik pemilik tagihan | `GET /portal/invoicing/online-channels`, `POST /portal/invoicing/{id}/gateway-charge`, `POST /portal/invoicing/{id}/gateway-charge/check` | Ada |
| A-12 | Notifikasi penyedia | tanda tangan penyedia | `POST /api/v1/public/payments/notifications/{token}` | Ada |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `mod_payment_accounts` | Ada | Ada | Ada | Ada (bila belum menerima pembayaran) |
| `mod_payment_confirmations` | Ada (portal) | Ada | lewat keputusan | Tidak boleh |
| `mod_payment_gateways` | Ada | Ada (tanpa kunci) | Ada (ganti kunci) | Ada (putuskan) |
| `mod_payment_channels` | Ada | Ada | Ada | Ada |
| `mod_invoice_payment_charges` | Ada (portal dan bendahara) | Ada | lewat status penyedia | Tidak boleh |

## 10. Alur Status

Pembayaran online: `PENDING → PAID/EXPIRED/FAILED/UNAPPLIED`. Uang yang masuk setelah `EXPIRED` atau `FAILED` tetap diproses. `UNAPPLIED` berarti uangnya masuk tetapi tidak cocok dengan tagihannya.

Bukti transfer: `PENDING → APPROVED/REJECTED`. Bukti yang ditolak dapat dikirim ulang.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Pembayaran online hanya untuk tagihan yang masih punya sisa dan tidak dibatalkan, dalam rupiah bulat. | `INVOICE_NOT_PAYABLE`, `INVALID_PAYMENT`, `AMOUNT_NOT_WHOLE` | Ada |
| R-03 | Pembayaran `TRANSFER` selalu disertai bukti, juga di loket dan cicilan. | `TRANSFER_PROOF_REQUIRED` | Ada |
| R-04 | Kanal yang tidak dinyalakan ditolak, dan kanal online tidak bisa dicatat manual. | `CHANNEL_UNAVAILABLE` | Ada |
| R-07 | Kanal uji coba tidak tampil ke wali dan peserta didik. | `CHANNEL_UNAVAILABLE` | Ada |
| R-08 | Ganti cara bayar menutup halaman sebelumnya. Halaman DOKU tidak bisa ditutup, jadi tetap dipantau sampai kedaluwarsa. | `supersede` | Ada |
| R-09 | Satu pembayaran dicatat sekali walaupun kabarnya datang berulang. | kunci tagihan, `provider_ref` unik | Ada |
| R-05 | Bukti yang sama dengan bukti lain diberi peringatan saat diperiksa. | `same_proof` | Ada |
| R-06 | Tagihan dengan bukti yang masih diperiksa tidak dapat dibatalkan. | `TRANSFER_PENDING` | Ada |
| R-02 | Kunci penyedia tidak pernah tampil lagi; hanya empat huruf terakhirnya. | `secret_box`, `key_hint` | Ada |

## 12. Hak Akses

Izin yang dipakai: `FinanceRead`, `FinanceWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Rekening dan bukti transfer bekerja tanpa payment gateway. Bendahara (atau admin bila belum ada bendahara) dikabari saat bukti masuk, pengirim dikabari hasilnya. Pembayar dikabari saat pembayaran online diterima; bendahara dikabari bila uangnya masuk tetapi tidak cocok.

Penyedia mengirim notifikasi ke `{PUBLIC_APP_URL}/api/v1/public/payments/notifications/{token}`. Alamat ini dikirim otomatis ke Midtrans dan DOKU di setiap pembayaran; untuk Xendit alamatnya ditempel sekali di dashboard (Webhooks, Invoices paid). Tanpa `PUBLIC_APP_URL` https, status tetap diperiksa job `invoicing.online_payments`. Data yang dikirim ke penyedia: nominal, judul dan nomor tagihan, nama akun pembayar, dan untuk DOKU juga email serta id akunnya. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Belum dicoba dengan akun penyedia asli, hanya server tiruan. | Coba dengan kunci uji coba sebelum memakai kunci sungguhan. | P1 |
| G-02 | Biaya layanan penyedia tidak dijurnal. | Selisih pencairan dicatat manual. | P2 |
| G-03 | Biaya formulir SPMB, tagihan induk Yayasan, dan isi saldo dompet belum bisa online. | Tetap transfer atau tunai. | P2 |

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
| Jumlah endpoint / tabel | 22 / 0 |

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
| GET | `/invoicing/gateways` | `settings` | staff | FinanceRead | — | `GatewaySettings` | — | — |
| PUT | `/invoicing/gateways/{provider}` | `connect` | staff | FinanceWrite | ConnectRequest | `GatewaySettings` | domain + gateway | — |
| POST | `/invoicing/gateways/{provider}/check` | `check` | staff | FinanceWrite | path:String | `GatewaySettings` | domain + gateway | — |
| POST | `/invoicing/gateways/{provider}/disconnect` | `disconnect` | staff | FinanceWrite | DisconnectRequest | `GatewaySettings` | domain + gateway | — |
| GET | `/invoicing/online-channels` | `list_offered` | staff | FinanceRead | — | daftar `OnlineChannel` | — | — |
| PUT | `/invoicing/online-channels` | `save_channels` | staff | FinanceWrite | ChannelsRequest | `GatewaySettings` | domain + gateway | — |
| POST | `/invoicing/{id}/gateway-charge` | `create_for_staff` | staff | FinanceWrite | ChargeRequest | `ChargeRow` | domain + gateway | — |
| POST | `/invoicing/online-payments/{id}/check` | `check_for_staff` | staff | FinanceWrite | path:Uuid | `ChargeRow` | gateway | — |
| GET | `/portal/invoicing/payment-accounts` | `portal_accounts` | portal | terautentikasi (tanpa izin khusus) | — | daftar `PayToAccount` | — | — |
| POST | `/portal/invoicing/{id}/transfers` | `portal_submit` | portal | FinanceWrite + PortalSelf | TransferRequest | `InvoiceRow` | domain + gateway | — |
| GET | `/portal/invoicing/online-channels` | `portal_channels` | portal | terautentikasi (tanpa izin khusus) | — | daftar `OnlineChannel` | — | — |
| POST | `/portal/invoicing/{id}/gateway-charge` | `create_for_portal` | portal | FinanceWrite + PortalSelf | ChargeRequest | `ChargeRow` | domain + gateway | — |
| POST | `/portal/invoicing/{id}/gateway-charge/check` | `check_for_portal` | portal | PortalSelf | path:Uuid | opsional `ChargeRow` | gateway | — |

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

**`ConnectRequest`** — dipakai `PUT /invoicing/gateways/{provider}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `mode` | `String` | ya | `TEST` or `LIVE`. |
| `client_id` | `Option<String>` | tidak | DOKU only. |
| `secret` | `String` | ya | — |
| `callback_token` | `Option<String>` | tidak | Xendit only. |
| `force` | `Option<bool>` | tidak | Go on although payments still run on the old key. |

**`DisconnectRequest`** — dipakai `POST /invoicing/gateways/{provider}/disconnect`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `force` | `Option<bool>` | tidak | — |

**`ChannelsRequest`** — dipakai `PUT /invoicing/online-channels`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `channels` | `Vec<ChannelChoice>` | ya | Every way to pay that is on; anything left out is switched off. |

**`ChargeRequest`** — dipakai `POST /invoicing/{id}/gateway-charge`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `method` | `String` | ya | A code from the offered ways to pay, e.g. `VA_BCA`. |
| `amount_minor` | `Option<i64>` | tidak | The whole remainder when left out. |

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

- **`PaymentChannelsDto`**: `channels`
- **`InvoiceRow`**: `id`, `scope_type`, `scope_id`, `invoice_number`, `student_id`, `total_minor`, `paid_minor`, `status`, `channel`?, `created_at`, `title`?, `due_on`?
- **`AccountRow`**: `id`, `bank_name`, `account_number`, `account_holder`, `note`?, `is_active`, `created_at`
- **`TransferRow`**: `id`, `invoice_id`, `invoice_number`, `invoice_title`?, `student_id`, `student_name`?, `account_label`, `amount_minor`, `paid_on`, `sender_name`, `note`?, `status`, `review_note`?, `reviewed_at`?, `payment_id`?, `created_at`, `open_minor`, `same_proof`
- **`GatewaySettings`**: `providers`, `channels`, `from_foundation`
- **`OnlineChannel`**: `method`, `label`, `group`, `provider`, `test`
- **`ChargeRow`**: `id`, `invoice_id`, `provider`, `provider_ref`, `channel`, `method`?, `amount_minor`, `status`, `payment_url`?, `expires_at`?, `note`?, `created_at`, `paid_at`?

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ACCOUNT_EXISTS` | — | Nomor rekening ini sudah ada di daftar. | PATCH /invoicing/payment-accounts/{id} |
| `ACCOUNT_IN_USE` | — | Rekening ini sudah menerima pembayaran. Ubah lalu matikan \ | DELETE /invoicing/payment-accounts/{id}; POST /portal/invoicing/{id}/transfers |
| `ACCOUNT_NOT_FOUND` | — | Rekening tidak ditemukan. | DELETE /invoicing/payment-accounts/{id}; GET /invoicing/gateways; PATCH /invoicing/payment-accounts/{id}; POST /invoicing/gateways/{provider}/check; POST /invoicing/gateways/{provider}/disconnect; POST /portal/invoicing/{id}/transfers; PUT /invoicing/gateways/{provider}; PUT /invoicing/online-channels |
| `ALREADY_PAID` | — | Tagihan sudah lunas. | POST /invoicing/transfers/{id}/review |
| `CHARGE_NOT_FOUND` | — | Pembayaran online tidak ditemukan. | DELETE /invoicing/payment-accounts/{id}; POST /invoicing/gateways/{provider}/check; POST /invoicing/gateways/{provider}/disconnect; POST /invoicing/payment-accounts; POST /invoicing/{id}/gateway-charge; POST /portal/invoicing/{id}/gateway-charge; POST /portal/invoicing/{id}/transfers; PUT /invoicing/gateways/{provider}; PUT /invoicing/online-channels |
| `EMPTY_INVOICE` | — | Tagihan harus punya item. | POST /invoicing/payment-accounts; POST /invoicing/{id}/gateway-charge; POST /portal/invoicing/{id}/gateway-charge |
| `FILE_NOT_FOUND` | — | Berkas tidak ditemukan. | POST /portal/invoicing/{id}/transfers |
| `GATEWAY_NOT_CONNECTED` | — | {} belum terhubung di sini. | POST /invoicing/gateways/{provider}/check; POST /invoicing/gateways/{provider}/disconnect; PUT /invoicing/gateways/{provider} |
| `GATEWAY_PAYMENTS_OPEN` | — | {open} pembayaran lewat {} masih berjalan. Bila dilanjutkan, pembayaran itu mungkin tidak tercatat otomatis dan harus dicocokkan manual. Aman dilakukan setelah semuanya selesai atau kedaluwarsa, paling lama sehari. | POST /invoicing/gateways/{provider}/disconnect; PUT /invoicing/gateways/{provider} |
| `GATEWAY_UNKNOWN` | — | Penyedia ini tidak dikenal. Pilih Midtrans, Xendit, atau DOKU. | POST /invoicing/gateways/{provider}/check; POST /invoicing/gateways/{provider}/disconnect; PUT /invoicing/gateways/{provider}; PUT /invoicing/online-channels |
| `INVALID_ACCOUNT_NUMBER` | — | Nomor rekening harus 5 sampai 30 angka. | PATCH /invoicing/payment-accounts/{id} |
| `INVALID_CHANNEL` | — | Kanal pembayaran tidak dikenal. | POST /invoicing/transfers/{id}/review; PUT /invoicing/online-channels |
| `INVALID_IDEMPOTENCY_KEY` | — | Idempotency-Key wajib 1-120 karakter. | POST /invoicing/transfers/{id}/review |
| `INVALID_INVOICE_ITEM` | — | Setiap item harus punya label dan jumlah positif. | POST /invoicing/payment-accounts; POST /invoicing/{id}/gateway-charge; POST /portal/invoicing/{id}/gateway-charge |
| `INVALID_MODE` | — | Pilih uji coba atau sungguhan. | PUT /invoicing/gateways/{provider} |
| `INVALID_PAYMENT` | — | Jumlah pembayaran harus positif. | POST /invoicing/transfers/{id}/review; POST /portal/invoicing/{id}/transfers |
| `INVOICE_NOT_FOUND` | — | Tagihan tidak ditemukan. | POST /invoicing/payment-accounts; POST /invoicing/transfers/{id}/review; POST /invoicing/{id}/gateway-charge; POST /portal/invoicing/{id}/gateway-charge; POST /portal/invoicing/{id}/transfers |
| `INVOICE_NOT_PAYABLE` | — | Tagihan yang dibatalkan atau dikreditkan tidak dapat dibayar. | POST /invoicing/transfers/{id}/review; POST /portal/invoicing/{id}/gateway-charge; POST /portal/invoicing/{id}/transfers |
| `REASON_REQUIRED` | — | Tulis alasannya agar wali tahu apa yang harus diperbaiki. | POST /invoicing/transfers/{id}/review |
| `STUDENT_NOT_FOUND` | — | Siswa tidak ditemukan. | POST /invoicing/payment-accounts; POST /invoicing/{id}/gateway-charge; POST /portal/invoicing/{id}/gateway-charge |
| `TRANSFER_PENDING` | — | Bukti transfer sebelumnya untuk tagihan ini masih diperiksa. Tunggu kabar dari bagian keuangan. | POST /portal/invoicing/{id}/transfers |
| `TRANSFER_PROOF_REQUIRED` | — | Unggah bukti transfernya dulu. | POST /portal/invoicing/{id}/transfers |
| `TRANSFER_REVIEWED` | — | Bukti transfer ini sudah diperiksa. | POST /invoicing/transfers/{id}/review |

### A.8 Konfigurasi UI web generik

Judul: **Pembayaran Online** — layar `/payments/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `konfirmasi` | Konfirmasi transfer | `mod_payment_confirmations` | ya |
| `rekening` | Rekening tujuan | `mod_payment_accounts` | ya |
| `gateway` | Payment gateway | `mod_payment_gateways` | ya |
| `tagihan-gateway` | Pembayaran online | `mod_invoice_payment_charges` | ya |

<!-- AUTO:END -->
