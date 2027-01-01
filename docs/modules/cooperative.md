# Koperasi & Unit Usaha — `cooperative`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `cooperative` |
| Nama tampil | Koperasi & Unit Usaha |
| Tier / kategori | Plugin / Keuangan |
| Prefix API | `/api/v1/cooperative` |
| Crate | `mod-services` |
| Skema data | `m_cooperative` |
| Menu | Plugin › Keuangan › Koperasi & Unit Usaha |
| Prasyarat | — |
| Status implementasi | Backend dan UI web generik tersedia. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Mengelola anggota koperasi, simpanan pokok/wajib/sukarela, dan pinjaman anggota.

**Termasuk.** Anggota, saldo anggota, simpanan masuk/keluar, pinjaman dan angsurannya.

**Tidak termasuk.** Kasir toko koperasi (`pos`), stok (`inventory`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Anggota | Nomor anggota unik per lembaga. | Ada |
| F-02 | Simpanan | Pokok/wajib/sukarela; pokok dan wajib terkunci selama anggota aktif. | Ada |
| F-03 | Pinjaman | Pokok, tenor, bayar angsuran. | Ada |
| F-04 | Saldo anggota | Saldo per jenis simpanan dan sisa pinjaman. | Ada |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Pinjaman anggota | `kop_loans` | Pinjaman anggota | `ACTIVE`, `PAID_OFF`, `WRITTEN_OFF` |
| Anggota koperasi | `kop_members` | Anggota koperasi | `ACTIVE`, `INACTIVE` |
| Mutasi simpanan anggota (setor dan tarik) | `kop_savings` | Mutasi simpanan anggota (setor dan tarik) | — |

Relasi: `kop_loans.member_id` → `kop_members`; `kop_members.person_id` → `core_persons`; `kop_savings.member_id` → `kop_members`. Rujukan ke modul lain memakai kolom rujukan tanpa FK lintas modul.

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/cooperative/members` (Anggota) | daftar + form | `kop_members` |
| H-02 | `/modules/cooperative/savings` (Simpanan) | daftar + form | `kop_savings` |
| H-03 | `/modules/cooperative/loans` (Pinjaman) | daftar + form | `kop_loans` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_cooperative_member | `POST /cooperative/members` | `member_no` (wajib), `full_name` (wajib), `joined_on` (wajib), `person_id` | `MEMBER_EXISTS`, `ROW_NOT_FOUND` | Ada (API) |
| FM-02 create_cooperative_saving | `POST /cooperative/savings` | `member_id` (wajib), `saving_kind` (wajib), `direction` (wajib), `amount_minor` (wajib), `recorded_on` (wajib), `note` | `INVALID_SAVING_KIND`, `INVALID_DIRECTION`, `MEMBER_NOT_FOUND`, `SAVING_LOCKED`, `INSUFFICIENT_SAVINGS`, `ROW_NOT_FOUND` | Ada (API) |
| FM-03 create_cooperative_loan | `POST /cooperative/loans` | `member_id` (wajib), `principal_minor` (wajib), `tenor_months` (wajib), `disbursed_on` (wajib) | `INVALID_TENOR`, `MEMBER_NOT_ACTIVE`, `ROW_NOT_FOUND` | Ada (API) |
| FM-04 pay_cooperative_loan | `POST /cooperative/loans/{id}/pay` | `amount_minor` (wajib) | `LOAN_NOT_FOUND`, `LOAN_NOT_ACTIVE`, `ROW_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list cooperative members | `FinanceRead` + `StoreManage` | `GET /cooperative/members` | Ada (API) |
| A-02 | create cooperative member | `StoreManage` | `POST /cooperative/members` | Ada (API) |
| A-03 | cooperative member balance | `FinanceRead` + `StoreManage` | `GET /cooperative/members/{id}/balance` | Ada (API) |
| A-04 | list cooperative savings | `FinanceRead` + `StoreManage` | `GET /cooperative/savings` | Ada (API) |
| A-05 | create cooperative saving | `StoreManage` | `POST /cooperative/savings` | Ada (API) |
| A-06 | list cooperative loans | `FinanceRead` + `StoreManage` | `GET /cooperative/loans` | Ada (API) |
| A-07 | create cooperative loan | `StoreManage` | `POST /cooperative/loans` | Ada (API) |
| A-08 | pay cooperative loan | `StoreManage` | `POST /cooperative/loans/{id}/pay` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `kop_loans` | Ada | Ada | status/aksi | Belum (arsip lewat status) |
| `kop_members` | Ada | Ada | — | Belum (arsip lewat status) |
| `kop_savings` | Ada | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Pinjaman: ACTIVE → PAID_OFF (otomatis) atau WRITTEN_OFF.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Simpanan pokok dan wajib hanya bisa ditarik setelah keanggotaan berakhir. | `SAVING_LOCKED` | Ada |
| R-02 | Penarikan tidak melebihi saldo. | `INSUFFICIENT_SAVINGS` | Ada |
| R-03 | Bayar pinjaman tidak melebihi sisa. | `OVERPAYMENT` | Ada |

## 12. Hak Akses

Izin yang dipakai: `FinanceRead`, `StoreManage`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Anggota dirujuk lewat `core_persons`. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Bagi hasil (SHU) belum ada. | SHU dihitung di luar aplikasi. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `cooperative` |
| Nama manifest | Koperasi & Unit Usaha |
| Tier | Plugin |
| Kategori | Keuangan (`Finance`) |
| Crate | `mod-services` |
| Prefix API | `/api/v1/cooperative` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/cooperative` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 8 / 3 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/cooperative/members` | `list_cooperative_members` | staff | FinanceRead + StoreManage | ListQuery | halaman `Value` | — | — |
| POST | `/cooperative/members` | `create_cooperative_member` | staff | StoreManage | MemberRequest | `Value` | gateway | — |
| GET | `/cooperative/members/{id}/balance` | `cooperative_member_balance` | staff | FinanceRead + StoreManage | path:Uuid | `Value` | — | — |
| GET | `/cooperative/savings` | `list_cooperative_savings` | staff | FinanceRead + StoreManage | ListQuery | halaman `Value` | — | — |
| POST | `/cooperative/savings` | `create_cooperative_saving` | staff | StoreManage | SavingRequest | `Value` | gateway | — |
| GET | `/cooperative/loans` | `list_cooperative_loans` | staff | FinanceRead + StoreManage | ListQuery | halaman `Value` | — | — |
| POST | `/cooperative/loans` | `create_cooperative_loan` | staff | StoreManage | LoanRequest | `Value` | gateway | — |
| POST | `/cooperative/loans/{id}/pay` | `pay_cooperative_loan` | staff | StoreManage | LoanPaymentRequest | `Value` | gateway | — |

### A.3 DTO request

**`ListQuery`** — dipakai `GET /cooperative/members`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |
| `q` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `parent_id` | `Option<Uuid>` | tidak | — |

**`MemberRequest`** — dipakai `POST /cooperative/members`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `member_no` | `String` | tidak | Left empty, the next member number of the workspace is used. |
| `full_name` | `Option<String>` | tidak | — |
| `joined_on` | `NaiveDate` | ya | — |
| `person_id` | `Option<Uuid>` | tidak | — |

**`SavingRequest`** — dipakai `POST /cooperative/savings`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `member_id` | `Uuid` | ya | — |
| `saving_kind` | `String` | ya | — |
| `direction` | `String` | ya | — |
| `amount_minor` | `i64` | ya | — |
| `recorded_on` | `NaiveDate` | ya | — |
| `note` | `Option<String>` | tidak | — |

**`LoanRequest`** — dipakai `POST /cooperative/loans`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `member_id` | `Uuid` | ya | — |
| `principal_minor` | `i64` | ya | — |
| `tenor_months` | `i32` | ya | — |
| `disbursed_on` | `NaiveDate` | ya | — |

**`LoanPaymentRequest`** — dipakai `POST /cooperative/loans/{id}/pay`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `amount_minor` | `i64` | ya | — |

### A.4 DTO response

_Tidak ada DTO response terstruktur._

### A.5 Tabel dan kolom

**`kop_loans`** — migrasi `20261210000104_module_cooperative.sql`; RLS: ya; Pinjaman anggota.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `member_id` | `UUID` | ya | — | — | `kop_members` |
| `principal_minor` | `BIGINT` | ya | — | — | — |
| `tenor_months` | `INTEGER` | ya | — | — | — |
| `paid_minor` | `BIGINT` | ya | 0 | — | — |
| `disbursed_on` | `DATE` | ya | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `PAID_OFF`, `WRITTEN_OFF` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`kop_members`** — migrasi `20261210000104_module_cooperative.sql`; RLS: ya; Anggota koperasi.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |
| `member_no` | `VARCHAR(40)` | ya | — | — | — |
| `full_name` | `VARCHAR(160)` | ya | — | — | — |
| `joined_on` | `DATE` | ya | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_type, scope_id, member_no)`

**`kop_savings`** — migrasi `20261210000104_module_cooperative.sql`; RLS: ya; Mutasi simpanan anggota (setor dan tarik).

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `member_id` | `UUID` | ya | — | — | `kop_members` |
| `saving_kind` | `VARCHAR(10)` | ya | — | `POKOK`, `WAJIB`, `SUKARELA` | — |
| `direction` | `VARCHAR(3)` | ya | — | `IN`, `OUT` | — |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `recorded_on` | `DATE` | ya | — | — | — |
| `note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `kop_loans.member_id` | `kop_members` | `cooperative` | tidak |
| `kop_members.person_id` | `core_persons` | `core` | tidak |
| `kop_savings.member_id` | `kop_members` | `cooperative` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `INSUFFICIENT_SAVINGS` | — | Saldo simpanan hanya {balance}. | POST /cooperative/savings |
| `INVALID_DIRECTION` | — | Pilih setor atau tarik. | POST /cooperative/savings |
| `INVALID_SAVING_KIND` | — | Jenis simpanan tidak dikenal. | POST /cooperative/savings |
| `INVALID_TENOR` | — | Tenor harus 1 sampai 120 bulan. | POST /cooperative/loans |
| `LOAN_NOT_ACTIVE` | — | Pinjaman ini sudah tidak aktif. | POST /cooperative/loans/{id}/pay |
| `LOAN_NOT_FOUND` | — | Pinjaman tidak ditemukan. | POST /cooperative/loans/{id}/pay |
| `MEMBER_EXISTS` | — | Nomor anggota ini sudah dipakai. | POST /cooperative/members |
| `MEMBER_NOT_ACTIVE` | — | Pinjaman hanya untuk anggota aktif. | POST /cooperative/loans |
| `MEMBER_NOT_FOUND` | — | Anggota tidak ditemukan. | POST /cooperative/savings |
| `ROW_NOT_FOUND` | — | Data tidak ditemukan. | GET /cooperative/members/{id}/balance; POST /cooperative/loans; POST /cooperative/loans/{id}/pay; POST /cooperative/members; POST /cooperative/savings |
| `SAVING_LOCKED` | — | Simpanan pokok dan wajib hanya bisa ditarik setelah keanggotaan berakhir. | POST /cooperative/savings |

### A.8 Konfigurasi UI web generik

Judul: **Koperasi & Unit Usaha** — layar `/cooperative/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `anggota` | Anggota | `kop_members` | ya |
| `simpanan` | Simpanan | `kop_savings` | ya |
| `pinjaman` | Pinjaman | `kop_loans` | ya |

<!-- AUTO:END -->
