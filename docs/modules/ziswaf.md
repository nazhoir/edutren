# ZISWAF & Donasi — `ziswaf`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `ziswaf` |
| Nama tampil | ZISWAF & Donasi |
| Tier / kategori | Plugin / Keuangan |
| Prefix API | `/api/v1/ziswaf` |
| Crate | `mod-services` |
| Skema data | `m_ziswaf` |
| Menu | Plugin › Keuangan › ZISWAF & Donasi |
| Prasyarat | — |
| Status implementasi | Backend dan UI web generik tersedia. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Mencatat penerimaan dan penyaluran zakat, infak, sedekah, wakaf, dan donasi per program.

**Termasuk.** Program dana, penerimaan, penyaluran, laporan saldo per program.

**Tidak termasuk.** Keuangan umum dan jurnal (`accounting`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Program | Jenis dana dan target. | Ada |
| F-02 | Penerimaan | Donatur, jumlah, metode. | Ada |
| F-03 | Penyaluran | Penerima manfaat dan jumlah. | Ada |
| F-04 | Laporan | Saldo per program. | Ada |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Penyaluran dana per program | `zis_distributions` | Penyaluran dana per program | — |
| Program penghimpunan dana | `zis_programs` | Program penghimpunan dana | `ACTIVE`, `CLOSED` |
| Penerimaan dana per program | `zis_receipts` | Penerimaan dana per program | — |

Relasi: `zis_distributions.program_id` → `zis_programs`; `zis_receipts.program_id` → `zis_programs`. Rujukan ke modul lain memakai kolom rujukan tanpa FK lintas modul.

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/ziswaf/programs` (Program) | daftar + form | `zis_programs` |
| H-02 | `/modules/ziswaf/receipts` (Penerimaan) | daftar + form | `zis_receipts` |
| H-03 | `/modules/ziswaf/placement` (Penyaluran) | daftar + form | `zis_distributions` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_ziswaf_program | `POST /ziswaf/programs` | `name` (wajib), `fund_kind` (wajib), `target_minor`, `description` | `INVALID_FUND_KIND`, `INVALID_AMOUNT`, `ROW_NOT_FOUND` | Ada (API) |
| FM-02 set_ziswaf_program_status | `POST /ziswaf/programs/{id}/status` | `status` (wajib) | `INVALID_STATUS`, `ROW_NOT_FOUND` | Ada (API) |
| FM-03 create_ziswaf_receipt | `POST /ziswaf/receipts` | `program_id` (wajib), `donor_name` (wajib), `donor_phone`, `amount_minor` (wajib), `received_on` (wajib), `method`, `note` | `INVALID_METHOD`, `PROGRAM_CLOSED`, `ROW_NOT_FOUND`, `PROGRAM_NOT_FOUND` | Ada (API) |
| FM-04 create_ziswaf_distribution | `POST /ziswaf/distributions` | `program_id` (wajib), `recipient_name` (wajib), `amount_minor` (wajib), `distributed_on` (wajib), `note` | `INSUFFICIENT_FUNDS`, `ROW_NOT_FOUND`, `PROGRAM_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list ziswaf programs | `FinanceRead` | `GET /ziswaf/programs` | Ada (API) |
| A-02 | create ziswaf program | `FinanceWrite` | `POST /ziswaf/programs` | Ada (API) |
| A-03 | set ziswaf program status | `FinanceWrite` | `POST /ziswaf/programs/{id}/status` | Ada (API) |
| A-04 | list ziswaf receipts | `FinanceRead` | `GET /ziswaf/receipts` | Ada (API) |
| A-05 | create ziswaf receipt | `FinanceWrite` | `POST /ziswaf/receipts` | Ada (API) |
| A-06 | list ziswaf distributions | `FinanceRead` | `GET /ziswaf/distributions` | Ada (API) |
| A-07 | create ziswaf distribution | `FinanceWrite` | `POST /ziswaf/distributions` | Ada (API) |
| A-08 | ziswaf report | `FinanceRead` | `GET /ziswaf/report` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `zis_distributions` | Ada | Ada | — | Belum (arsip lewat status) |
| `zis_programs` | Ada | Ada | — | Belum (arsip lewat status) |
| `zis_receipts` | Ada | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Program: ACTIVE → CLOSED.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Penyaluran tidak melebihi saldo program. | `INSUFFICIENT_FUNDS` | Ada |
| R-02 | Program tutup tidak menerima dana. | `PROGRAM_CLOSED` | Ada |

## 12. Hak Akses

Izin yang dipakai: `FinanceRead`, `FinanceWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Jurnal ke akuntansi (target) lewat peristiwa. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Kuitansi donatur belum dicetak. | Bukti terima manual. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `ziswaf` |
| Nama manifest | ZISWAF & Donasi |
| Tier | Plugin |
| Kategori | Keuangan (`Finance`) |
| Crate | `mod-services` |
| Prefix API | `/api/v1/ziswaf` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/ziswaf` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 8 / 3 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/ziswaf/programs` | `list_ziswaf_programs` | staff | FinanceRead | ListQuery | halaman `Value` | — | — |
| POST | `/ziswaf/programs` | `create_ziswaf_program` | staff | FinanceWrite | ProgramRequest | `Value` | gateway | — |
| POST | `/ziswaf/programs/{id}/status` | `set_ziswaf_program_status` | staff | FinanceWrite | StatusRequest | `Value` | gateway | — |
| GET | `/ziswaf/receipts` | `list_ziswaf_receipts` | staff | FinanceRead | ListQuery | halaman `Value` | — | — |
| POST | `/ziswaf/receipts` | `create_ziswaf_receipt` | staff | FinanceWrite | ReceiptRequest | `Value` | gateway | — |
| GET | `/ziswaf/distributions` | `list_ziswaf_distributions` | staff | FinanceRead | ListQuery | halaman `Value` | — | — |
| POST | `/ziswaf/distributions` | `create_ziswaf_distribution` | staff | FinanceWrite | DistributionRequest | `Value` | gateway | — |
| GET | `/ziswaf/report` | `ziswaf_report` | staff | FinanceRead | — | `Value` | — | — |

### A.3 DTO request

**`ListQuery`** — dipakai `GET /ziswaf/programs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |
| `q` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `parent_id` | `Option<Uuid>` | tidak | — |

**`ProgramRequest`** — dipakai `POST /ziswaf/programs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `fund_kind` | `String` | ya | — |
| `target_minor` | `Option<i64>` | tidak | — |
| `description` | `Option<String>` | tidak | — |

**`StatusRequest`** — dipakai `POST /ziswaf/programs/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`ReceiptRequest`** — dipakai `POST /ziswaf/receipts`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `program_id` | `Uuid` | ya | — |
| `donor_name` | `String` | ya | — |
| `donor_phone` | `Option<String>` | tidak | — |
| `amount_minor` | `i64` | ya | — |
| `received_on` | `NaiveDate` | ya | — |
| `method` | `Option<String>` | tidak | — |
| `note` | `Option<String>` | tidak | — |

**`DistributionRequest`** — dipakai `POST /ziswaf/distributions`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `program_id` | `Uuid` | ya | — |
| `recipient_name` | `String` | ya | — |
| `amount_minor` | `i64` | ya | — |
| `distributed_on` | `NaiveDate` | ya | — |
| `note` | `Option<String>` | tidak | — |

### A.4 DTO response

_Tidak ada DTO response terstruktur._

### A.5 Tabel dan kolom

**`zis_distributions`** — migrasi `20261210000103_module_ziswaf.sql`; RLS: ya; Penyaluran dana per program.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `program_id` | `UUID` | ya | — | — | `zis_programs` |
| `recipient_name` | `VARCHAR(160)` | ya | — | — | — |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `distributed_on` | `DATE` | ya | — | — | — |
| `note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`zis_programs`** — migrasi `20261210000103_module_ziswaf.sql`; RLS: ya; Program penghimpunan dana.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `fund_kind` | `VARCHAR(12)` | ya | — | `ZAKAT`, `INFAK`, `SEDEKAH`, `WAKAF`, `DONASI` | — |
| `target_minor` | `BIGINT` | tidak | — | — | — |
| `description` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `CLOSED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`zis_receipts`** — migrasi `20261210000103_module_ziswaf.sql`; RLS: ya; Penerimaan dana per program.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `program_id` | `UUID` | ya | — | — | `zis_programs` |
| `donor_name` | `VARCHAR(160)` | ya | — | — | — |
| `donor_phone` | `VARCHAR(32)` | tidak | — | — | — |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `received_on` | `DATE` | ya | — | — | — |
| `method` | `VARCHAR(12)` | ya | 'CASH' | `CASH`, `TRANSFER`, `QRIS`, `OTHER` | — |
| `note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `zis_distributions.program_id` | `zis_programs` | `ziswaf` | tidak |
| `zis_receipts.program_id` | `zis_programs` | `ziswaf` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `INSUFFICIENT_FUNDS` | — | Saldo program hanya {balance}. | POST /ziswaf/distributions |
| `INVALID_AMOUNT` | — | Target harus lebih dari nol. | POST /ziswaf/programs |
| `INVALID_FUND_KIND` | — | Jenis dana tidak dikenal. | POST /ziswaf/programs |
| `INVALID_METHOD` | — | Cara bayar tidak dikenal. | POST /ziswaf/receipts |
| `INVALID_STATUS` | — | Status tidak dikenal. Pilihan: {}. | POST /ziswaf/programs/{id}/status |
| `PROGRAM_CLOSED` | — | Program ini sudah ditutup. | POST /ziswaf/receipts |
| `PROGRAM_NOT_FOUND` | — | Program tidak ditemukan. | POST /ziswaf/distributions; POST /ziswaf/receipts |
| `ROW_NOT_FOUND` | — | Data tidak ditemukan. | POST /ziswaf/distributions; POST /ziswaf/programs; POST /ziswaf/programs/{id}/status; POST /ziswaf/receipts |

### A.8 Konfigurasi UI web generik

Judul: **ZISWAF & Donasi** — layar `/ziswaf/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `program` | Program | `zis_programs` | ya |
| `penerimaan` | Penerimaan | `zis_receipts` | ya |
| `penyaluran` | Penyaluran | `zis_distributions` | ya |

<!-- AUTO:END -->
