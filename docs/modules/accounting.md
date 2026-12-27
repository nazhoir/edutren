# Akuntansi — `accounting`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `accounting` |
| Nama tampil | Akuntansi |
| Tier / kategori | Plugin / Keuangan |
| Prefix API | `/api/v1/accounting` |
| Crate | `mod-accounting` |
| Rute web | `/modules/accounting/accounts` (bagan akun), `/modules/accounting/journals`, `/modules/accounting/budgets`, `/modules/accounting/reports` (custom `accounting/reports`); blok "Balik Jurnal" di `/operasional` |
| Menu | Plugin › Keuangan › Akuntansi |
| Prasyarat (informasi) | `invoicing` |
| Peran terkait | `TREASURER` (bendahara) |
| Status implementasi | Backend: akun, jurnal berpasangan (double entry) + pembalikan, anggaran RAPBS/RKAS, pemetaan akun otomatis + mesin jurnal idempoten (`mod_journal_sources`). UI web: generik (akun saja) + blok Balik Jurnal di `/operasional`. Mobile: `operasional.tsx`. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Buku besar lembaga/yayasan sesuai ISAK 35 dan SAK EP: bagan akun, jurnal umum
berpasangan, pembalikan jurnal, anggaran (RAPBS/RKAS), dan laporan keuangan.

**Pengguna.** Bendahara/akuntan (jurnal, anggaran), kepala/yayasan (laporan), auditor (baca).

**Termasuk.** Akun, jurnal + baris, pembalikan, anggaran per periode, laporan (neraca, aktivitas,
arus kas, buku besar, neraca saldo), tutup buku, jurnal otomatis dari modul keuangan lain, SPJ BOS.

**Tidak termasuk.** Penerbitan tagihan (`invoicing`), klaim (`expenses`), gaji (`payroll`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Bagan akun | Kode unik per ruang kerja, kategori ASSET/LIABILITY/EQUITY/REVENUE/EXPENSE. | Ada | FR-FIN-01 |
| F-02 | Jurnal berpasangan | ≥ 2 baris; total debit = total kredit; nomor jurnal unik. | Ada | FR-FIN-02 |
| F-03 | Pembalikan jurnal | Jurnal balik menautkan `reverses_journal_id`/`reversed_by_journal_id`; satu kali saja. | Ada | BR-FIN-01 |
| F-04 | Anggaran RAPBS/RKAS | Nama + periode + nominal; unik per nama-periode. | Sebagian (total saja, tanpa rincian akun) | FR-FIN-03 |
| F-05 | Hierarki akun | Akun induk/anak, akun kontrol, nomor berjenjang (1-1100). | Belum | ISAK 35 |
| F-06 | Dimensi dana | Dana terikat/tidak terikat (ISAK 35), unit/lembaga, program. | Belum | ISAK 35 |
| F-07 | Laporan keuangan | Neraca (posisi keuangan), laporan penghasilan komprehensif/aktivitas, arus kas, buku besar, neraca saldo. | Belum | FR-FIN-04 |
| F-08 | Tutup buku | Kunci periode; jurnal di periode terkunci ditolak. | Belum | — |
| F-09 | Jurnal otomatis | Mesin jurnal `edutren-shared::journal` idempoten per `(scope_type, scope_id, source_type, source_id)`; kunci pemetaan `CASH`, `WALLET_LIABILITY`, `REVENUE`, `EXPENSE`, `SALARY_EXPENSE`, `SALARY_PAYABLE`, `TAX_PAYABLE`; dilewati (`Ok(None)`) bila pemetaan belum lengkap. | Ada | T-092 |
| F-10 | Realisasi anggaran | Bandingkan anggaran vs realisasi per akun. | Belum | — |
| F-11 | SPJ BOS | Format ARKAS/ERKAM. | Belum | 00 REFERENCE/05 |
| F-12 | Detail jurnal | Baris jurnal, jurnal balik terkait. | Belum (API daftar tidak memuat baris) | — |

## 4. Entitas dan Relasi

### 4.1 Entitas

| Entitas | Tabel | Deskripsi | Kunci/unik | Siklus |
|---|---|---|---|---|
| Akun | `mod_accounts` | Bagan akun. | unik `(scope_id, code)` | — |
| Jurnal | `mod_journals` | Kepala jurnal (nomor, deskripsi). | unik `(scope_id, journal_number)` | `status` default `POSTED` (tanpa CHECK); dibalik lewat tautan |
| Baris jurnal | `mod_journal_lines` | Debit/kredit per akun (sen). | — | tetap |
| Anggaran | `mod_budgets` | RAPBS/RKAS per periode. | unik `(scope_id, name, period)` | - |
| Sumber jurnal | `mod_journal_sources` | Penautan satu sumber transaksi (mis. pembayaran, klaim, slip gaji) ke satu jurnal; idempoten. | unik `(scope_type, scope_id, source_type, source_id)` | tetap |
| Pemetaan akun | `mod_journal_account_mappings` | Pemetaan kunci akun (`CASH` dst.) ke `mod_accounts` per ruang kerja. | unik `(scope_id, mapping_key)` | dapat diubah |

### 4.2 Relasi

| Relasi | Ketentuan |
|---|---|
| `mod_journal_lines.journal_id` → `mod_journals`; `.account_id` → `mod_accounts` | baris tidak berdiri sendiri. |
| `mod_journals.reverses_journal_id` / `reversed_by_journal_id` → `mod_journals` | pasangan pembalikan satu-ke-satu. |
| `mod_journal_sources.journal_id` → `mod_journals` | penautan sumber otomatis ke jurnal; satu sumber satu jurnal. |
| `mod_journal_account_mappings.account_id` → `mod_accounts` | akun harus di ruang kerja yang sama. |

```mermaid
erDiagram
    mod_journals ||--|{ mod_journal_lines : baris
    mod_accounts ||--o{ mod_journal_lines : akun
    mod_journals ||--o| mod_journals : dibalik_oleh
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Entitas | Izin lihat | Status |
|---|---|---|---|---|---|
| H-01 | `/modules/accounting/accounts` | list (pohon akun) + form | akun | `FinanceRead` | Sebagian (tabel datar + form tambah) |
| H-02 | `/modules/accounting/journals` | list | jurnal | `FinanceRead` | Belum |
| H-03 | `/modules/accounting/journals/{id}` | detail | jurnal + baris | `FinanceRead` | Belum |
| H-04 | `/modules/accounting/journals` (form baru) | form (tabel baris) | jurnal | `FinanceWrite` | Belum |
| H-05 | `/modules/accounting/budgets` | list + form | anggaran | `FinanceRead` | Belum |
| H-06 | `/modules/accounting/reports` | report | laporan keuangan | `FinanceRead` | Belum |
| H-07 | `/operasional` blok "Balik Jurnal" | custom | jurnal | `FinanceWrite` | Ada (input ID jurnal) |

### 5.1 Ketentuan halaman
- **H-01 Bagan akun:** pohon per kategori; kolom Kode, Nama, Kategori, Saldo (target); cari kode/nama; filter kategori; aksi Ubah, Arsipkan (bila tanpa transaksi).
- **H-02 Jurnal:** filter rentang tanggal, akun, sumber (manual/otomatis), status dibalik; kolom Nomor, Tanggal, Deskripsi, Total debit, Sumber, Status ("Dibalik oleh J-…"); paginasi keyset; aksi Lihat, **Balik**.
- **H-04 Form jurnal:** tabel baris (akun via `EntityPicker`, debit, kredit, keterangan); indikator selisih real-time; tombol Simpan aktif hanya bila seimbang dan ≥ 2 baris.
- **H-06 Laporan:** pilih jenis laporan, periode, unit; pratinjau; unduh PDF/XLSX.

## 6. Form dan Input

### FM-01 Akun — `POST /accounting/accounts` (alias `POST /accounting` dihapus 2026-12-21)
| Label | Field | Input | Wajib | Validasi | Status |
|---|---|---|---|---|---|
| Kode | `code` | teks | ya | unik (`ACCOUNT_EXISTS`) | Ada |
| Nama | `name` | teks | ya | — | Ada |
| Kategori | `category` | pilihan 5 nilai | ya | `INVALID_CATEGORY` | Ada |
| Akun induk, dana | (target) | picker / pilihan | tidak | — | Belum |

### FM-02 Jurnal — `POST /accounting/journals`
| Label | Field | Input | Wajib | Validasi | Status |
|---|---|---|---|---|---|
| Deskripsi | `description` | teks | ya | tidak kosong | Ada (API) |
| Baris | `lines[]` (akun, debit, kredit) | tabel baris, `MoneyInput` | ya, ≥ 2 | seimbang (`UNBALANCED_JOURNAL`); akun ada (`ACCOUNT_NOT_FOUND`) | Ada (API) / Belum (UI) |
| Tanggal jurnal | `journal_date` (target) | tanggal | ya | tidak di periode terkunci | Belum |

### FM-03 Anggaran — `POST /accounting/budgets`
| Label | Field | Input | Wajib | Validasi | Status |
|---|---|---|---|---|---|
| Nama | `name` | teks (RAPBS/RKAS …) | ya | `INVALID_BUDGET` | Ada (API) |
| Periode | `period` | teks tahun anggaran | ya | unik per nama (`BUDGET_EXISTS`) | Ada (API) |
| Jumlah | `amount_minor` | `MoneyInput` | ya | > 0 | Ada (API) |
| Rincian per akun | (target) | tabel akun × nominal | tidak | — | Belum |

## 7. Tombol dan Aksi

| ID | Tombol | Lokasi | Izin | Konfirmasi | Endpoint | Efek | Status |
|---|---|---|---|---|---|---|---|
| A-01 | Lihat akun | H-01 | `FinanceRead` | — | `GET /accounting/accounts` (alias `GET /accounting` dihapus 2026-12-21) | daftar akun | Ada (tanpa izin baca khusus) |
| A-02 | Tambah akun | H-01 | `FinanceWrite` | — | `POST /accounting/accounts` (alias `POST /accounting` dihapus 2026-12-21) | akun baru | Ada |
| A-03 | Lihat jurnal | H-02 | `FinanceRead` | — | `GET /accounting/journals` | keyset | Ada (API) |
| A-04 | Buat jurnal | H-04 | `FinanceWrite` | — | `POST /accounting/journals` | jurnal `POSTED` | Ada (API) |
| A-05 | Balik jurnal | H-02, H-03, H-07 | `FinanceWrite` | ya: "Balik J-… senilai Rp X?" | `POST /accounting/journals/{id}/reverse` | jurnal balik + tautan | Ada |
| A-06 | Lihat/tambah anggaran | H-05 | `FinanceRead` / `FinanceWrite` | — | `GET /accounting/budgets`, `POST /accounting/budgets` | — | Ada (API) |
| A-07 | Detail jurnal | H-03 | `FinanceRead` | — | target `GET /accounting/journals/{id}` | baris jurnal | Belum |
| A-08 | Ubah/arsip akun | H-01 | `FinanceWrite` | ya | target `PATCH /accounting/accounts/{id}`, `.../archive` | — | Belum |
| A-09 | Tutup buku | H-06 | `Manage` | ya | target, belum ada di kode: `POST /accounting/periods/{period}/close` | kunci periode | Belum |
| A-10 | Unduh laporan | H-06 | `FinanceRead` | - | target, belum ada di kode: `GET /accounting/reports/{jenis}` | PDF/XLSX | Belum |
| A-11 | Lihat pemetaan akun | - | `FinanceRead` | - | `GET /accounting/mappings` | daftar kunci → akun | Ada (API) |
| A-12 | Simpan pemetaan akun | - | `FinanceWrite` | - | `POST /accounting/mappings` | pemetaan kunci akun (upsert) | Ada |
| A-13 | Isi akun kosong dengan akun standar | - | `FinanceWrite` | - | `POST /accounting/mappings/standard` | akun standar dibuat bila belum ada; pilihan yang sudah ada tidak diubah | Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Impor bagan akun | CSV kode, nama, kategori, induk; templat standar ISAK 35 tersedia. | Belum |
| B-02 | Impor jurnal | CSV baris (nomor bukti sama = satu jurnal); dry-run menolak jurnal tidak seimbang. | Belum |
| B-03 | Ekspor buku besar/jurnal | CSV/XLSX per periode/akun. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip | Catatan |
|---|---|---|---|---|---|---|
| Akun | Ada | Ada | Belum | Belum | arsip Belum; hapus hanya bila tanpa baris jurnal | — |
| Jurnal | Ada | Ada (keyset) | Belum | **Tidak boleh**; koreksi = `POST /accounting/journals/{id}/reverse` | **Tidak boleh** | BR-FIN-01 |
| Baris jurnal | Ada (bersama jurnal) | Belum | Belum | Tidak boleh | Tidak boleh | — |
| Anggaran | Ada | Ada | Belum | Belum (sebelum disahkan) | Belum | — |

## 10. Alur Status

Jurnal: `POSTED` (dibuat) → tetap `POSTED` tetapi bertaut `reversed_by_journal_id` setelah dibalik;
jurnal balik juga `POSTED` dengan `reverses_journal_id`. Target: `DRAFT → POSTED`, periode `OPEN → CLOSED`.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Kode akun unik; kategori valid. | `ACCOUNT_EXISTS`, `INVALID_CATEGORY` | Ada |
| R-02 | Jurnal ≥ 2 baris dan seimbang. | `UNBALANCED_JOURNAL` | Ada |
| R-03 | Akun pada baris harus ada di ruang kerja. | `ACCOUNT_NOT_FOUND` | Ada |
| R-04 | Jurnal hanya dapat dibalik sekali. | `ALREADY_REVERSED`; `JOURNAL_NOT_FOUND` | Ada |
| R-05 | Anggaran valid dan unik per nama-periode. | `INVALID_BUDGET`, `BUDGET_EXISTS` | Ada |
| R-06 | Jurnal tidak boleh masuk periode tertutup. | target `PERIOD_CLOSED` | Belum |
| R-07 | Akun dengan transaksi tidak boleh dihapus. | target | Belum |

## 12. Hak Akses

| Aksi | Izin | Peran bawaan | Catatan |
|---|---|---|---|
| Lihat akun/jurnal/anggaran/laporan | `FinanceRead` (target) | ADMIN, FINANCE, TREASURER/BENDAHARA, CASHIER, PRINCIPAL | Kode: hanya login (G-02). |
| Tulis | `FinanceWrite` | ADMIN, FINANCE, TREASURER/BENDAHARA, CASHIER | Target: kasir tanpa akses jurnal manual. |
| Tutup buku | `Manage` | ADMIN | — |

## 13. Integrasi, Audit, dan Notifikasi

- **Sumber jurnal otomatis (T-092, aktif):** `invoicing` (`invoice_payment`, `invoice_credit_note`), `wallet` (`wallet_topup`), `pos` (penjualan, harga pokok, titipan, pembelian, pelunasan, koreksi stok; K-80), `expenses` (`expense_claim`), `payroll` (`payroll_run`). Mutasi/void jurnal memakai `reverse_source_journal_in_tx`; mapping belum lengkap tidak menggagalkan transaksi sumber. Persediaan `inventory` dan penyusutan belum dijurnal.
- **Pemetaan akun:** `GET /accounting/mappings` (`FinanceRead`) dan `POST /accounting/mappings` (`FinanceWrite`) untuk mengisi kunci akun per ruang kerja, dari layar Akun jurnal otomatis; nilai resmi kategori akun tetap ditetapkan akuntan.
- **Audit:** gateway; belum ada audit domain.
- **Notifikasi (target):** bendahara — jurnal otomatis gagal; kepala — laporan bulanan siap.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI jurnal, anggaran, laporan belum ada. | Akuntansi hanya lewat API. | P1 | T-111 |
| G-02 | `GET` tanpa izin baca khusus. | Data keuangan terbaca semua pengguna. | P1 | §10 standar |
| G-03 | Jurnal otomatis untuk pembayaran, klaim, gaji, POS, dompet sudah ada (T-092); tagihan terbit, persediaan, penyusutan belum dijurnal. | Buku besar belum lengkap untuk piutang/persediaan. | P2 | T-092 lanjutan |
| G-04 | Laporan keuangan, tutup buku, hierarki akun, dimensi dana belum ada. | Tidak memenuhi ISAK 35. | P1 | — |
| G-05 | Daftar jurnal tidak memuat baris; tidak ada detail. | Jurnal tidak dapat diperiksa. | P2 | — |
| G-06 | Rute ganda `/accounting` dan `/accounting/accounts`. Selesai 2026-12-21: alias `/accounting` dihapus, klien web memakai `/accounting/accounts`. | Kontrak API membingungkan. | P3 | `docs/tasks/1797810000_RUTE_GANDA.md` |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `accounting` |
| Nama manifest | Akuntansi |
| Tier | Plugin |
| Kategori | Keuangan (`Finance`) |
| Crate | `mod-accounting` |
| Prefix API | `/api/v1/accounting` |
| Prasyarat (informasi, tidak ditegakkan) | `invoicing` |
| Peran terkait | `TREASURER` (Bendahara) |
| UI web generik `/modules/accounting` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/finance/screens/journal/JournalAccounts.svelte` |
| Jumlah endpoint / tabel | 10 / 6 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/accounting/accounts` | `list_accounts` | staff | FinanceRead | — | daftar `AccountRow` | — | — |
| POST | `/accounting/accounts` | `create_account` | staff | FinanceWrite | AccountRequest | `AccountRow` | gateway | — |
| GET | `/accounting/mappings` | `list_mappings` | staff | FinanceRead | — | daftar `MappingRow` | — | — |
| POST | `/accounting/mappings` | `upsert_mapping` | staff | FinanceWrite | MappingRequest | `MappingRow` | gateway | — |
| POST | `/accounting/mappings/standard` | `use_standard_accounts` | staff | FinanceRead + FinanceWrite | — | daftar `MappingRow` | domain + gateway | — |
| GET | `/accounting/journals` | `list_journals` | staff | FinanceRead | KeysetQuery | halaman `JournalRow` | — | — |
| POST | `/accounting/journals` | `create_journal` | staff | FinanceWrite | JournalRequest | `JournalRow` | gateway | — |
| POST | `/accounting/journals/{id}/reverse` | `reverse_journal` | staff | FinanceWrite | path:Uuid | `JournalRow` | gateway | — |
| GET | `/accounting/budgets` | `list_budgets` | staff | FinanceRead | — | daftar `BudgetRow` | — | — |
| POST | `/accounting/budgets` | `create_budget` | staff | FinanceWrite | BudgetRequest | `BudgetRow` | gateway | — |

### A.3 DTO request

**`AccountRequest`** — dipakai `POST /accounting/accounts`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `code` | `String` | ya | — |
| `name` | `String` | ya | — |
| `category` | `String` | ya | — |

**`MappingRequest`** — dipakai `POST /accounting/mappings`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `mapping_key` | `String` | ya | — |
| `account_id` | `Uuid` | ya | — |

**`KeysetQuery`** — dipakai `GET /accounting/journals`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`JournalRequest`** — dipakai `POST /accounting/journals`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `description` | `String` | ya | — |
| `lines` | `Vec<JournalLine>` | ya | — |
| `journal_date` | `Option<chrono::NaiveDate>` | tidak | — |

**`BudgetRequest`** — dipakai `POST /accounting/budgets`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `period` | `String` | ya | — |
| `amount_minor` | `i64` | ya | — |

### A.4 DTO response

- **`AccountRow`**: `id`, `code`, `name`, `category`
- **`MappingRow`**: `mapping_key`, `account_id`
- **`JournalRow`**: `id`, `journal_number`, `description`, `created_at`, `journal_date`, `status`, `reversed_by_journal_id`?
- **`BudgetRow`**: `id`, `name`, `period`, `amount_minor`

### A.5 Tabel dan kolom

**`mod_accounts`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `code` | `VARCHAR(30)` | ya | — | — | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `category` | `VARCHAR(30)` | ya | — | `ASSET`, `LIABILITY`, `EQUITY`, `REVENUE`, `EXPENSE` | — |

Unik: `UNIQUE (scope_id, code)`

**`mod_budgets`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `period` | `VARCHAR(20)` | ya | — | — | — |
| `amount_minor` | `BIGINT` | ya | — | — | — |

Unik: `UNIQUE (scope_id, name, period)`

**`mod_journal_account_mappings`** — migrasi `20261210000074_wp102_journal_sources.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `mapping_key` | `VARCHAR(40)` | ya | — | — | — |
| `account_id` | `UUID` | ya | — | — | `mod_accounts` |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, mapping_key)`

**`mod_journal_lines`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `journal_id` | `UUID` | ya | — | — | `mod_journals` |
| `account_id` | `UUID` | ya | — | — | `mod_accounts` |
| `debit_minor` | `BIGINT` | ya | 0 | — | — |
| `credit_minor` | `BIGINT` | ya | 0 | — | — |

**`mod_journal_sources`** — migrasi `20261210000074_wp102_journal_sources.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `source_type` | `VARCHAR(40)` | ya | — | — | — |
| `source_id` | `UUID` | ya | — | — | — |
| `journal_id` | `UUID` | ya | — | — | `mod_journals` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_type, scope_id, source_type, source_id)`

**`mod_journals`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `journal_number` | `VARCHAR(80)` | ya | — | — | — |
| `description` | `TEXT` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `status` | `VARCHAR(20)` | ya | 'POSTED' | — | — |
| `reverses_journal_id` | `UUID` | tidak | — | — | `mod_journals` |
| `reversed_by_journal_id` | `UUID` | tidak | — | — | `mod_journals` |
| `journal_date` | `DATE` | tidak | — | — | — |

Unik: `UNIQUE (scope_id, journal_number)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_journal_account_mappings.account_id` | `mod_accounts` | `accounting` | tidak |
| `mod_journal_lines.journal_id` | `mod_journals` | `accounting` | tidak |
| `mod_journal_lines.account_id` | `mod_accounts` | `accounting` | tidak |
| `mod_journal_sources.journal_id` | `mod_journals` | `accounting` | tidak |
| `mod_journals.reverses_journal_id` | `mod_journals` | `accounting` | tidak |
| `mod_journals.reversed_by_journal_id` | `mod_journals` | `accounting` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ACCOUNT_EXISTS` | — | Kode akun sudah ada. | POST /accounting/accounts; POST /accounting/mappings/standard |
| `ACCOUNT_NOT_FOUND` | — | Akun tidak ditemukan. | POST /accounting/journals; POST /accounting/mappings |
| `ALREADY_REVERSED` | — | Jurnal ini sudah dibalik. | POST /accounting/journals/{id}/reverse |
| `BUDGET_EXISTS` | — | Anggaran periode ini sudah ada. | POST /accounting/budgets |
| `INVALID_BUDGET` | — | Nama, periode, dan jumlah RAPBS/RKAS wajib valid. | POST /accounting/budgets |
| `INVALID_CATEGORY` | — | Kategori harus ASSET, LIABILITY, EQUITY, REVENUE, atau EXPENSE. | POST /accounting/accounts |
| `INVALID_MAPPING_KEY` | — | Kunci pemetaan akun tidak dikenal. | POST /accounting/mappings |
| `JOURNAL_NOT_FOUND` | — | Jurnal tidak ditemukan. | POST /accounting/journals/{id}/reverse |
| `UNBALANCED_JOURNAL` | — | Jurnal harus memiliki minimal dua baris dengan total debit sama dengan kredit. | POST /accounting/journals |

### A.8 Konfigurasi UI web generik

Judul: **Akuntansi** — layar `/accounting/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `jurnal` | Jurnal umum | `mod_journals` | ya |
| `akun` | Bagan akun | `mod_accounts` | ya |
| `akun-otomatis` | Akun jurnal otomatis | `mod_journal_account_mappings` | ya |
| `anggaran` | Anggaran (RAPBS) | `mod_budgets` | ya |
| `laporan` | Laporan keuangan | `mod_journals` | ya |
| `baris-jurnal` | Baris jurnal | `mod_journal_lines` | tidak (tab anak/tautan) |

<!-- AUTO:END -->
