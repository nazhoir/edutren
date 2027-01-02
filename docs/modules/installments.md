# Cicilan & Tunggakan — `installments`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `installments` |
| Nama tampil | Cicilan & Tunggakan |
| Tier / kategori | Plugin / Keuangan |
| Prefix API | `/api/v1/installments` |
| Crate | `mod-services` |
| Skema data | `m_installments` |
| Menu | Plugin › Keuangan › Cicilan & Tunggakan |
| Prasyarat | `invoicing` |
| Status implementasi | Backend dan UI web generik tersedia; rencana untuk sebuah tagihan dibuat dari halaman tagihannya. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Membagi tagihan menjadi beberapa angsuran dan memantau tunggakan.

**Termasuk.** Rencana cicilan, jadwal angsuran bulanan, pembayaran angsuran, rekap tunggakan.

**Tidak termasuk.** Pembuatan tagihan (`invoicing`), pembayaran online (`payments`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Rencana cicilan | Total, jumlah angsuran 1–60, jatuh tempo pertama. | Ada |
| F-02 | Jadwal angsuran | Dibuat otomatis per bulan; setiap angsuran rupiah bulat, sisa pembagian masuk angsuran terakhir. | Ada |
| F-03 | Bayar angsuran | Tidak boleh melebihi sisa; rencana selesai otomatis. | Ada |
| F-05 | Terhubung ke tagihan | Membayar angsuran mencatat pembayaran tagihannya (kuitansi dan jurnal); membayar tagihan melunasi angsuran paling awal. | Ada |
| F-04 | Tunggakan | Angsuran lewat jatuh tempo yang belum lunas. | Ada |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Rencana cicilan satu tagihan | `ins_plans` | Rencana cicilan satu tagihan | `ACTIVE`, `COMPLETED`, `CANCELLED` |
| Jadwal angsuran per rencana | `ins_schedules` | Jadwal angsuran per rencana | — |

Relasi: `ins_plans.payer_person_id` → `core_persons`; `ins_schedules.plan_id` → `ins_plans`. Rujukan ke modul lain memakai kolom rujukan tanpa FK lintas modul.

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/installments/plans` (Rencana cicilan) | daftar + form | `ins_plans` |
| H-02 | `/modules/installments/schedules` (Jadwal angsuran) | daftar (baca saja) | `ins_schedules` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_installment_plan | `POST /installments` | `title` (wajib), `total_minor` (wajib), `installment_count` (wajib), `first_due_on` (wajib), `invoice_ref` (tagihan di ruang kerja ini; total paling banyak sisa tagihannya), `payer_person_id` (kosong = orang yang ditagih) | `INVALID_INSTALLMENT_COUNT`, `INVALID_AMOUNT`, `INVOICE_NOT_FOUND`, `INVOICE_NOT_PAYABLE`, `PLAN_EXISTS`, `PLAN_ABOVE_INVOICE`, `REFERENCE_NOT_FOUND` | Ada |
| FM-02 set_installment_plan_status | `POST /installments/{id}/status` | `status` (wajib) | `INVALID_STATUS`, `ROW_NOT_FOUND`; saat diaktifkan lagi juga galat tagihan di FM-01 | Ada (API) |
| FM-03 pay_installment | `POST /installments/schedules/{id}/pay` | `amount_minor` (wajib), `channel` (`CASH`, `TRANSFER`, `VA`, `QRIS`; kosong = tunai), `reference` | `INVALID_CHANNEL`, `OVERPAYMENT`, `SCHEDULE_NOT_FOUND`, `PLAN_NOT_ACTIVE`, `ROW_NOT_FOUND` | Ada |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list installment plans | `FinanceRead` | `GET /installments` | Ada (API) |
| A-02 | create installment plan | `FinanceWrite` | `POST /installments` | Ada (API) |
| A-03 | set installment plan status | `FinanceWrite` | `POST /installments/{id}/status` | Ada (API) |
| A-04 | list installment schedules | `FinanceRead` | `GET /installments/schedules` | Ada (API) |
| A-05 | pay installment | `FinanceWrite` | `POST /installments/schedules/{id}/pay` | Ada (API) |
| A-06 | installment arrears | `FinanceRead` | `GET /installments/arrears` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `ins_plans` | Ada | Ada | status/aksi | Belum (arsip lewat status) |
| `ins_schedules` | Ada | Ada | status/aksi | Belum (arsip lewat status) |

## 10. Alur Status

Rencana: ACTIVE → COMPLETED (otomatis saat lunas) atau CANCELLED (juga otomatis saat tagihannya dibatalkan atau dikoreksi penuh). COMPLETED kembali ACTIVE bila uang tagihannya dikembalikan.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Jumlah angsuran 1–60. | `INVALID_INSTALLMENT_COUNT` | Ada |
| R-02 | Pembayaran tidak melebihi sisa angsuran. | `OVERPAYMENT` | Ada |
| R-03 | Rencana nonaktif tidak bisa dibayar. | `PLAN_NOT_ACTIVE` | Ada |
| R-04 | Satu tagihan hanya punya satu rencana aktif, dan totalnya paling banyak sisa tagihan. | `PLAN_EXISTS`, `PLAN_ABOVE_INVOICE` | Ada |
| R-05 | Jadwal tidak pernah meminta lebih dari sisa tagihannya. | trigger `trg_ins_follow_bill` | Ada |

## 12. Hak Akses

Izin yang dipakai: `FinanceRead`, `FinanceWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Tagihan dirujuk lewat `invoice_ref` tanpa FK lintas modul. Modul ini membaca dan membayar tagihan lewat `BillPort` (`edutren-core/src/ports.rs`); perubahan pada tagihan diteruskan ke jadwal oleh trigger `m_installments.ins_follow_bill`. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| — | Tidak ada gap terbuka. | — | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `installments` |
| Nama manifest | Cicilan & Tunggakan |
| Tier | Plugin |
| Kategori | Keuangan (`Finance`) |
| Crate | `mod-services` |
| Prefix API | `/api/v1/installments` |
| Prasyarat (informasi, tidak ditegakkan) | `invoicing` |
| Peran terkait | — |
| UI web generik `/modules/installments` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 6 / 2 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/installments` | `list_installment_plans` | staff | FinanceRead | ListQuery | halaman `Value` | — | — |
| POST | `/installments` | `create_installment_plan` | staff | FinanceWrite | PlanRequest | `Value` | gateway | — |
| POST | `/installments/{id}/status` | `set_installment_plan_status` | staff | FinanceWrite | StatusRequest | `Value` | gateway | — |
| GET | `/installments/schedules` | `list_installment_schedules` | staff | FinanceRead | ListQuery | halaman `Value` | — | — |
| POST | `/installments/schedules/{id}/pay` | `pay_installment` | staff | FinanceWrite | PayRequest | `Value` | gateway | — |
| GET | `/installments/arrears` | `installment_arrears` | staff | FinanceRead | — | `Value` | — | — |

### A.3 DTO request

**`ListQuery`** — dipakai `GET /installments`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |
| `q` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `parent_id` | `Option<Uuid>` | tidak | — |

**`PlanRequest`** — dipakai `POST /installments`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `total_minor` | `i64` | ya | — |
| `installment_count` | `i32` | ya | — |
| `first_due_on` | `NaiveDate` | ya | — |
| `invoice_ref` | `Option<Uuid>` | tidak | — |
| `payer_person_id` | `Option<Uuid>` | tidak | — |

**`StatusRequest`** — dipakai `POST /installments/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`PayRequest`** — dipakai `POST /installments/schedules/{id}/pay`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `amount_minor` | `i64` | ya | — |
| `channel` | `Option<String>` | tidak | How it was paid; cash when left out. |
| `reference` | `Option<String>` | tidak | — |
| `proof_file_key` | `Option<String>` | tidak | Required for a transfer: `file:<id>` of its picture or receipt. |

### A.4 DTO response

_Tidak ada DTO response terstruktur._

### A.5 Tabel dan kolom

**`ins_plans`** — migrasi `20261210000101_module_installments.sql`; RLS: ya; Rencana cicilan satu tagihan.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `invoice_ref` | `UUID` | tidak | — | — | — |
| `payer_person_id` | `UUID` | tidak | — | — | `core_persons` |
| `title` | `VARCHAR(200)` | ya | — | — | — |
| `total_minor` | `BIGINT` | ya | — | — | — |
| `installment_count` | `INTEGER` | ya | — | — | — |
| `first_due_on` | `DATE` | ya | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `COMPLETED`, `CANCELLED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`ins_schedules`** — migrasi `20261210000101_module_installments.sql`; RLS: ya; Jadwal angsuran per rencana.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `plan_id` | `UUID` | ya | — | — | `ins_plans` |
| `seq` | `INTEGER` | ya | — | — | — |
| `due_on` | `DATE` | ya | — | — | — |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `paid_minor` | `BIGINT` | ya | 0 | — | — |
| `paid_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `channel` | `VARCHAR(20)` | tidak | — | — | — |
| `reference` | `VARCHAR(120)` | tidak | — | — | — |
| `proof_file_key` | `VARCHAR(120)` | tidak | — | — | — |

Unik: `UNIQUE (plan_id, seq)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `ins_plans.payer_person_id` | `core_persons` | `core` | tidak |
| `ins_schedules.plan_id` | `ins_plans` | `installments` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `INVALID_AMOUNT` | — | Total terlalu kecil untuk dibagi ke semua angsuran. | POST /installments |
| `INVALID_CHANNEL` | — | Kanal harus CASH, TRANSFER, VA, atau QRIS. Untuk membayar dari dompet, buka tagihannya. | POST /installments/schedules/{id}/pay |
| `INVALID_INSTALLMENT_COUNT` | — | Jumlah angsuran harus 1 sampai 60. | POST /installments |
| `INVALID_STATUS` | — | Status tidak dikenal. Pilihan: {}. | POST /installments/{id}/status |
| `INVOICE_NOT_FOUND` | — | Tagihan ini tidak ditemukan. | POST /installments; POST /installments/{id}/status |
| `INVOICE_NOT_PAYABLE` | — | Tagihan ini sudah lunas atau dibatalkan, jadi tidak bisa dicicil. | POST /installments; POST /installments/{id}/status |
| `PLAN_ABOVE_INVOICE` | — | Sisa tagihan hanya {}. | POST /installments; POST /installments/{id}/status |
| `PLAN_EXISTS` | — | Tagihan ini sudah dicicil lewat rencana \ | POST /installments; POST /installments/{id}/status |
| `PLAN_NOT_ACTIVE` | — | Rencana cicilan ini tidak aktif. | POST /installments/schedules/{id}/pay |
| `ROW_NOT_FOUND` | — | Data tidak ditemukan. | POST /installments; POST /installments/schedules/{id}/pay; POST /installments/{id}/status |
| `SCHEDULE_NOT_FOUND` | — | Angsuran tidak ditemukan. | POST /installments/schedules/{id}/pay |

### A.8 Konfigurasi UI web generik

Judul: **Cicilan & Tunggakan** — layar `/installments/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `rencana` | Rencana cicilan | `ins_plans` | ya |
| `angsuran` | Jadwal angsuran | `ins_schedules` | ya |

<!-- AUTO:END -->
