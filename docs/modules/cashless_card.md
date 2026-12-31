# Kartu Non-Tunai & Uang Saku — `cashless_card`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `cashless_card` |
| Nama tampil | Kartu Non-Tunai & Uang Saku |
| Tier / kategori | Plugin / Keuangan |
| Prefix API | `/api/v1/wallet` |
| Crate | `mod-wallet` |
| Skema data | `m_wallet` (milik modul induk `wallet`) |
| Menu | Plugin › Keuangan › Kartu Non-Tunai & Uang Saku |
| Prasyarat | `wallet` |
| Status implementasi | Backend dan UI web generik tersedia. |

Modul ini adalah **facet**: tabel dan handler tetap di modul induk `wallet` (skema `m_wallet`), tetapi menu, izin pasang, dan langganan dipisah sebagai modul sendiri. Rute di bawah prefix induk ditolak `MODULE_NOT_ENABLED` bila facet ini tidak aktif, walaupun modul induk aktif (`edutren-shared/src/facets.rs`, `module_guard`, `authorize_table_module`). Migrasi `20261210000099_module_facets.sql` mengaktifkan facet otomatis untuk lembaga yang sudah memakai modul induk. Memasang modul induk ikut memasang facet-nya; menonaktifkan atau mencopot modul induk ikut menonaktifkan atau mencopot facet-nya.

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Memberi santri kartu, gelang, atau QR uang saku pada dompet, dengan PIN dan batas belanja harian dari wali.

**Termasuk.** Batas belanja harian dan PIN kartu pada dompet (`mod_wallets`); layar kartu memakai data dompet.

**Tidak termasuk.** Saldo, isi ulang, belanja, tabungan, dan mandat auto-debit tetap di modul `wallet`; kasir di `pos`.

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Kartu pada dompet | UID kartu, gelang, atau QR tersimpan di dompet pemilik. | Ada |
| F-02 | Batas harian | Wali atau petugas menetapkan batas belanja harian. | Ada |
| F-03 | PIN kartu | PIN untuk belanja; terkunci setelah salah berulang. | Ada |
| F-04 | Isi saldo dari portal wali | Wali mengisi saldo sendiri. | Belum |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| — | — | Modul tidak memiliki tabel sendiri. | — |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/cashless_card/cards` (Kartu) | daftar + form | `csl_cards` |
| H-02 | `/modules/cashless_card/transactions` (Transaksi) | daftar (baca saja) | `csl_transactions` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 set_limit | `PATCH /wallet/{id}/limit` | `daily_limit_minor` (wajib) | `INVALID_LIMIT`, `WALLET_NOT_FOUND` | Ada (API) |
| FM-02 enroll_pin | `POST /wallet/{id}/pin` | `pin` (wajib) | `INVALID_PIN_FORMAT`, `WALLET_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | set limit | terautentikasi (portal, data milik sendiri) | `PATCH /wallet/{id}/limit` | Ada (API) |
| A-02 | enroll pin | terautentikasi (portal, data milik sendiri) | `POST /wallet/{id}/pin` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|

## 10. Alur Status

Mengikuti status dompet di modul `wallet`.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Belanja tidak melebihi batas harian dan saldo dompet. | handler `debit` modul `wallet` | Ada |
| R-02 | Atur batas dan PIN butuh facet aktif. | `facet_for_path` → `MODULE_NOT_ENABLED` | Ada |

## 12. Hak Akses

Izin yang dipakai: —. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Facet ini dibuat ulang di PR 63 modul: versi awal memakai tabel kartu sendiri (`csl_cards`) yang menggandakan dompet, lalu dihapus sebelum di-merge. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Isi saldo dari portal wali belum ada. | Isi saldo lewat petugas. | P1 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `cashless_card` |
| Nama manifest | Kartu Non-Tunai & Uang Saku |
| Tier | Plugin |
| Kategori | Keuangan (`Finance`) |
| Crate | `mod-wallet` |
| Prefix API | `/api/v1/wallet` |
| Prasyarat (informasi, tidak ditegakkan) | `wallet` |
| Peran terkait | — |
| UI web generik `/modules/cashless_card` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/finance/screens/WalletCounter.svelte`, `frontend/apps/web/src/lib/modules/finance/screens/WalletRecap.svelte`, `frontend/apps/web/src/lib/modules/operations/screens/PosCashier.svelte` |
| Jumlah endpoint / tabel | 2 / 0 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| PATCH | `/wallet/{id}/limit` | `set_limit` | staff | peran FINANCE_ROLES | LimitRequest | `WalletRow` | gateway | — |
| POST | `/wallet/{id}/pin` | `enroll_pin` | staff | peran FINANCE_ROLES | PinRequest | `Value` | gateway | — |

### A.3 DTO request

**`LimitRequest`** — dipakai `PATCH /wallet/{id}/limit`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `daily_limit_minor` | `i64` | ya | — |

**`PinRequest`** — dipakai `POST /wallet/{id}/pin`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `pin` | `String` | ya | — |

### A.4 DTO response

- **`WalletRow`**: `id`, `person_id`, `person_name`?, `person_type`, `institution_name`?, `balance_minor`, `card_uid`?, `status`, `created_at`, `daily_limit_minor`, `spent_today_minor`

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `INVALID_LIMIT` | — | Batas harian tidak boleh negatif. | PATCH /wallet/{id}/limit |
| `INVALID_PIN_FORMAT` | — | PIN harus 4-6 digit angka. | POST /wallet/{id}/pin |
| `WALLET_NOT_FOUND` | — | Dompet tidak ditemukan. | PATCH /wallet/{id}/limit; POST /wallet/{id}/pin |

### A.8 Konfigurasi UI web generik

Judul: **Kartu Non-Tunai & Uang Saku** — layar `/cashless_card/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `kartu` | Kartu & batas belanja | `` | ya |

<!-- AUTO:END -->
