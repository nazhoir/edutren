# Klaim Biaya — `expenses`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `expenses` |
| Nama tampil | Klaim Biaya |
| Tier / kategori | Plugin / Keuangan |
| Prefix API | `/api/v1/expenses` |
| Crate | `mod-expenses` |
| Rute web | `/modules/expenses` (daftar), `/modules/expenses/{id}` (target), mobile `expenses.tsx` |
| Menu | Plugin › Keuangan › Klaim Biaya |
| Prasyarat (informasi) | `employees`, `approvals` |
| Peran terkait | — (pengaju = pegawai mana pun lewat `SelfService`; pembayar = keuangan) |
| Status implementasi | Backend: ajukan (dengan hash nota server & deteksi duplikat), daftar, bayar (setelah approval). UI web: generik. Mobile: `expenses.tsx` (foto nota). |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Pegawai mengajukan penggantian biaya operasional dengan nota; klaim disetujui
berjenjang lalu dibayar tunai/transfer atau diganti lewat slip gaji.

**Termasuk.** Pengajuan + nota, deteksi nota ganda (hash berkas & nomor nota), approval
`EXPENSE_CLAIM`, pembayaran, penggantian via payroll, riwayat.

**Tidak termasuk.** Penyimpanan berkas (belum ada object storage; hanya kunci & hash).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Ajukan klaim | Pegawai mengajukan untuk dirinya sendiri (identitas dari token). | Ada | T-016 |
| F-02 | Hash nota di server | Berkas nota (base64) di-hash SHA-256 di server, maks 2 MiB. | Ada | T-105 |
| F-03 | Deteksi duplikat | Hash atau nomor nota sama pada bulan berjalan → tandai `duplicate_of_claim_id` (peringatan, tidak menolak); `receipt_key` sama → ditolak. | Ada | BR-FIN-04 |
| F-04 | Approval | Klaim baru otomatis membuat approval kategori `EXPENSE_CLAIM`; status klaim mengikuti keputusan (outbox). | Ada | T-031 |
| F-05 | Bayar | Bendahara membayar klaim yang disetujui. | Ada | — |
| F-06 | Ganti via payroll | Klaim disetujui dapat diganti lewat slip gaji (`REIMBURSED_IN_PAYROLL`). | Ada | T-033, BR-FIN-03 |
| F-07 | Unggah & pratinjau nota | Unggah foto/PDF nota ke penyimpanan; pratinjau di detail. | Belum (tanpa storage) | — |
| F-08 | Kategori biaya & batas | Kategori (transport, ATK, konsumsi), batas nominal per kategori. | Belum | — |
| F-09 | Detail klaim | Nota, status approval per langkah, peringatan duplikat. | Belum | — |
| F-10 | Swalayan pegawai | "Klaim saya" di portal/mobile. | Sebagian (mobile) | T-112 |

## 4. Entitas dan Relasi

| Entitas | Tabel | Deskripsi | Kunci/unik | Siklus |
|---|---|---|---|---|
| Klaim | `mod_expense_claims` | Klaim satu nota oleh satu pegawai. | PK `id`; indeks hash & nomor nota | `PENDING`, `APPROVED`, `REJECTED`, `PAID`, `REIMBURSED_IN_PAYROLL` |

| Relasi | Ketentuan |
|---|---|
| `employee_id` → `mod_employees` | pegawai milik pengaju (`owns_employee`). |
| `approval_id` → `mod_approval_requests` | dibuat saat pengajuan. |
| `duplicate_of_claim_id` → `mod_expense_claims` | klaim lain dengan nota sama. |
| Dibaca `payroll` | klaim `APPROVED` dijumlahkan ke slip lalu ditandai `REIMBURSED_IN_PAYROLL`. |

```mermaid
erDiagram
    mod_employees ||--o{ mod_expense_claims : pegawai
    mod_approval_requests ||--o| mod_expense_claims : approval_id
    mod_expense_claims ||--o{ mod_expense_claims : duplikat_dari
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/expenses` | list | `FinanceRead` (semua) / pengaju (miliknya) | Sebagian |
| H-02 | `/modules/expenses/{id}` | detail | `FinanceRead` / pengaju | Belum |
| H-03 | drawer "Ajukan Klaim" | form | `SelfService` | Sebagian |
| H-04 | mobile `expenses.tsx` | custom (kamera nota) | `SelfService` | Ada |

**H-01:** tab **Klaim saya** dan **Semua klaim** (keuangan). Cari pegawai/nomor nota; filter status,
rentang tanggal, duplikat. Kolom: Pegawai (nama), Jumlah (Rp), Nota (nomor), Status, Approval
(langkah), Peringatan duplikat (teks "Nota mirip klaim …"), Tanggal. Aksi baris: **Bayar** (status
APPROVED, keuangan), **Lihat**. Kondisi kode: kolom ID pegawai (UUID), jumlah sen, status, ID approval.

**H-02:** header jumlah + status; panel nota (gambar/PDF), panel approval (`ApprovalPanel`),
peringatan duplikat dengan tautan klaim asal, riwayat.

## 6. Form dan Input

### FM-01 Ajukan Klaim — `POST /expenses` (header `Idempotency-Key`)
| Label | Field | Input | Wajib | Validasi | Status |
|---|---|---|---|---|---|
| Pegawai | `employee_id` | otomatis = pegawai milik akun (tidak dapat diganti) | ya | ada (`EMPLOYEE_NOT_FOUND`); milik pengaju (`NOT_YOUR_RECORD`) | Sebagian (UI meminta UUID) |
| Jumlah | `amount_minor` | `MoneyInput` | ya | > 0 (`CLAIM_INCOMPLETE`) | Ada |
| Berkas nota | `receipt_base64` | `FileUploader` (foto/PDF ≤ 2 MiB) | ya (target) | base64 valid (`RECEIPT_INVALID`) | Ada (API) / Belum (UI) |
| Kunci nota | `receipt_key` | otomatis dari unggahan | ya | tidak kosong (`CLAIM_INCOMPLETE`); unik (`DUPLICATE_RECEIPT`) | Sebagian (UI teks) |
| Nomor nota | `receipt_number` | teks | tidak | maks 80 | Ada (API) / Belum (UI) |
| Catatan | `note` | area teks | tidak | — | Ada |
| Kategori biaya | (target) | pilihan | ya (target) | batas kategori | Belum |

## 7. Tombol dan Aksi

| ID | Tombol | Lokasi | Izin | Konfirmasi | Endpoint | Efek | Status |
|---|---|---|---|---|---|---|---|
| A-01 | Lihat klaim | H-01 | `FinanceRead` / pengaju | — | `GET /expenses` | daftar | Ada (tanpa saringan pengaju/izin) |
| A-02 | Ajukan klaim | H-01, mobile | `SelfService` | — | `POST /expenses` | klaim `PENDING` + approval | Ada |
| A-03 | Bayar | H-01, H-02 | `FinanceWrite` | ya: "Bayar klaim Rp X kepada <nama>?" | `POST /expenses/{id}/pay` | `PAID`; audit `CLAIM_PAID` | Ada |
| A-04 | Batalkan klaim | H-02 | pengaju | ya | lewat `POST /approvals/{id}/cancel` + target status `CANCELLED` | — | Sebagian (approval saja) |
| A-05 | Ekspor | H-01 | `FinanceRead` | — | target `GET /expenses/export` | CSV/XLSX | Belum |
| A-06 | Portal pegawai: klaim saya | portal | `PortalSelf` | — | `GET /portal/expenses` | identitas dari token | API Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Bayar massal | Klaim APPROVED terpilih, satu `Idempotency-Key` per klaim; hasil per baris. | Belum |
| B-02 | Ekspor | Rekap per pegawai/kategori/periode. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip | Catatan |
|---|---|---|---|---|---|---|
| Klaim | Ada `POST /expenses` | Ada `GET /expenses` (maks 200) | Belum | Tidak boleh setelah diajukan (ajukan ulang) | **Tidak boleh**; batal lewat approval | status via `POST /expenses/{id}/pay` dan outbox |

## 10. Alur Status

```mermaid
stateDiagram-v2
    [*] --> PENDING: diajukan + approval EXPENSE_CLAIM
    PENDING --> APPROVED: approval disetujui (outbox)
    PENDING --> REJECTED: approval ditolak (outbox)
    APPROVED --> PAID: dibayar bendahara
    APPROVED --> REIMBURSED_IN_PAYROLL: diganti lewat slip gaji
```

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Klaim hanya untuk pegawai milik akun pengaju. | `NOT_YOUR_RECORD` | Ada |
| R-02 | Jumlah positif dan kunci nota wajib. | `CLAIM_INCOMPLETE` | Ada |
| R-03 | Kunci nota yang sama ditolak; hash/nomor sama sebulan ditandai duplikat. | `DUPLICATE_RECEIPT` (BR-FIN-04), `duplicate_of_claim_id` | Ada |
| R-04 | Bayar hanya setelah approval disetujui; tidak dua kali; tidak bila sudah via payroll. | `APPROVAL_REQUIRED`, `ALREADY_PAID`, `REIMBURSED_IN_PAYROLL` (BR-FIN-03) | Ada |
| R-05 | Pengajuan & bayar idempoten. | `Idempotency-Key` wajib | Ada |
| R-06 | Batas nominal per kategori. | target | Belum |

## 12. Hak Akses

| Aksi | Izin | Peran bawaan | Catatan |
|---|---|---|---|
| Ajukan | `SelfService` | semua pegawai | identitas `owns_employee`. |
| Lihat semua | `FinanceRead` (target) | ADMIN, FINANCE, TREASURER | Kode: semua pengguna login melihat semua klaim (G-02). |
| Lihat milik sendiri | `SelfService` | semua | target. |
| Bayar | `FinanceWrite` | ADMIN, FINANCE, TREASURER, CASHIER | — |
| Setujui | peran langkah `EXPENSE_CLAIM` | `INSTITUTION_ADMIN` (bawaan) | lewat `approvals`. |

## 13. Integrasi, Audit, dan Notifikasi

- **Approvals:** kategori `EXPENSE_CLAIM`; `apply_approval_decision` mengubah status klaim.
- **Payroll:** menjumlahkan klaim `APPROVED` ke slip, lalu `REIMBURSED_IN_PAYROLL`.
- **Accounting:** pembayaran klaim (`POST /expenses/{id}/pay`) menjurnal `expense_claim` (debit EXPENSE, kredit CASH) bila pemetaan akun lengkap; klaim yang diganti lewat payroll masuk jurnal `payroll_run` (bruto), bukan jurnal terpisah.
- **Audit:** `CLAIM_PAID`, sinkron approval (`APPROVAL_SYNC`), audit gateway.
- **Notifikasi (target):** pengaju — disetujui/ditolak/dibayar; approver — klaim baru; keuangan — duplikat terdeteksi.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | `GET /expenses` tanpa saringan pengaju/izin baca. | Semua pegawai melihat klaim semua orang. | P1 | §10 standar |
| G-02 | UI meminta UUID pegawai dan kunci nota teks; tidak ada unggah nota. | Pengajuan web sulit dipakai. | P1 | T-110 |
| G-03 | Penyimpanan berkas nota belum ada. | Nota tidak dapat diperiksa approver. | P1 | — |
| G-04 | Detail klaim, kategori biaya, batas nominal belum ada. | Kontrol biaya lemah. | P2 | — |
| G-05 | Jurnal pembayaran klaim sudah ada (T-092); klaim diganti lewat payroll dijurnal sebagai bagian `payroll_run`. | Buku besar sinkron untuk klaim tunai. | Selesai | T-092 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `expenses` |
| Nama manifest | Pengeluaran |
| Tier | Plugin |
| Kategori | Keuangan (`Finance`) |
| Crate | `mod-expenses` |
| Prefix API | `/api/v1/expenses`, `/api/v1/portal/expenses` |
| Prasyarat (informasi, tidak ditegakkan) | `employees`, `approvals` |
| Peran terkait | — |
| UI web generik `/modules/expenses` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/mobile/app/index.tsx` |
| Jumlah endpoint / tabel | 4 / 1 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/expenses` | `list` | staff | FinanceRead | KeysetQuery | halaman `ClaimRow` | — | — |
| POST | `/expenses` | `create_claim` | staff | SelfService; identitas: owns_employee | CreateRequest | `ClaimRow` | gateway | wajib |
| POST | `/expenses/{id}/pay` | `pay` | staff | FinanceWrite | path:Uuid | `ClaimRow` | domain + gateway | wajib |
| GET | `/portal/expenses` | `portal_claims` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | Response | — | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /expenses`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateRequest`** — dipakai `POST /expenses`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `employee_id` | `Uuid` | ya | — |
| `amount_minor` | `i64` | ya | — |
| `receipt_key` | `String` | ya | — |
| `note` | `Option<String>` | tidak | — |
| `receipt_number` | `Option<String>` | tidak | Printed receipt number (optional), compared with other claims (BR-FIN-04). |
| `receipt_base64` | `Option<String>` | tidak | Receipt file content (base64); the SHA-256 is computed on the server, not trusted from the client. |

### A.4 DTO response

- **`ClaimRow`**: `id`, `employee_id`, `amount_minor`, `receipt_key`, `note`?, `status`, `approval_id`?, `receipt_sha256`?, `receipt_number`?, `duplicate_of_claim_id`?, `created_at`

### A.5 Tabel dan kolom

**`mod_expense_claims`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `employee_id` | `UUID` | ya | — | — | `mod_employees` |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `receipt_key` | `TEXT` | ya | — | — | — |
| `note` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'PENDING' | `PENDING`, `APPROVED`, `REJECTED`, `PAID`, `REIMBURSED_IN_PAYROLL` | — |
| `approval_id` | `UUID` | tidak | — | — | `mod_approval_requests` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `receipt_sha256` | `VARCHAR(64)` | tidak | — | — | — |
| `receipt_number` | `VARCHAR(80)` | tidak | — | — | — |
| `duplicate_of_claim_id` | `UUID` | tidak | — | — | `mod_expense_claims` |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_expense_claims.employee_id` | `mod_employees` | `employees` | ya |
| `mod_expense_claims.approval_id` | `mod_approval_requests` | `approvals` | ya |
| `mod_expense_claims.duplicate_of_claim_id` | `mod_expense_claims` | `expenses` | tidak |
| `mod_expense_claims.person_id` | `core_persons` | `core` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ALREADY_PAID` | — | Klaim sudah dibayar. | POST /expenses/{id}/pay |
| `APPROVAL_REQUIRED` | — | Klaim belum disetujui. | POST /expenses/{id}/pay |
| `CLAIM_INCOMPLETE` | — | Jumlah dan kunci nota wajib diisi. | POST /expenses |
| `CLAIM_NOT_FOUND` | — | Klaim tidak ditemukan. | POST /expenses; POST /expenses/{id}/pay |
| `DUPLICATE_RECEIPT` | BR-FIN-04 | Nota dengan kunci atau hash ini sudah pernah diajukan. | POST /expenses |
| `EMPLOYEE_NOT_FOUND` | — | Pegawai tidak ditemukan. | POST /expenses |
| `NOT_YOUR_RECORD` | — | Klaim hanya dapat diajukan untuk pegawai milik akun ini. | POST /expenses |
| `RECEIPT_INVALID` | — | Berkas nota harus base64 yang valid. | POST /expenses |
| `REIMBURSED_IN_PAYROLL` | BR-FIN-03 | Klaim sudah diganti lewat slip gaji. | POST /expenses/{id}/pay |

### A.8 Konfigurasi UI web generik

Judul: **Pengeluaran** — layar `/expenses/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `klaim` | Klaim biaya | `mod_expense_claims` | ya |

<!-- AUTO:END -->
