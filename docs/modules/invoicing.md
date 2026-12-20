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
| Status implementasi | Backend: buat (multi item), daftar keyset, buku besar item, bayar (atomik + idempoten), void & credit note lewat approval, portal wali, tagihan induk yayasan + alokasi unit, tagihan VA/QRIS lewat adapter gateway HMAC sandbox (T-044/T-045), jurnal otomatis (T-092). UI web: halaman generik (buat satu item + Bayar). Mobile: - |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Menerbitkan tagihan siswa (SPP, syahriah, UKT, formulir, dll.) dengan rincian item,
menerima pembayaran dari berbagai kanal secara aman, dan mengoreksi tagihan tanpa menghapus jejak.

**Pengguna.** Bendahara/keuangan (terbitkan, terima bayar, koreksi), kepala/admin (setujui koreksi),
wali (lihat & bayar tagihan anak di portal).

**Termasuk.** Tagihan + item, nomor otomatis, pembayaran CASH/VA/QRIS/WALLET, riwayat pembayaran,
void, credit note (+ refund ke dompet), portal wali, tagihan massal, pengingat jatuh tempo.

**Tidak termasuk.** Rekonsiliasi mutasi bank manual; adapter penyedia PJP konkret (baru sandbox HMAC).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Tagihan multi item | Satu tagihan berisi ≥ 1 item (label, nominal sen); total = jumlah item. | Ada | — |
| F-02 | Nomor tagihan otomatis | Unik per ruang kerja `(scope_id, invoice_number)` dari mesin nomor urut. | Ada | — |
| F-03 | Pembayaran atomik & idempoten | Kunci baris tagihan, satu baris `mod_invoice_payments` per bayar, `Idempotency-Key` wajib. | Ada | T-040, BR-FIN-01 |
| F-04 | Kanal pembayaran | CASH, WALLET, VA, QRIS; VA/QRIS lewat adapter gateway bertanda tangan HMAC (`POST /invoicing/{id}/gateway-charge`, webhook publik `/api/v1/public/payments/webhook`); penyedia PJP nyata belum. | Sebagian | K-10, T-045 |
| F-05 | Auto-debit dompet | Bayar dari dompet dengan mandat aktif (dipanggil dari `wallet`). | Ada | T-042 |
| F-06 | Void | Tagihan belum dibayar dibatalkan setelah approval `INVOICE_ADJUSTMENT`. | Ada | T-043, BR-FIN-01 |
| F-07 | Credit note | Koreksi tagihan yang sudah dibayar (≤ jumlah dibayar) lewat approval; opsional refund ke dompet. | Ada | T-043 |
| F-08 | Buku besar item | Rincian item per tagihan. | Ada | — |
| F-09 | Portal wali | Wali melihat tagihan anak dari `core_guardianships`. | Ada (API) / Belum (UI) | T-041, T-112 |
| F-10 | Detail tagihan | Item, pembayaran, penyesuaian, status approval. | Belum | T-110 |
| F-11 | Tagihan massal | Terbitkan tagihan untuk banyak siswa (per rombel/tingkat) dari templat item. | Belum | — |
| F-12 | Jatuh tempo & pengingat | Tanggal jatuh tempo, denda keterlambatan opsional, pengingat ke wali. | Belum | T-113 |
| F-13 | Single Invoice lintas unit | Tagihan induk milik yayasan (`POST /invoicing/parent-invoices`) dipecah ke tagihan anak tiap lembaga; pembayaran induk idempoten (`POST /invoicing/parent-invoices/{id}/pay`) dialokasikan ke anak + jurnal tiap unit. | Ada (API) | T-044 |
| F-14 | Kuitansi | Kuitansi PDF bersegel untuk setiap pembayaran. | Belum | `sign` |
| F-15 | Laporan piutang | Rekap tagihan per status/periode/rombel, umur piutang. | Belum | — |

## 4. Entitas dan Relasi

### 4.1 Entitas

| Entitas | Tabel | Deskripsi | Kunci/unik | Siklus |
|---|---|---|---|---|
| Tagihan | `mod_invoices` | Kepala tagihan: siswa, total, dibayar, status. | unik `(scope_id, invoice_number)` | `UNPAID`, `PARTIAL`, `PAID`, `VOID`, `CREDITED` |
| Item tagihan | `mod_invoice_ledgers` | Baris item (label, nominal). | — | tetap setelah terbit |
| Pembayaran | `mod_invoice_payments` | Satu baris per pembayaran (kanal, referensi, kunci idempoten, pembayar). | unik `(invoice_id, idempotency_key)` | final |
| Penyesuaian | `mod_invoice_adjustments` | Void atau credit note menunggu approval. | - | `PENDING`, `APPLIED`, `REJECTED` |
| Alokasi tagihan induk | `mod_invoice_allocations` | Pemetaan tagihan induk yayasan ke tagihan anak per lembaga (nominal). | unik `(parent_invoice_id, institution_id)` | tetap |
| Tagihan penyedia | `mod_invoice_payment_charges` | Tagihan VA/QRIS ke penyedia gateway (status, referensi, idempotensi). | unik `(scope_id, idempotency_key)`, `(provider, provider_ref)` | `PENDING`, `PAID`, `EXPIRED`, `FAILED` |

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
| H-04 | `/modules/invoicing/tagihan-massal` | form bertahap | tagihan massal | `FinanceWrite` | Belum |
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
- Kondisi kode: tabel generik (Nomor, Total sen, Dibayar sen, Status), form satu item, aksi Bayar (kanal CASH/VA/QRIS, nominal sen).

### 5.2 H-02 Detail Tagihan
- Header: nomor, siswa (tautan ke detail siswa), status, total/dibayar/sisa.
- Tab: **Item** (`GET /invoicing/{id}/ledger`), **Pembayaran** (riwayat `mod_invoice_payments`, target endpoint), **Penyesuaian** (void/credit note + status approval), **Riwayat** (audit).
- Tombol: Bayar, Void, Credit note, Cetak tagihan/kuitansi.

### 5.3 H-06 Portal Wali
- Daftar tagihan semua anak (kolom: anak, nomor, total, sisa, status, jatuh tempo); tombol **Bayar** (VA/QRIS/dompet) bila kanal tersedia.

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
| Kanal | `channel` | pilihan CASH/VA/QRIS/WALLET | ya | `INVALID_CHANNEL` | Ada (UI tanpa WALLET) |
| Jumlah | `amount_minor` | `MoneyInput`, default = sisa | ya | > 0 (`INVALID_PAYMENT`); ≤ sisa; tagihan tidak VOID/CREDITED (`INVOICE_NOT_PAYABLE`); belum lunas (`ALREADY_PAID`) | Ada |
| Referensi | `reference` | teks (no. transaksi bank/QRIS) | wajib untuk VA/QRIS (target) | maks 120 | Ada (opsional) |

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
| A-07 | Tagihan saya (portal) | H-06 | `PortalSelf` | — | `GET /portal/invoicing` | tagihan anak | Ada (API) / Belum (UI) |
| A-08 | Detail | H-02 | `FinanceRead` | — | target `GET /invoicing/{id}` | detail lengkap | Belum |
| A-09 | Riwayat pembayaran | H-02 | `FinanceRead` | — | target, belum ada di kode: `GET /invoicing/{id}/payments` | daftar pembayaran | Belum |
| A-09b | Kanal pembayaran | — | `FinanceRead` | — | `GET /invoicing/payment-channels` | daftar kanal aktif (tunai, transfer, QRIS) | Ada (API) |
| A-10 | Tagihan massal | H-04 | `FinanceWrite` | ringkasan jumlah & total | target, belum ada di kode: `POST /invoicing/bulk` | banyak tagihan | Belum |
| A-11 | Cetak tagihan/kuitansi | H-02 | `FinanceRead` | — | target `GET /invoicing/{id}/pdf` | PDF (bersegel `sign`) | Belum |
| A-12 | Ekspor | H-01 | `FinanceRead` | - | target `GET /invoicing/export` | CSV/XLSX | Belum |
| A-13 | Tagihan induk yayasan | H-01 | `FinanceWrite` (`FOUNDATION_ADMIN`/bendahara yayasan) | ringkasan alokasi | `POST /invoicing/parent-invoices` | tagihan induk + tagihan anak tiap unit; audit `INVOICE_CREATED` | Ada (API) |
| A-14 | Bayar tagihan induk | H-01, H-02 | `FinanceWrite` | ya: nominal pembayaran | `POST /invoicing/parent-invoices/{id}/pay` | pembayaran dipecah ke anak + jurnal tiap unit; audit `PAYMENT_RECORDED` | Ada (API) |
| A-15 | Tagihan penyedia VA/QRIS | H-02 | `FinanceWrite` + kapabilitas `payments.gateway` | ya | `POST /invoicing/{id}/gateway-charge` | baris `mod_invoice_payment_charges` + instruksi pembayaran | Ada (API) |
| A-16 | Callback penyedia | - | tanda tangan HMAC (`X-Payment-Signature`) | - | `POST /api/v1/public/payments/webhook` | catat pembayaran idempoten; audit `PAYMENT_WEBHOOK_RECORDED` | Ada (API) |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Tagihan massal | Pilih sasaran (rombel/tingkat/daftar siswa) → templat item → pratinjau jumlah siswa × total → terbitkan; satu tagihan per siswa; idempoten per (siswa, periode, templat). | Belum |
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
| R-07 | Credit note ≤ jumlah dibayar; dompet refund harus ada. | `CREDIT_EXCEEDS_PAID`, `WALLET_NOT_FOUND` | Ada |
| R-08 | Koreksi tagihan wajib disetujui (`INVOICE_ADJUSTMENT`). | approval + outbox | Ada |
| R-09 | Tagihan tidak boleh dibuat untuk siswa non-aktif. | target | Belum |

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
- **Gateway pembayaran (K-10, T-045):** port netral `PaymentGateway` + adapter `HmacSandboxGateway` (`EDUTREN_PAYMENT_GATEWAY_PROVIDER`, `EDUTREN_PAYMENT_GATEWAY_SECRET`); webhook publik `/api/v1/public/payments/webhook` memverifikasi HMAC SHA-256 atas body mentah, idempoten per `(provider, provider_ref)`, mencatat audit; job harian `invoicing.gateway_reconcile` mengedaluwarsakan charge PENDING > 24 jam. Endpoint charge mensyaratkan modul `payments_gateway` (kapabilitas `payments.gateway`).
- **Tagihan induk yayasan (T-044):** `mod_invoice_allocations` mengikat tagihan induk `FOUNDATION` ke anak `INSTITUTION`; lembaga harus milik yayasan dan siswa berperan `STUDENT` di yayasan. Pembayaran induk idempoten di induk lalu dipecah ke anak; kelebihan alokasi ditolak `ALLOCATION_MISMATCH`.
- **Audit domain:** `INVOICE_CREATED`, `PAYMENT_RECORDED`, `PAYMENT_WEBHOOK_RECORDED`, penerapan penyesuaian; plus audit gateway.
- **Notifikasi (target):** wali — tagihan baru, pengingat jatuh tempo, kuitansi; keuangan — koreksi disetujui/ditolak.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI tanpa detail, void, credit note, riwayat pembayaran; siswa diisi UUID. | Koreksi hanya via API. | P1 | T-110, T-111 |
| G-02 | `GET /invoicing` dan ledger tanpa izin baca khusus. | Data keuangan terbaca semua pengguna login. | P1 | §10 standar |
| G-03 | Tagihan massal, jatuh tempo, pengingat belum ada. | Penerbitan SPP bulanan manual per siswa. | P1 | — |
| G-04 | Adapter gateway baru sandbox HMAC; penyedia PJP berizin BI, VA/QRIS nyata, dan E2E sandbox penyedia belum. | Kanal VA/QRIS belum produksi. | P2 | WP-10.2 (H-05), K-10 |
| G-05 | Jurnal otomatis sudah ada (T-092), tetapi tagihan induk dijurnal per unit; tagihan terbit belum dijurnal piutang. | Buku besar belum memuat piutang saat terbit. | P2 | T-092 |
| G-06 | Kuitansi PDF & laporan piutang belum ada. | Bukti bayar manual. | P2 | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `invoicing` |
| Nama manifest | Invoicing |
| Tier | Inti (core) |
| Kategori | Keuangan (`Finance`) |
| Crate | `mod-invoicing` |
| Prefix API | `/api/v1/invoicing`, `/api/v1/portal/invoicing`, `/api/v1/public` |
| Prasyarat (informasi, tidak ditegakkan) | `students` |
| Peran terkait | `FINANCE` (Keuangan / Tagihan) |
| UI web generik `/modules/invoicing` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 12 / 6 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/invoicing` | `list` | staff | FinanceRead | KeysetQuery | halaman `InvoiceRow` | — | — |
| POST | `/invoicing` | `create` | staff | FinanceWrite | CreateRequest | `InvoiceRow` | domain + gateway | — |
| GET | `/invoicing/export` | `export_invoices` | staff | FinanceRead | KeysetQuery | Response | — | — |
| GET | `/invoicing/payment-channels` | `payment_channels_handler` | staff | FinanceRead | — | `PaymentChannelsDto` | — | — |
| GET | `/invoicing/{id}/ledger` | `ledger` | staff | FinanceRead | path:Uuid | daftar `LedgerRow` | — | — |
| POST | `/invoicing/{id}/pay` | `pay` | staff | FinanceWrite | PayRequest | `InvoiceRow` | domain + gateway | wajib |
| POST | `/invoicing/{id}/void` | `void_invoice` | staff | FinanceWrite | VoidRequest | `Value` | gateway | — |
| POST | `/invoicing/{id}/credit-notes` | `credit_note` | staff | FinanceWrite | CreditNoteRequest | `Value` | gateway | — |
| POST | `/invoicing/{id}/gateway-charge` | `create_gateway_charge` | staff | FinanceWrite | — | `ChargeRow` | gateway | — |
| POST | `/invoicing/parent-invoices` | `create_parent_invoice` | staff | FinanceWrite | — | `ParentInvoiceDto` | gateway | — |
| POST | `/invoicing/parent-invoices/{id}/pay` | `pay_parent_invoice` | staff | FinanceWrite | — | `InvoiceRow` | gateway | wajib |
| GET | `/portal/invoicing` | `portal_list` | portal | PortalSelf; identitas: current_person | KeysetQuery | halaman `InvoiceRow` | — | — |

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

**`PayRequest`** — dipakai `POST /invoicing/{id}/pay`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `channel` | `String` | ya | — |
| `amount_minor` | `i64` | ya | — |
| `reference` | `Option<String>` | tidak | — |

**`VoidRequest`** — dipakai `POST /invoicing/{id}/void`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `reason` | `String` | ya | — |

**`CreditNoteRequest`** — dipakai `POST /invoicing/{id}/credit-notes`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `amount_minor` | `i64` | ya | — |
| `reason` | `String` | ya | — |
| `refund_wallet_id` | `Option<Uuid>` | tidak | Dompet tujuan pengembalian dana; bila kosong dana tidak kembali otomatis. |

### A.4 DTO response

- **`InvoiceRow`**: `id`, `scope_type`, `scope_id`, `invoice_number`, `student_id`, `total_minor`, `paid_minor`, `status`, `channel`?, `created_at`
- **`PaymentChannelsDto`**: `channels`, `unavailable`
- **`LedgerRow`**: `id`, `label`, `amount_minor`
- **`ChargeRow`**: `id`, `invoice_id`, `provider`, `provider_ref`, `channel`, `amount_minor`, `status`, `instructions`?, `created_at`, `paid_at`?
- **`ParentInvoiceDto`**: `invoice`, `allocations`

### A.5 Tabel dan kolom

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
| `status` | `VARCHAR(20)` | ya | 'PENDING' | `PENDING`, `APPLIED`, `REJECTED` | — |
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
| `channel` | `VARCHAR(16)` | ya | — | `VA`, `QRIS` | — |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'PENDING' | `PENDING`, `PAID`, `EXPIRED`, `FAILED` | — |
| `idempotency_key` | `VARCHAR(120)` | ya | — | — | — |
| `created_by_user_id` | `UUID` | ya | — | — | `core_users` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `paid_at` | `TIMESTAMPTZ` | tidak | — | — | — |

Unik: `UNIQUE (scope_id, idempotency_key)`; `UNIQUE (provider, provider_ref)`

**`mod_invoice_payments`** — migrasi `20261210000014_billing_integrity.sql`; RLS: ya; T-040: setiap pembayaran tercatat sebagai baris sendiri; nilai tagihan tidak pernah ditulis absolut lagi. `idempotency_key` mencegah pembayaran ganda untuk tagihan yang sama.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `invoice_id` | `UUID` | ya | — | — | `mod_invoices` |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `channel` | `VARCHAR(20)` | ya | — | `CASH`, `VA`, `QRIS`, `WALLET` | — |
| `reference` | `VARCHAR(120)` | tidak | — | — | — |
| `idempotency_key` | `VARCHAR(120)` | ya | — | — | — |
| `paid_by_user_id` | `UUID` | ya | — | — | `core_users` |
| `paid_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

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

Unik: `UNIQUE (scope_id, invoice_number)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_invoice_adjustments.invoice_id` | `mod_invoices` | `invoicing` | tidak |
| `mod_invoice_adjustments.refund_wallet_id` | `mod_wallets` | `wallet` | ya |
| `mod_invoice_adjustments.approval_id` | `mod_approval_requests` | `approvals` | ya |
| `mod_invoice_adjustments.requested_by_user_id` | `core_users` | `core` | tidak |
| `mod_invoice_allocations.parent_invoice_id` | `mod_invoices` | `invoicing` | tidak |
| `mod_invoice_allocations.child_invoice_id` | `mod_invoices` | `invoicing` | tidak |
| `mod_invoice_ledgers.invoice_id` | `mod_invoices` | `invoicing` | tidak |
| `mod_invoice_payment_charges.invoice_id` | `mod_invoices` | `invoicing` | tidak |
| `mod_invoice_payment_charges.created_by_user_id` | `core_users` | `core` | tidak |
| `mod_invoice_payments.invoice_id` | `mod_invoices` | `invoicing` | tidak |
| `mod_invoice_payments.paid_by_user_id` | `core_users` | `core` | tidak |
| `mod_invoices.student_id` | `mod_students` | `students` | ya |
| `mod_invoices.person_id` | `core_persons` | `core` | tidak |
| `mod_invoices.parent_invoice_id` | `mod_invoices` | `invoicing` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ADJUSTMENT_PENDING` | — | Tagihan ini masih punya penyesuaian yang menunggu keputusan. | POST /invoicing/{id}/credit-notes; POST /invoicing/{id}/void |
| `ALREADY_PAID` | — | Tagihan sudah lunas. | POST /invoicing/{id}/pay |
| `CREDIT_EXCEEDS_PAID` | — | Credit note melebihi jumlah yang sudah dibayar. | POST /invoicing/{id}/credit-notes |
| `CREDIT_NOTE_REQUIRED` | BR-FIN-01 | Tagihan yang sudah dibayar hanya dapat dikoreksi lewat credit note. | POST /invoicing/{id}/void |
| `EMPTY_INVOICE` | — | Tagihan harus punya item. | POST /invoicing |
| `INVALID_CHANNEL` | — | Kanal harus CASH, VA, QRIS, atau WALLET. | POST /invoicing/{id}/pay |
| `INVALID_CREDIT_AMOUNT` | — | Jumlah credit note harus positif. | POST /invoicing/{id}/credit-notes |
| `INVALID_IDEMPOTENCY_KEY` | — | Idempotency-Key wajib 1-120 karakter. | POST /invoicing/{id}/pay |
| `INVALID_INVOICE_ITEM` | — | Setiap item harus punya label dan jumlah positif. | POST /invoicing |
| `INVALID_PAYMENT` | — | Jumlah pembayaran harus positif. | POST /invoicing/{id}/pay |
| `INVOICE_NOT_FOUND` | — | Tagihan tidak ditemukan. | GET /invoicing/{id}/ledger; POST /invoicing; POST /invoicing/{id}/credit-notes; POST /invoicing/{id}/pay; POST /invoicing/{id}/void |
| `INVOICE_NOT_PAYABLE` | — | Tagihan yang dibatalkan atau dikreditkan tidak dapat dibayar. | POST /invoicing/{id}/pay |
| `INVOICE_NOT_VOIDABLE` | BR-FIN-01 | Status tagihan ini tidak dapat dibatalkan. | POST /invoicing/{id}/void |
| `REASON_REQUIRED` | — | Alasan pembatalan wajib diisi. | POST /invoicing/{id}/credit-notes; POST /invoicing/{id}/void |
| `STUDENT_NOT_FOUND` | — | Siswa tidak ditemukan. | POST /invoicing |
| `WALLET_NOT_FOUND` | — | Dompet pengembalian tidak ditemukan. | POST /invoicing/{id}/credit-notes |

### A.8 Konfigurasi UI web generik

Judul: **Tagihan** — layar `/invoicing/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `tagihan` | Tagihan | `mod_invoices` | ya |
| `tagihan-massal` | Tagihan massal | `mod_invoices` | ya |
| `pembayaran` | Pembayaran | `mod_invoice_payments` | ya |
| `penyesuaian` | Void & credit note | `mod_invoice_adjustments` | ya |
| `rincian` | Rincian tagihan | `mod_invoice_ledgers` | tidak (tab anak/tautan) |

<!-- AUTO:END -->
