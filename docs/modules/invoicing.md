# Tagihan (Invoicing) — `invoicing`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `invoicing` |
| Nama tampil | Tagihan |
| Tier / kategori | Inti / Keuangan |
| Prefix API | `/api/v1/invoicing`, portal `/api/v1/portal/invoicing` |
| Crate | `mod-invoicing` |
| Rute web | `/modules/invoicing` (daftar), `/modules/invoicing/{id}` (detail, target), `/guardian/invoices` (wali, ada; siswa `/student/invoices`) |
| Menu | Modul Inti › Keuangan › Tagihan |
| Prasyarat (informasi) | `students` (setiap tagihan milik satu siswa) |
| Terkait | `wallet` (auto-debit, refund credit note), `approvals` (void/credit note), `accounting` (jurnal, target), `pos` |
| Peran terkait | `FINANCE` (keuangan/tagihan) |
| Status implementasi | Backend: buat (multi item), daftar keyset, buku besar item, bayar (atomik + idempoten), void & credit note lewat approval, portal wali, tagihan induk yayasan + alokasi unit, pembayaran online lewat modul `payments` (K-127), jurnal otomatis (T-092). UI web: halaman generik (buat satu item + Bayar). Mobile: - |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Menerbitkan tagihan siswa (SPP, syahriah, UKT, formulir, dll.) dengan rincian item,
menerima pembayaran dari berbagai kanal secara aman, dan mengoreksi tagihan tanpa menghapus jejak.

**Pengguna.** Bendahara/keuangan (terbitkan, terima bayar, koreksi), kepala/admin (setujui koreksi),
wali (lihat & bayar tagihan anak di portal).

**Termasuk.** Tagihan + item, nomor otomatis, pembayaran CASH/TRANSFER/WALLET di loket dan online lewat `payments` (termasuk gabungan dompet + kanal lain), riwayat pembayaran,
void, credit note (+ refund ke dompet), portal wali, item tagihan dengan terbit otomatis, pengingat jatuh tempo.

**Tidak termasuk.** Rekonsiliasi mutasi bank manual; adapter penyedia PJP konkret (baru sandbox HMAC).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Tagihan multi item | Satu tagihan berisi ≥ 1 item (label, nominal sen); total = jumlah item. | Ada | — |
| F-02 | Nomor tagihan otomatis | Unik per ruang kerja `(scope_id, invoice_number)` dari mesin nomor urut. | Ada | — |
| F-03 | Pembayaran atomik & idempoten | Kunci baris tagihan, satu baris `mod_invoice_payments` per bayar, `Idempotency-Key` wajib. | Ada | T-040, BR-FIN-01 |
| F-03a | Kuitansi per pembayaran | Setiap baris pembayaran (cicilan, gateway, dompet, tagihan induk dan bagiannya) mendapat `receipt_number` dari subjek penomoran `RECEIPT` (`KW/{TAHUN}/{BULAN}/{SEQ:5}`). Cetak A4/A5 berkop atau struk 58/80 mm, dengan terbilang, sisa tagihan, dan QR ke `/verify/{id pembayaran}`. | Ada | K-85 |
| F-04 | Kanal pembayaran | Di loket CASH, TRANSFER, WALLET; bagian dari dompet dapat digabung dengan satu kanal lain dalam satu pencatatan. VA, QRIS, EWALLET, RETAIL, dan CARD tercatat sendiri dari Midtrans, Xendit, atau DOKU (K-127). TRANSFER wajib disertai bukti; rekening tujuan dan pemeriksaannya di modul `payments` (K-126). | Ada | K-126, K-127 |
| F-05 | Auto-debit dompet | Bayar dari dompet dengan mandat aktif (dipanggil dari `wallet`). | Ada | T-042 |
| F-06 | Void | Tagihan belum dibayar dibatalkan setelah approval `INVOICE_ADJUSTMENT`. | Ada | T-043, BR-FIN-01 |
| F-07 | Credit note | Koreksi tagihan yang sudah dibayar (≤ jumlah dibayar) lewat approval; opsional refund ke dompet. | Ada | T-043 |
| F-08 | Buku besar item | Rincian item per tagihan. | Ada | — |
| F-09 | Portal wali | Wali melihat tagihan anak dari `core_guardianships` dan mengunduh kuitansinya. | Ada | T-041, T-112 |
| F-10 | Detail tagihan | Item, pembayaran, penyesuaian, status approval. | Belum | T-110 |
| F-11 | Item tagihan | Satu item (nama, nominal, jatuh tempo) menagih siswa aktif menurut lembaga, tingkat, kelas, tahun masuk, jenis kelamin, nama, atau gabungannya. Terbit sendiri atau otomatis: harian, mingguan, bulanan, per semester (6 bulan), tahunan, atau pada tanggal tertentu. | Ada | K-76 |
| F-12 | Jatuh tempo & pengingat | Tanggal jatuh tempo, denda keterlambatan opsional, pengingat ke wali. | Belum | T-113 |
| F-13 | Single Invoice lintas unit | Tagihan induk milik yayasan (`POST /invoicing/parent-invoices`) dipecah ke tagihan anak tiap lembaga; pembayaran induk idempoten (`POST /invoicing/parent-invoices/{id}/pay`) dialokasikan ke anak + jurnal tiap unit. | Ada (API) | T-044 |
| F-14 | Segel digital kuitansi | Kuitansi sudah bisa dicetak dan diperiksa lewat QR (F-03a); segel elektronik pada PDF belum. | Belum | `sign` |
| F-15 | Laporan piutang | Rekap tagihan per status/periode/rombel, umur piutang. | Belum | — |

## 4. Entitas dan Relasi

### 4.1 Entitas

| Entitas | Tabel | Deskripsi | Kunci/unik | Siklus |
|---|---|---|---|---|
| Tagihan | `mod_invoices` | Kepala tagihan: siswa, total, dibayar, status. | unik `(scope_id, invoice_number)` | `UNPAID`, `PARTIAL`, `PAID`, `VOID`, `CREDITED` |
| Item tagihan | `mod_invoice_ledgers` | Baris item (label, nominal). | — | tetap setelah terbit |
| Pembayaran | `mod_invoice_payments` | Satu baris per pembayaran (nomor kuitansi, kanal, referensi, kunci idempoten, pembayar). | unik `(invoice_id, idempotency_key)` | final |
| Penyesuaian | `mod_invoice_adjustments` | Void atau credit note menunggu approval. | - | `PENDING`, `APPLIED`, `REJECTED` |
| Item penagihan | `mod_billing_items` | Apa yang ditagih, kepada siapa (`audience`), dan kapan (`schedule`). | — | `ACTIVE`, `PAUSED`, `ENDED` |
| Penerbitan | `mod_billing_runs` | Satu baris per periode yang terbit: jumlah tagihan, total, galat terakhir. | unik `(item, periode)` | final |
| Alokasi tagihan induk | `mod_invoice_allocations` | Pemetaan tagihan induk yayasan ke tagihan anak per lembaga (nominal). | unik `(parent_invoice_id, institution_id)` | tetap |
| Rekening tujuan | `mod_payment_accounts` | Rekening sekolah untuk transfer (modul `payments`). | unik `(ruang kerja, bank, nomor)` | tampil atau disembunyikan |
| Bukti transfer | `mod_payment_confirmations` | Transfer yang dilaporkan wali beserta buktinya (modul `payments`). | satu `PENDING` per tagihan | `PENDING`, `APPROVED`, `REJECTED` |
| Tagihan penyedia | `mod_invoice_payment_charges` | Halaman pembayaran di penyedia (status, referensi, idempotensi). | unik `(scope_id, idempotency_key)`, `(provider, provider_ref)` | `PENDING`, `PAID`, `EXPIRED`, `FAILED`, `UNAPPLIED` |
| Koneksi penyedia | `mod_payment_gateways` | Akun Midtrans, Xendit, atau DOKU milik sekolah; dikelola di modul `payments` (K-127). | unik `(scope, provider)`; kunci tersegel | `ACTIVE`, `ERROR` |
| Kanal online | `mod_payment_channels` | Kanal yang dinyalakan dan penyedianya; dikelola di modul `payments`. | unik `(scope, method)` | — |

### 4.2 Relasi

| Relasi | Kardinalitas | Ketentuan |
|---|---|---|
| `mod_invoices.student_id` → `mod_students` | n : 1 (lintas modul) | siswa harus ada di scope (`STUDENT_NOT_FOUND`). |
| `mod_invoice_ledgers.invoice_id` → `mod_invoices` | n : 1 | — |
| `mod_invoice_payments.invoice_id` → tagihan; `paid_by_user_id` → `core_users` | n : 1 | — |
| `mod_invoice_adjustments.invoice_id` → tagihan; `approval_id` → `mod_approval_requests`; `refund_wallet_id` → `mod_wallets`; `requested_by_user_id` → `core_users` | n : 1 | lintas modul ke `approvals` dan `wallet`. |
| `mod_invoice_allocations.parent_invoice_id`/`child_invoice_id` → `mod_invoices` | n : 1 | induk `FOUNDATION`, anak `INSTITUTION` di lembaga yayasan. |
| `mod_invoice_payment_charges.invoice_id` → `mod_invoices`; `created_by_user_id` → `core_users` | n : 1 | callback publik hanya lewat webhook bertanda tangan. |

```mermaid
erDiagram
    mod_students ||--o{ mod_invoices : student_id
    mod_invoices ||--|{ mod_invoice_ledgers : item
    mod_invoices ||--o{ mod_invoice_payments : pembayaran
    mod_invoices ||--o{ mod_invoice_adjustments : penyesuaian
    mod_approval_requests ||--o| mod_invoice_adjustments : approval_id
    mod_wallets ||--o{ mod_invoice_adjustments : refund_wallet_id
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Entitas | Izin lihat | Status |
|---|---|---|---|---|---|
| H-01 | `/modules/invoicing` | list + kartu ringkasan | tagihan | `FinanceRead` | Sebagian |
| H-02 | `/modules/invoicing/{id}` | detail | tagihan + item + pembayaran + penyesuaian | `FinanceRead` | Belum |
| H-03 | drawer/halaman `/modules/invoicing/baru` | form | tagihan + item | `FinanceWrite` | Sebagian (satu item) |
| H-04 | `/modules/invoicing/bulk-invoices` | daftar + formulir dengan pratinjau penerima + riwayat terbit | item tagihan | `FinanceRead` (tulis `FinanceWrite`) | Ada |
| H-05 | `/modules/invoicing/laporan` (target, view belum ada di konfigurasi) | report | piutang | `FinanceRead` | Belum |
| H-06 | `/guardian/invoices` | list | tagihan anak | `PortalSelf` | Belum (API ada) |

### 5.1 H-01 Daftar Tagihan
- Kartu: total piutang (UNPAID+PARTIAL), diterima bulan ini, jumlah tagihan terlambat (target), menunggu approval koreksi.
- Cari: nomor tagihan, nama siswa, NIK siswa. Filter: status, kanal, rentang tanggal terbit, rombel/tingkat (`EntityPicker`).
- Kolom: Nomor, Siswa (nama), Total (Rp), Dibayar (Rp), Sisa (Rp), Status (teks), Tanggal terbit.
- Paginasi keyset `GET /invoicing?cursor=&limit=`.
- Aksi baris: **Bayar** (status UNPAID/PARTIAL), **Lihat**; Lainnya: **Void** (UNPAID tanpa pembayaran), **Credit note** (PARTIAL/PAID), **Cetak**.
- Aksi massal: ekspor, kirim pengingat (target), cetak.
- Tombol: **Buat Tagihan**, **Tagihan Massal**, **Ekspor**.
- Kondisi kode: tabel generik (Nomor, Total sen, Dibayar sen, Status), form satu item, aksi Bayar (tunai, transfer, dompet) dan Buat tautan bayar online.

### 5.2 H-02 Detail Tagihan
- Header: nomor, siswa (tautan ke detail siswa), status, total/dibayar/sisa.
- Tab: **Item** (`GET /invoicing/{id}/ledger`), **Pembayaran** (riwayat `mod_invoice_payments`, target endpoint), **Penyesuaian** (void/credit note + status approval), **Riwayat** (audit).
- Tombol: Bayar, Void, Credit note, Cetak tagihan/kuitansi.

### 5.3 H-06 Portal Wali
- Daftar tagihan semua anak (kolom: anak, nomor, total, sisa, status, jatuh tempo); tombol **Bayar online**, **Bayar lewat transfer**, dan **Bayar dari dompet** sesuai yang tersedia.

## 6. Form dan Input

### FM-01 Buat Tagihan — `POST /invoicing`

| Label | Field API | Input | Wajib | Validasi/aturan | Sumber/default | Status |
|---|---|---|---|---|---|---|
| Siswa | `student_id` | `EntityPicker` siswa aktif (nama/NIK/NIS) | ya | siswa ada di scope (`STUDENT_NOT_FOUND`) | — | Sebagian (UUID mentah) |
| Item | `items[]` (`label`, `amount_minor`) | tabel baris: jenis tagihan (pilihan/teks), nominal (`MoneyInput`) | ya, ≥ 1 | minimal satu item (`EMPTY_INVOICE`); label terisi & nominal > 0 (`INVALID_INVOICE_ITEM`) | templat item (target) | Sebagian (UI satu item via transform) |
| Jatuh tempo | `due_on` (target) | tanggal | ya (target) | ≥ tanggal terbit | +30 hari | Belum |
| Keterangan | `note` (target) | area teks | tidak | maks 500 | — | Belum |

### FM-02 Bayar — `POST /invoicing/{id}/pay` (header `Idempotency-Key`)

| Label | Field API | Input | Wajib | Validasi/aturan | Status |
|---|---|---|---|---|---|
| Kanal | `channel` | pilihan CASH/TRANSFER/WALLET; WALLET hanya muncul bila modul Dompet aktif | ya | `INVALID_CHANNEL` | Ada |
| Dari dompet | `wallet_minor` | nominal dalam sen, sisanya memakai `channel` | tidak | 0 sampai `amount_minor`; saldo cukup (`INSUFFICIENT_BALANCE`), dompet aktif (`WALLET_FROZEN`) | Ada |
| PIN dompet | `pin` | PIN pemilik dompet | bila mandat wali tidak cukup | `WALLET_PIN_REQUIRED`, `INVALID_PIN` | Ada |
| Jumlah | `amount_minor` | `MoneyInput`, default = sisa | ya | > 0 (`INVALID_PAYMENT`); ≤ sisa; tagihan tidak VOID/CREDITED (`INVOICE_NOT_PAYABLE`); belum lunas (`ALREADY_PAID`) | Ada |
| Referensi | `reference` | teks (no. transaksi bank) | tidak | maks 120 | Ada (opsional) |

### FM-03 Void — `POST /invoicing/{id}/void`
| Label | Field API | Input | Wajib | Validasi | Status |
|---|---|---|---|---|---|
| Alasan | `reason` | area teks | ya | tidak kosong (`REASON_REQUIRED`); tagihan belum dibayar (`CREDIT_NOTE_REQUIRED`); status dapat dibatalkan (`INVOICE_NOT_VOIDABLE`); tidak ada penyesuaian tertunda (`ADJUSTMENT_PENDING`) | Ada (API) / Belum (UI) |

### FM-04 Credit Note — `POST /invoicing/{id}/credit-notes`
| Label | Field API | Input | Wajib | Validasi | Status |
|---|---|---|---|---|---|
| Jumlah | `amount_minor` | `MoneyInput` | ya | > 0 (`INVALID_CREDIT_AMOUNT`); ≤ dibayar (`CREDIT_EXCEEDS_PAID`) | Ada (API) / Belum (UI) |
| Alasan | `reason` | area teks | ya | `REASON_REQUIRED` | Ada (API) / Belum (UI) |
| Kembalikan ke dompet | `refund_wallet_id` | `EntityPicker` dompet siswa | tidak | dompet ada (`WALLET_NOT_FOUND`) | Ada (API) / Belum (UI) |

## 7. Tombol dan Aksi

| ID | Tombol | Lokasi | Izin | Konfirmasi | Endpoint | Efek | Status |
|---|---|---|---|---|---|---|---|
| A-01 | Lihat daftar | H-01 | `FinanceRead` | — | `GET /invoicing` | keyset | Ada (tanpa izin baca khusus) |
| A-02 | Buat Tagihan | H-01 | `FinanceWrite` | — | `POST /invoicing` | tagihan `UNPAID` + item; audit `INVOICE_CREATED` | Ada |
| A-03 | Lihat item | H-02 | `FinanceRead` | — | `GET /invoicing/{id}/ledger` | daftar item | Ada |
| A-04 | Bayar | H-01, H-02 | `FinanceWrite` | ya: "Bayar Rp X untuk <nomor>?" | `POST /invoicing/{id}/pay` | pembayaran + status `PARTIAL`/`PAID`; audit `PAYMENT_RECORDED` | Ada |
| A-05 | Void | H-02 | `FinanceWrite` | ya + alasan | `POST /invoicing/{id}/void` | penyesuaian `PENDING` + approval | Ada (API) / Belum (UI) |
| A-06 | Credit note | H-02 | `FinanceWrite` | ya + alasan | `POST /invoicing/{id}/credit-notes` | penyesuaian `PENDING` + approval; saat disetujui `paid_minor` berkurang (+ refund dompet) | Ada (API) / Belum (UI) |
| A-06d | Daftar pembayaran | H-02 | `FinanceRead` | - | `GET /invoicing/payments` | semua pembayaran lembaga, terbaru dulu, tiap baris bisa dicetak kuitansinya | Ada |
| A-06a | Kuitansi | H-02 | `FinanceRead` | - | `GET /invoicing/{id}/receipts` (daftar pembayaran satu tagihan), `GET /invoicing/receipts/{id}` | satu kuitansi: pembayar, uraian, dibayar sebelumnya, dibayar sekarang, sisa, kuitansi induk | Ada |
| A-06b | Kuitansi (portal) | H-06 | `PortalSelf` | - | `GET /portal/invoicing/{id}/receipts`, `GET /portal/invoicing/receipts/{id}` | sama, hanya milik sendiri atau anak | Ada |
| A-06c | Verifikasi kuitansi | `/verify/{id}` | tanpa login | - | `GET /api/v1/public/payments/receipts/{id}` | nomor, penerbit, jumlah, sisa; nama pembayar disamarkan | Ada |
| A-06c | Bayar dari dompet anak (portal wali) | H-06 | `PortalSelf`, wali dari anak itu | ya | `GET /portal/invoicing/{id}/wallet`, `POST /portal/invoicing/{id}/pay` | penuh atau sebagian, tanpa PIN dan tanpa mandat (K-116); tagihan dan dompet dalam satu transaksi | Ada |
| A-07 | Tagihan saya (portal) | H-06 | `PortalSelf` | — | `GET /portal/invoicing` | tagihan anak atau milik siswa sendiri | Ada |
| A-08 | Detail | H-02 | `FinanceRead` | — | target `GET /invoicing/{id}` | detail lengkap | Belum |
| A-09 | Riwayat pembayaran | H-02 | `FinanceRead` | — | target, belum ada di kode: `GET /invoicing/{id}/payments` | daftar pembayaran | Belum |
| A-09b | Kanal pembayaran | — | `FinanceRead` | — | `GET /invoicing/payment-channels` | kanal yang dicatat petugas (tunai, transfer, dompet) | Ada (API) |
| A-09c | Saldo dompet pemilik tagihan | dialog Catat pembayaran | `FinanceWrite` | — | `GET /invoicing/{id}/wallet` | saldo, status, PIN, sisa mandat bulan ini | Ada |
| A-10a | Daftar dan rincian item | H-04 | `FinanceRead` | — | `GET /invoicing/billing-items`, `GET /invoicing/billing-items/{id}`, `GET /invoicing/billing-items/{id}/invoices` | item, riwayat terbit, tagihan yang dihasilkan | Ada |
| A-10b | Buat dan ubah item | H-04 | `FinanceWrite` | — | `POST /invoicing/billing-items`, `PUT /invoicing/billing-items/{id}` | perubahan hanya berlaku untuk tagihan berikutnya | Ada |
| A-10c | Pilih penerima | H-04 | `FinanceRead` (pratinjau `FinanceWrite`) | — | `GET /invoicing/billing-options`, `GET /invoicing/billing-students`, `POST /invoicing/billing-items/preview` | pilihan kriteria, cari siswa, jumlah dan nama penerima | Ada |
| A-10d | Terbitkan / tagih yang belum menerima | H-04 | `FinanceWrite` | ya | `POST /invoicing/billing-items/{id}/issue` | satu tagihan per siswa; yang sudah ditagih dilewati | Ada |
| A-10e | Jeda, lanjutkan, akhiri | H-04 | `FinanceWrite` | ya untuk akhiri | `POST /invoicing/billing-items/{id}/status` | jadwal berhenti; tagihan yang sudah terbit tetap | Ada |
| A-11 | Cetak tagihan | H-02 | `FinanceRead` | — | target `GET /invoicing/{id}/pdf` | PDF (bersegel `sign`) | Belum |
| A-12 | Ekspor | H-01 | `FinanceRead` | - | target `GET /invoicing/export` | CSV/XLSX | Belum |
| A-13 | Tagihan induk yayasan | H-01 | `FinanceWrite` (`FOUNDATION_ADMIN`/bendahara yayasan) | ringkasan alokasi | `POST /invoicing/parent-invoices` | tagihan induk + tagihan anak tiap unit; audit `INVOICE_CREATED` | Ada (API) |
| A-14 | Bayar tagihan induk | H-01, H-02 | `FinanceWrite` | ya: nominal pembayaran | `POST /invoicing/parent-invoices/{id}/pay` | pembayaran dipecah ke anak + jurnal tiap unit; audit `PAYMENT_RECORDED` | Ada (API) |
| A-15 | Buat tautan bayar online | H-02 | `FinanceWrite`, modul `payments` | ya | `POST /invoicing/{id}/gateway-charge` | baris `mod_invoice_payment_charges` + tautan pembayaran | Ada |
| A-16 | Callback penyedia | - | tanda tangan atau token penyedia | - | `POST /api/v1/public/payments/notifications/{token}` | catat pembayaran idempoten; audit `ONLINE_PAYMENT_SETTLED` | Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Terbit dari item tagihan | Pilih penerima → pratinjau jumlah siswa dan total → terbitkan; satu tagihan per (item, periode, siswa), dijaga indeks unik `uq_mod_invoices_billing`. | Ada |
| B-02 | Impor pembayaran | Rekonsiliasi berkas mutasi bank/VA: cocokkan referensi → bayar; dry-run wajib. | Belum |
| B-03 | Ekspor | Daftar tagihan terfilter + sisa; laporan piutang per rombel. | Belum |
| B-04 | Pengingat massal | Kirim pengingat ke wali tagihan terlambat. | Belum (T-113) |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip | Catatan |
|---|---|---|---|---|---|---|
| Tagihan | Ada `POST /invoicing` | Ada `GET /invoicing` (keyset); portal `GET /portal/invoicing` | Belum | **Tidak boleh** mengubah nominal/item setelah terbit; koreksi = void/credit note | **Tidak boleh** hapus; batal = `POST /invoicing/{id}/void` | BR-FIN-01 |
| Item | Ada (bersama tagihan) | Ada `GET /invoicing/{id}/ledger` | — | Tidak boleh | Tidak boleh | — |
| Pembayaran | Ada `POST /invoicing/{id}/pay` | Belum (target) | Belum | Tidak boleh | Tidak boleh; koreksi = credit note | — |
| Penyesuaian | Ada `POST /invoicing/{id}/credit-notes`, void | Belum | Belum | via approval | Tidak boleh | - |
| Alokasi induk | Ada `POST /invoicing/parent-invoices` | via tagihan induk | - | Tidak boleh | Tidak boleh | tagihan anak di `mod_invoices` |
| Tagihan penyedia | Ada `POST /invoicing/{id}/gateway-charge` | - | - | status via webhook/rekonsiliasi | Tidak boleh | job `invoicing.gateway_reconcile` |

## 10. Alur Status

```mermaid
stateDiagram-v2
    [*] --> UNPAID: diterbitkan
    UNPAID --> PARTIAL: bayar sebagian
    UNPAID --> PAID: bayar lunas
    PARTIAL --> PAID: bayar sisa
    UNPAID --> VOID: void disetujui
    PARTIAL --> PARTIAL: credit note disetujui (dibayar berkurang)
    PAID --> PARTIAL: credit note sebagian
    PAID --> CREDITED: credit note = seluruh pembayaran
    PARTIAL --> CREDITED: credit note = seluruh pembayaran
```

Penyesuaian: `PENDING → APPLIED` (approval disetujui, efek lewat outbox) atau `PENDING → REJECTED`.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Tagihan ≥ 1 item; item berlabel dan bernilai positif. | `EMPTY_INVOICE`, `INVALID_INVOICE_ITEM` | Ada |
| R-02 | Siswa harus milik ruang kerja aktif. | `STUDENT_NOT_FOUND` | Ada |
| R-03 | Pembayaran positif, kanal valid, tidak melebihi sisa, tagihan dapat dibayar. | `INVALID_PAYMENT`, `INVALID_CHANNEL`, `INVOICE_NOT_PAYABLE`, `ALREADY_PAID` | Ada |
| R-04 | Pembayaran tidak ganda (retry aman). | `Idempotency-Key` wajib (`INVALID_IDEMPOTENCY_KEY`), unik per tagihan; kunci baris `FOR UPDATE` | Ada |
| R-05 | Tagihan yang sudah dibayar tidak di-void; gunakan credit note. | `CREDIT_NOTE_REQUIRED`, `INVOICE_NOT_VOIDABLE` (BR-FIN-01) | Ada |
| R-06 | Satu penyesuaian tertunda per tagihan. | `ADJUSTMENT_PENDING` | Ada |
| R-06a | Dompet hanya dipakai untuk tagihan pemiliknya, sebesar saldo; dibuka dengan PIN atau mandat wali aktif. Bagian dompet dan kanal lain disimpan sebagai dua kuitansi dalam satu transaksi: salah satu gagal, keduanya batal. | `INSUFFICIENT_BALANCE`, `WALLET_FROZEN`, `WALLET_PIN_REQUIRED`, `MANDATE_LIMIT_EXCEEDED` | Ada |
| R-06b | Tagihan induk Yayasan tidak dibayar dari dompet siswa. | `PAY_FROM_WALLET` | Ada |
| R-07 | Credit note ≤ jumlah dibayar; dompet refund harus ada. | `CREDIT_EXCEEDS_PAID`, `WALLET_NOT_FOUND` | Ada |
| R-08 | Koreksi tagihan wajib disetujui (`INVOICE_ADJUSTMENT`). | approval + outbox | Ada |
| R-09 | Tagihan tidak boleh dibuat untuk siswa non-aktif. | item tagihan hanya memilih siswa aktif; tagihan satuan belum memeriksa | Sebagian |
| R-10 | Kriteria yang berbeda digabung dengan DAN, pilihan di dalam satu kriteria dengan ATAU. Siswa yang ditambah lewat nama selalu ikut; yang dikecualikan tidak pernah ikut. | `edutren_core::billing::recipients` | Ada |
| R-11 | Item milik Yayasan dapat mencakup beberapa lembaga; tagihannya dibuat di lembaga siswa. Lembaga tanpa modul Tagihan aktif dilewati dan disebutkan. | `skipped_institutions` | Ada |
| R-12 | Periode yang terlewat (server mati) diterbitkan saat job berjalan lagi. Melanjutkan item yang dijeda mulai dari hari itu, tanpa mengejar masa jeda. | job `invoicing.billing_items` | Ada |

## 12. Hak Akses

| Aksi | Izin | Peran bawaan | Catatan |
|---|---|---|---|
| Lihat daftar/item | `FinanceRead` (target) | ADMIN, FINANCE/TREASURER/BENDAHARA, CASHIER/KASIR, PRINCIPAL | Kode: hanya login (G-02). |
| Buat, bayar, void, credit note | `FinanceWrite` | ADMIN, FINANCE/TREASURER/BENDAHARA, CASHIER/KASIR | — |
| Setujui koreksi | peran langkah `INVOICE_ADJUSTMENT` | `INSTITUTION_ADMIN` (bawaan) | lewat `approvals`. |
| Portal tagihan anak | `PortalSelf` | GUARDIAN | identitas `current_person` + `core_guardianships`. |

## 13. Integrasi, Audit, dan Notifikasi

- **Students:** sumber `student_id`. **Wallet:** `POST /wallet/{id}/auto-debit` membayar tagihan; refund credit note (`REVERSAL`, pelaku tercatat).
- **Approvals:** kategori `INVOICE_ADJUSTMENT`; efek diterapkan `apply_adjustment_decision` (outbox).
- **Accounting:** hook jurnal otomatis T-092 pada `invoice_payment` (debit CASH/WALLET_LIABILITY, kredit REVENUE), `invoice_credit_note` (balik), dan pembayaran tagihan induk per unit; dilewati bila pemetaan akun belum lengkap (`Ok(None)`).
- **Payment gateway (K-127):** koneksi Midtrans, Xendit, dan DOKU milik sekolah, pilihan kanal, notifikasi, dan job `invoicing.online_payments`; rinciannya di [payments.md](./payments.md). Job harian `invoicing.gateway_reconcile` menutup pembayaran yang koneksinya sudah diputus.
- **Tagihan induk yayasan (T-044):** `mod_invoice_allocations` mengikat tagihan induk `FOUNDATION` ke anak `INSTITUTION`; lembaga harus milik yayasan dan siswa berperan `STUDENT` di yayasan. Pembayaran induk idempoten di induk lalu dipecah ke anak; kelebihan alokasi ditolak `ALLOCATION_MISMATCH`.
- **Audit domain:** `INVOICE_CREATED`, `PAYMENT_RECORDED`, `ONLINE_PAYMENT_SETTLED`, penerapan penyesuaian; plus audit gateway.
- **Terbit otomatis:** job `invoicing.billing_items` berjalan tiap jam dan memakai tanggal WIB. Hasil atau kegagalannya dikirim ke notifikasi bendahara; kegagalan dicatat di `mod_billing_runs.last_error` dan dicoba lagi.
- **Notifikasi (target):** wali — tagihan baru, pengingat jatuh tempo, kuitansi; keuangan — koreksi disetujui/ditolak.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI tanpa detail, void, credit note, riwayat pembayaran; siswa diisi UUID. | Koreksi hanya via API. | P1 | T-110, T-111 |
| G-02 | `GET /invoicing` dan ledger tanpa izin baca khusus. | Data keuangan terbaca semua pengguna login. | P1 | §10 standar |
| G-03 | Pengingat jatuh tempo ke wali belum ada. | Wali tidak diberi tahu tagihan yang akan atau sudah lewat jatuh tempo. | P1 | — |
| G-04 | Payment gateway belum dicoba dengan akun penyedia asli. | Coba dengan kunci uji coba dulu. | P1 | K-127 |
| G-05 | Jurnal otomatis sudah ada (T-092), tetapi tagihan induk dijurnal per unit; tagihan terbit belum dijurnal piutang. | Buku besar belum memuat piutang saat terbit. | P2 | T-092 |
| G-06 | Laporan piutang belum ada. | Tunggakan dihitung manual. | P2 | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `invoicing` |
| Nama manifest | Tagihan |
| Tier | Inti (core) |
| Kategori | Keuangan (`Finance`) |
| Crate | `mod-invoicing` |
| Prefix API | `/api/v1/invoicing`, `/api/v1/portal/invoicing`, `/api/v1/public` |
| Prasyarat (informasi, tidak ditegakkan) | `students` |
| Peran terkait | `FINANCE` (Keuangan / Tagihan) |
| UI web generik `/modules/invoicing` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/finance/screens/BillingItemForm.svelte`, `frontend/apps/web/src/lib/modules/finance/screens/BillingItems.svelte` |
| Jumlah endpoint / tabel | 28 / 12 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/invoicing` | `list` | staff | FinanceRead | KeysetQuery | halaman `InvoiceRow` | — | — |
| POST | `/invoicing` | `create` | staff | FinanceWrite | CreateRequest | `InvoiceRow` | domain + gateway | — |
| GET | `/invoicing/export` | `export_invoices` | staff | FinanceRead | KeysetQuery | Response | — | — |
| GET | `/invoicing/{id}/ledger` | `ledger` | staff | FinanceRead | path:Uuid | daftar `LedgerRow` | — | — |
| GET | `/invoicing/payments` | `all_payments` | staff | FinanceRead | KeysetQuery | halaman `WorkspacePaymentRow` | — | — |
| GET | `/invoicing/{id}/receipts` | `payments` | staff | FinanceRead | path:Uuid | daftar `PaymentRow` | — | — |
| GET | `/invoicing/receipts/{id}` | `receipt` | staff | FinanceRead | path:Uuid | `Receipt` | — | — |
| POST | `/invoicing/{id}/pay` | `pay` | staff | FinanceWrite | PayRequest | `InvoiceRow` | domain + gateway | wajib |
| GET | `/invoicing/{id}/wallet` | `invoice_wallet` | staff | FinanceWrite | path:Uuid | opsional `BillWallet` | — | — |
| POST | `/invoicing/{id}/void` | `void_invoice` | staff | FinanceWrite | VoidRequest | `Value` | gateway | — |
| POST | `/invoicing/{id}/credit-notes` | `credit_note` | staff | FinanceWrite | CreditNoteRequest | `Value` | gateway | — |
| POST | `/invoicing/parent-invoices` | `create_parent_invoice` | staff | FinanceWrite | — | `ParentInvoiceDto` | gateway | — |
| POST | `/invoicing/parent-invoices/{id}/pay` | `pay_parent_invoice` | staff | FinanceWrite | — | `InvoiceRow` | gateway | wajib |
| GET | `/invoicing/billing-options` | `options` | staff | FinanceRead | — | `AudienceOptions` | — | — |
| GET | `/invoicing/billing-students` | `search_students` | staff | FinanceRead | StudentSearch | daftar `Recipient` | — | — |
| GET | `/invoicing/billing-items` | `list` | staff | FinanceRead | KeysetQuery | halaman `InvoiceRow` | — | — |
| POST | `/invoicing/billing-items` | `create` | staff | FinanceWrite | CreateRequest | `InvoiceRow` | domain + gateway | — |
| POST | `/invoicing/billing-items/preview` | `preview` | staff | FinanceWrite | PreviewRequest | `Preview` | gateway | — |
| GET | `/invoicing/billing-items/{id}` | `detail` | staff | FinanceRead | path:Uuid | `BillingItemDetail` | — | — |
| PUT | `/invoicing/billing-items/{id}` | `update` | staff | FinanceWrite | AccountRequest | `AccountRow` | domain + gateway | — |
| POST | `/invoicing/billing-items/{id}/status` | `set_status` | staff | FinanceWrite | StatusRequest | `BillingItemDto` | domain + gateway | — |
| POST | `/invoicing/billing-items/{id}/issue` | `issue_now` | staff | FinanceWrite | path:Uuid | `Issued` | gateway | — |
| GET | `/invoicing/billing-items/{id}/invoices` | `invoices` | staff | FinanceRead | KeysetQuery | halaman `IssuedInvoiceRow` | — | — |
| GET | `/portal/invoicing` | `portal_list` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | Response | — | — |
| GET | `/portal/invoicing/{id}/wallet` | `portal_bill_wallet` | portal | PortalSelf | path:Uuid | opsional `ChildWallet` | — | — |
| POST | `/portal/invoicing/{id}/pay` | `portal_pay_bill` | portal | PortalSelf | PortalPayRequest | `InvoiceRow` | domain + gateway | — |
| GET | `/portal/invoicing/{id}/receipts` | `portal_payments` | portal | terautentikasi (tanpa izin khusus) | path:Uuid | daftar `PaymentRow` | — | — |
| GET | `/portal/invoicing/receipts/{id}` | `portal_receipt` | portal | terautentikasi (tanpa izin khusus) | path:Uuid | `Receipt` | — | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /invoicing`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateRequest`** — dipakai `POST /invoicing`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `items` | `Vec<InvoiceItem>` | ya | — |
| `title` | `Option<String>` | tidak | What the family reads on the list, e.g. "SPP Januari 2027". |
| `due_on` | `Option<chrono::NaiveDate>` | tidak | 30 days from today when empty. |

**`PayRequest`** — dipakai `POST /invoicing/{id}/pay`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `channel` | `String` | ya | — |
| `amount_minor` | `i64` | ya | Paid through `channel`. |
| `reference` | `Option<String>` | tidak | — |
| `wallet_minor` | `Option<i64>` | tidak | Part taken from the pupil's wallet on top of `amount_minor`; `WALLET` alone needs none. |
| `pin` | `Option<String>` | tidak | PIN of the wallet; a guardian's mandate stands in for it. |
| `proof_file_key` | `Option<String>` | tidak | Required for a transfer: `file:<id>` of its picture or receipt. |
| `account_id` | `Option<Uuid>` | tidak | The school's account the transfer came in on. |

**`VoidRequest`** — dipakai `POST /invoicing/{id}/void`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `reason` | `String` | ya | — |

**`CreditNoteRequest`** — dipakai `POST /invoicing/{id}/credit-notes`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `amount_minor` | `i64` | ya | — |
| `reason` | `String` | ya | — |
| `refund_wallet_id` | `Option<Uuid>` | tidak | Refund target wallet; when empty, the money is not returned automatically. |

**`StudentSearch`** — dipakai `GET /invoicing/billing-students`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `q` | `String` | ya | — |

**`PreviewRequest`** — dipakai `POST /invoicing/billing-items/preview`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `audience` | `Audience` | ya | — |

**`AccountRequest`** — dipakai `PUT /invoicing/billing-items/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `bank_name` | `Option<String>` | tidak | Required for a new account; left out of a change, they stay as they are. |
| `account_number` | `Option<String>` | tidak | — |
| `account_holder` | `Option<String>` | tidak | — |
| `note` | `Option<String>` | tidak | — |
| `is_active` | `Option<bool>` | tidak | Shown to families; on when left out. |

**`StatusRequest`** — dipakai `POST /invoicing/billing-items/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`PortalPayRequest`** — dipakai `POST /portal/invoicing/{id}/pay`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `amount_minor` | `i64` | ya | — |

### A.4 DTO response

- **`InvoiceRow`**: `id`, `scope_type`, `scope_id`, `invoice_number`, `student_id`, `total_minor`, `paid_minor`, `status`, `channel`?, `created_at`, `title`?, `due_on`?
- **`LedgerRow`**: `id`, `label`, `amount_minor`
- **`WorkspacePaymentRow`**: `id`, `invoice_id`, `receipt_number`, `paid_at`, `amount_minor`, `channel`, `reference`?, `paid_by_user_id`, `proof_file_key`?
- **`PaymentRow`**: `id`, `receipt_number`, `paid_at`, `amount_minor`, `channel`, `reference`?, `proof_file_key`?
- **`Receipt`**: `id`, `receipt_number`, `paid_at`, `amount_minor`, `channel`, `reference`?, `installment`, `invoice_id`, `invoice_number`, `invoice_title`?, `due_on`?, `total_minor`, `paid_before_minor`, `remaining_minor`, `credited_minor`, `items`, `payer_name`, `payer_number`?, `issuer_name`, `received_by`?, `parent_receipt_number`?, `verify_url`?
- **`ParentInvoiceDto`**: `invoice`, `allocations`
- **`Preview`**: `count`, `institutions`, `recipients`, `skipped_institutions`
- **`BillingItemDetail`**: `item`, `runs`, `students`
- **`AccountRow`**: `id`, `bank_name`, `account_number`, `account_holder`, `note`?, `is_active`, `created_at`
- **`BillingItemDto`**: `id`, `name`, `amount_minor`, `audience`, `schedule`, `due_days`, `status`, `next_run_on`?, `last_run_on`?, `invoice_count`, `billed_minor`, `paid_minor`
- **`IssuedInvoiceRow`**: `id`, `invoice_number`, `student_id`, `title`?, `institution_name`, `total_minor`, `paid_minor`, `due_on`?, `status`
- **`ChildWallet`**: `balance_minor`, `status`

### A.5 Tabel dan kolom

**`mod_billing_items`** — migrasi `20261223000130_billing_items.sql`; RLS: ya; Billing items: one charge, the students it applies to, and when it is issued.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `audience` | `JSONB` | ya | — | — | — |
| `schedule_kind` | `VARCHAR(12)` | ya | — | `MANUAL`, `DAILY`, `WEEKLY`, `MONTHLY`, `SEMESTER`, `YEARLY`, `DATES` | — |
| `starts_on` | `DATE` | tidak | — | — | — |
| `ends_on` | `DATE` | tidak | — | — | — |
| `weekdays` | `SMALLINT[]` | ya | '{}' | — | — |
| `run_dates` | `DATE[]` | ya | '{}' | — | — |
| `due_days` | `INTEGER` | ya | 14 | — | — |
| `status` | `VARCHAR(10)` | ya | 'ACTIVE' | `ACTIVE`, `PAUSED`, `ENDED` | — |
| `next_run_on` | `DATE` | tidak | — | — | — |
| `last_run_on` | `DATE` | tidak | — | — | — |
| `created_by` | `UUID` | tidak | — | — | `core_users` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`mod_billing_runs`** — migrasi `20261223000130_billing_items.sql`; RLS: ya; One row per item and period; a later issue for the same period adds to it.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `billing_item_id` | `UUID` | ya | — | — | `mod_billing_items` |
| `billing_period` | `VARCHAR(10)` | ya | — | — | — |
| `title` | `VARCHAR(200)` | ya | — | — | — |
| `invoice_count` | `INTEGER` | ya | 0 | — | — |
| `total_minor` | `BIGINT` | ya | 0 | — | — |
| `automatic` | `BOOLEAN` | ya | FALSE | — | — |
| `last_error` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (billing_item_id, billing_period)`

**`mod_invoice_adjustments`** — migrasi `20261210000014_billing_integrity.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `invoice_id` | `UUID` | ya | — | — | `mod_invoices` |
| `kind` | `VARCHAR(20)` | ya | — | `VOID`, `CREDIT_NOTE` | — |
| `amount_minor` | `BIGINT` | tidak | — | — | — |
| `reason` | `TEXT` | ya | — | — | — |
| `refund_wallet_id` | `UUID` | tidak | — | — | `mod_wallets` |
| `approval_id` | `UUID` | tidak | — | — | `mod_approval_requests` |
| `requested_by_user_id` | `UUID` | ya | — | — | `core_users` |
| `status` | `VARCHAR(20)` | ya | 'PENDING' | `PENDING`, `APPLIED`, `REJECTED`, `CANCELLED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `applied_at` | `TIMESTAMPTZ` | tidak | — | — | — |

**`mod_invoice_allocations`** — migrasi `20261210000077_wp102_invoicing_gateway_parent.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `parent_invoice_id` | `UUID` | ya | — | — | `mod_invoices` |
| `institution_id` | `UUID` | ya | — | — | — |
| `child_invoice_id` | `UUID` | tidak | — | — | `mod_invoices` |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (parent_invoice_id, institution_id)`

**`mod_invoice_ledgers`** — migrasi `20261203000001_fase1_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `invoice_id` | `UUID` | ya | — | — | `mod_invoices` |
| `label` | `VARCHAR(120)` | ya | — | — | — |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`mod_invoice_payment_charges`** — migrasi `20261210000077_wp102_invoicing_gateway_parent.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `invoice_id` | `UUID` | ya | — | — | `mod_invoices` |
| `provider` | `VARCHAR(40)` | ya | — | — | — |
| `provider_ref` | `VARCHAR(120)` | ya | — | — | — |
| `channel` | `VARCHAR(16)` | ya | — | `VA`, `QRIS`, `EWALLET`, `RETAIL`, `CARD` | — |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'PENDING' | `PENDING`, `PAID`, `EXPIRED`, `FAILED`, `UNAPPLIED` | — |
| `idempotency_key` | `VARCHAR(120)` | ya | — | — | — |
| `created_by_user_id` | `UUID` | ya | — | — | `core_users` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `paid_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `gateway_id` | `UUID` | tidak | — | — | `mod_payment_gateways` |
| `method` | `VARCHAR(20)` | tidak | — | — | — |
| `external_id` | `VARCHAR(120)` | tidak | — | — | — |
| `payment_url` | `TEXT` | tidak | — | — | — |
| `expires_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `checked_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `note` | `VARCHAR(300)` | tidak | — | — | — |

Unik: `UNIQUE (scope_id, idempotency_key)`; `UNIQUE (provider, provider_ref)`

**`mod_invoice_payments`** — migrasi `20261210000014_billing_integrity.sql`; RLS: ya; T-040: setiap pembayaran tercatat sebagai baris sendiri; nilai tagihan tidak pernah ditulis absolut lagi. `idempotency_key` mencegah pembayaran ganda untuk tagihan yang sama.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `invoice_id` | `UUID` | ya | — | — | `mod_invoices` |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `channel` | `VARCHAR(20)` | ya | — | `CASH`, `TRANSFER`, `VA`, `QRIS`, `WALLET`, `EWALLET`, `RETAIL`, `CARD` | — |
| `reference` | `VARCHAR(120)` | tidak | — | — | — |
| `idempotency_key` | `VARCHAR(120)` | ya | — | — | — |
| `paid_by_user_id` | `UUID` | ya | — | — | `core_users` |
| `paid_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `receipt_number` | `VARCHAR(160)` | tidak | — | — | — |
| `account_id` | `UUID` | tidak | — | — | `mod_payment_accounts` |
| `proof_file_key` | `VARCHAR(120)` | tidak | — | — | — |

Unik: `UNIQUE (invoice_id, idempotency_key)`

**`mod_invoices`** — migrasi `20261203000001_fase1_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `invoice_number` | `VARCHAR(80)` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `total_minor` | `BIGINT` | ya | — | — | — |
| `paid_minor` | `BIGINT` | ya | 0 | — | — |
| `status` | `VARCHAR(20)` | ya | 'UNPAID' | `UNPAID`, `PARTIAL`, `PAID`, `VOID`, `CREDITED` | — |
| `channel` | `VARCHAR(20)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `voided_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `void_reason` | `TEXT` | tidak | — | — | — |
| `title` | `VARCHAR(200)` | tidak | — | — | — |
| `due_on` | `DATE` | tidak | — | — | — |
| `due_date` | `DATE` | tidak | — | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |
| `parent_invoice_id` | `UUID` | tidak | — | — | `mod_invoices` |
| `billing_item_id` | `UUID` | tidak | — | — | — |
| `billing_period` | `VARCHAR(10)` | tidak | — | — | — |

Unik: `UNIQUE (scope_id, invoice_number)`

**`mod_payment_accounts`** — migrasi `20270102000171_bank_transfers.sql`; RLS: ya; Bank accounts families transfer to, and the transfers they report with a picture as proof. Until a payment provider is connected this is how a bill is paid from home.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `bank_name` | `VARCHAR(60)` | ya | — | — | — |
| `account_number` | `VARCHAR(40)` | ya | — | — | — |
| `account_holder` | `VARCHAR(120)` | ya | — | — | — |
| `note` | `VARCHAR(300)` | tidak | — | — | — |
| `is_active` | `BOOLEAN` | ya | TRUE | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_type, scope_id, bank_name, account_number)`

**`mod_payment_channels`** — migrasi `20270102000172_payment_gateways.sql`; RLS: ya; A row means the way to pay is switched on.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `method` | `VARCHAR(20)` | ya | — | — | — |
| `gateway_id` | `UUID` | ya | — | — | `mod_payment_gateways` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_type, scope_id, method)`

**`mod_payment_confirmations`** — migrasi `20270102000171_bank_transfers.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `invoice_id` | `UUID` | ya | — | — | `mod_invoices` |
| `account_id` | `UUID` | tidak | — | — | `mod_payment_accounts` |
| `account_label` | `VARCHAR(240)` | ya | — | — | — |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `paid_on` | `DATE` | ya | — | — | — |
| `sender_name` | `VARCHAR(120)` | ya | — | — | — |
| `proof_file_key` | `VARCHAR(120)` | ya | — | — | — |
| `note` | `VARCHAR(300)` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'PENDING' | `PENDING`, `APPROVED`, `REJECTED` | — |
| `submitted_by` | `UUID` | ya | — | — | `core_users` |
| `reviewed_by` | `UUID` | tidak | — | — | `core_users` |
| `reviewed_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `review_note` | `VARCHAR(300)` | tidak | — | — | — |
| `payment_id` | `UUID` | tidak | — | — | `mod_invoice_payments` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`mod_payment_gateways`** — migrasi `20270102000172_payment_gateways.sql`; RLS: ya; Payment providers a workspace connects itself (Midtrans, Xendit, DOKU), which ways to pay go through which provider, and what an online payment needs to be followed until it is settled. `mode` TEST talks to the provider's sandbox, where no real money moves. `hook_token` names the connection in the address that receives the provider's notifications.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `provider` | `VARCHAR(20)` | ya | — | `MIDTRANS`, `XENDIT`, `DOKU` | — |
| `mode` | `VARCHAR(10)` | ya | — | `TEST`, `LIVE` | — |
| `credentials_ciphertext` | `TEXT` | ya | — | — | — |
| `key_hint` | `VARCHAR(20)` | ya | — | — | — |
| `hook_token` | `VARCHAR(64)` | ya | — | — | — |
| `status` | `VARCHAR(10)` | ya | 'ACTIVE' | `ACTIVE`, `ERROR` | — |
| `last_error` | `VARCHAR(500)` | tidak | — | — | — |
| `checked_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `notified_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_type, scope_id, provider)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_billing_items.created_by` | `core_users` | `core` | tidak |
| `mod_billing_runs.billing_item_id` | `mod_billing_items` | `invoicing` | tidak |
| `mod_invoice_adjustments.invoice_id` | `mod_invoices` | `invoicing` | tidak |
| `mod_invoice_adjustments.refund_wallet_id` | `mod_wallets` | `wallet` | ya |
| `mod_invoice_adjustments.approval_id` | `mod_approval_requests` | `approvals` | ya |
| `mod_invoice_adjustments.requested_by_user_id` | `core_users` | `core` | tidak |
| `mod_invoice_allocations.parent_invoice_id` | `mod_invoices` | `invoicing` | tidak |
| `mod_invoice_allocations.child_invoice_id` | `mod_invoices` | `invoicing` | tidak |
| `mod_invoice_ledgers.invoice_id` | `mod_invoices` | `invoicing` | tidak |
| `mod_invoice_payment_charges.invoice_id` | `mod_invoices` | `invoicing` | tidak |
| `mod_invoice_payment_charges.created_by_user_id` | `core_users` | `core` | tidak |
| `mod_invoice_payment_charges.gateway_id` | `mod_payment_gateways` | `invoicing` | tidak |
| `mod_invoice_payments.invoice_id` | `mod_invoices` | `invoicing` | tidak |
| `mod_invoice_payments.paid_by_user_id` | `core_users` | `core` | tidak |
| `mod_invoice_payments.account_id` | `mod_payment_accounts` | `invoicing` | tidak |
| `mod_invoices.student_id` | `mod_students` | `students` | ya |
| `mod_invoices.person_id` | `core_persons` | `core` | tidak |
| `mod_invoices.parent_invoice_id` | `mod_invoices` | `invoicing` | tidak |
| `mod_payment_channels.gateway_id` | `mod_payment_gateways` | `invoicing` | tidak |
| `mod_payment_confirmations.invoice_id` | `mod_invoices` | `invoicing` | tidak |
| `mod_payment_confirmations.account_id` | `mod_payment_accounts` | `invoicing` | tidak |
| `mod_payment_confirmations.submitted_by` | `core_users` | `core` | tidak |
| `mod_payment_confirmations.reviewed_by` | `core_users` | `core` | tidak |
| `mod_payment_confirmations.payment_id` | `mod_invoice_payments` | `invoicing` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ACCOUNT_EXISTS` | — | Nomor rekening ini sudah ada di daftar. | PUT /invoicing/billing-items/{id} |
| `ACCOUNT_NOT_FOUND` | — | Rekening ini sudah tidak dipakai. Pilih rekening lain. | POST /invoicing/{id}/pay; PUT /invoicing/billing-items/{id} |
| `ADJUSTMENT_PENDING` | — | Tagihan ini masih punya penyesuaian yang menunggu keputusan. | POST /invoicing/{id}/credit-notes; POST /invoicing/{id}/void |
| `ALREADY_PAID` | — | Tagihan sudah lunas. | POST /invoicing/{id}/pay; POST /portal/invoicing/{id}/pay |
| `BILLING_ITEM_ENDED` | — | Item tagihan ini sudah berakhir. Buat item baru untuk menagih lagi. | POST /invoicing/billing-items/{id}/issue; POST /invoicing/billing-items/{id}/status |
| `BILLING_ITEM_NOT_FOUND` | — | Item tagihan tidak ditemukan. | GET /invoicing/billing-items/{id}; POST /invoicing/billing-items/{id}/status |
| `BILLING_NOT_ISSUED_YET` | — | Item ini belum pernah terbit. Tagihan pertama terbit otomatis sesuai jadwal. | POST /invoicing/billing-items/{id}/issue |
| `BILLING_SCHEDULE_PAST` | — | Jadwal ini tidak punya tanggal terbit lagi mulai hari ini. Ubah tanggalnya. | POST /invoicing/billing-items/{id}/status |
| `BILLING_STATUS_INVALID` | — | Status harus ACTIVE, PAUSED, atau ENDED. | POST /invoicing/billing-items/{id}/status |
| `CHANNEL_UNAVAILABLE` | — | — | POST /invoicing/{id}/pay |
| `CHARGE_NOT_FOUND` | — | Pembayaran online tidak ditemukan. | GET /invoicing/billing-items/{id}; GET /invoicing/receipts/{id}; GET /invoicing/{id}/ledger; GET /invoicing/{id}/receipts; GET /invoicing/{id}/wallet; GET /portal/invoicing/receipts/{id}; GET /portal/invoicing/{id}/receipts; GET /portal/invoicing/{id}/wallet; POST /invoicing; POST /invoicing/billing-items; POST /invoicing/billing-items/{id}/status; POST /invoicing/{id}/credit-notes; POST /invoicing/{id}/pay; POST /invoicing/{id}/void; POST /portal/invoicing/{id}/pay |
| `CREDIT_EXCEEDS_PAID` | — | Credit note melebihi jumlah yang sudah dibayar. | POST /invoicing/{id}/credit-notes |
| `CREDIT_NOTE_REQUIRED` | BR-FIN-01 | Tagihan yang sudah dibayar hanya dapat dikoreksi lewat credit note. | POST /invoicing/{id}/void |
| `EMPTY_INVOICE` | — | Tagihan harus punya item. | POST /invoicing; POST /invoicing/billing-items |
| `INVALID_ACCOUNT_NUMBER` | — | Nomor rekening harus 5 sampai 30 angka. | PUT /invoicing/billing-items/{id} |
| `INVALID_CHANNEL` | — | Kanal pembayaran tidak dikenal. | POST /invoicing/{id}/pay; POST /portal/invoicing/{id}/pay |
| `INVALID_CREDIT_AMOUNT` | — | Jumlah credit note harus positif. | POST /invoicing/{id}/credit-notes |
| `INVALID_IDEMPOTENCY_KEY` | — | Idempotency-Key wajib 1-120 karakter. | POST /invoicing/{id}/pay; POST /portal/invoicing/{id}/pay |
| `INVALID_INVOICE_ITEM` | — | Setiap item harus punya label dan jumlah positif. | POST /invoicing; POST /invoicing/billing-items |
| `INVALID_PAYMENT` | — | Pilih kanal lain untuk bagian yang tidak dibayar dari dompet. | POST /invoicing/{id}/pay; POST /portal/invoicing/{id}/pay |
| `INVOICE_NOT_FOUND` | — | Tagihan tidak ditemukan. | GET /invoicing/{id}/ledger; GET /invoicing/{id}/receipts; GET /invoicing/{id}/wallet; GET /portal/invoicing/{id}/receipts; GET /portal/invoicing/{id}/wallet; POST /invoicing; POST /invoicing/billing-items; POST /invoicing/{id}/credit-notes; POST /invoicing/{id}/pay; POST /invoicing/{id}/void; POST /portal/invoicing/{id}/pay |
| `INVOICE_NOT_PAYABLE` | — | Tagihan yang dibatalkan atau dikreditkan tidak dapat dibayar. | POST /invoicing/{id}/pay; POST /portal/invoicing/{id}/pay |
| `INVOICE_NOT_VOIDABLE` | BR-FIN-01 | Status tagihan ini tidak dapat dibatalkan. | POST /invoicing/{id}/void |
| `REASON_REQUIRED` | — | Alasan pembatalan wajib diisi. | POST /invoicing/{id}/credit-notes; POST /invoicing/{id}/void |
| `STUDENT_NOT_FOUND` | — | Siswa tidak ditemukan. | POST /invoicing; POST /invoicing/billing-items |
| `TRANSFER_PENDING` | — | Ada bukti transfer untuk tagihan ini yang belum diperiksa. Terima atau tolak dulu di Konfirmasi transfer. | POST /invoicing/{id}/void |
| `TRANSFER_PROOF_REQUIRED` | — | Unggah bukti transfernya dulu. | POST /invoicing/{id}/pay |
| `WALLET_NOT_FOUND` | — | Peserta didik ini belum punya dompet. | POST /invoicing/{id}/credit-notes; POST /invoicing/{id}/pay; POST /portal/invoicing/{id}/pay |

### A.8 Konfigurasi UI web generik

Judul: **Tagihan** — layar `/invoicing/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `tagihan` | Tagihan | `mod_invoices` | ya |
| `tagihan-massal` | Item tagihan | `mod_invoices` | ya |
| `pembayaran` | Pembayaran | `mod_invoice_payments` | ya |
| `penyesuaian` | Pembatalan & koreksi | `mod_invoice_adjustments` | ya |
| `rincian` | Rincian tagihan | `mod_invoice_ledgers` | tidak (tab anak/tautan) |

<!-- AUTO:END -->
