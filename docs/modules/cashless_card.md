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
| Prefix API | `/api/v1/cashless_card` |
| Crate | `mod-services` |
| Skema data | `m_cashless_card` |
| Menu | Plugin › Keuangan › Kartu Non-Tunai & Uang Saku |
| Prasyarat | `wallet` |
| Status implementasi | Backend dan UI web generik tersedia. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Memberi santri kartu, gelang, atau QR untuk jajan dengan batas belanja harian dari wali.

**Termasuk.** Kartu, status, batas harian, isi saldo, belanja, riwayat transaksi.

**Tidak termasuk.** Dompet umum (`wallet`), kasir toko (`pos`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Kartu | UID unik per lembaga, pemilik, batas harian. | Ada |
| F-02 | Isi saldo | Menambah saldo kartu. | Ada |
| F-03 | Belanja | Sekali per `client_nonce`; cek saldo dan batas harian. | Ada |
| F-04 | Blokir/hilang | Kartu diblokir atau ditandai hilang. | Ada |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Kartu, gelang, atau QR non-tunai | `csl_cards` | Kartu, gelang, atau QR non-tunai | `ACTIVE`, `BLOCKED`, `LOST` |
| Mutasi saldo kartu: isi ulang dan belanja | `csl_transactions` | Mutasi saldo kartu: isi ulang dan belanja | — |

Relasi: `csl_cards.holder_person_id` → `core_persons`; `csl_transactions.card_id` → `csl_cards`. Rujukan ke modul lain memakai kolom rujukan tanpa FK lintas modul.

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/cashless_card/cards` (Kartu) | daftar + form | `csl_cards` |
| H-02 | `/modules/cashless_card/transactions` (Transaksi) | daftar (baca saja) | `csl_transactions` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_cashless_card | `POST /cashless_card` | `card_uid` (wajib), `holder_name` (wajib), `holder_person_id`, `daily_limit_minor` | `INVALID_LIMIT`, `CARD_EXISTS`, `ROW_NOT_FOUND` | Ada (API) |
| FM-02 set_cashless_card_status | `POST /cashless_card/{id}/status` | `status` (wajib) | `INVALID_STATUS`, `ROW_NOT_FOUND` | Ada (API) |
| FM-03 set_cashless_card_limit | `POST /cashless_card/{id}/limit` | `daily_limit_minor` (wajib) | `INVALID_LIMIT`, `CARD_NOT_FOUND`, `ROW_NOT_FOUND` | Ada (API) |
| FM-04 topup_cashless_card | `POST /cashless_card/{id}/topup` | `amount_minor` (wajib), `client_nonce` | `CARD_NOT_FOUND`, `CARD_LOST`, `ROW_NOT_FOUND` | Ada (API) |
| FM-05 purchase_with_cashless_card | `POST /cashless_card/purchase` | `card_uid` (wajib), `amount_minor` (wajib), `merchant`, `client_nonce` (wajib) | `CARD_NOT_FOUND`, `CARD_NOT_ACTIVE`, `INSUFFICIENT_BALANCE`, `DAILY_LIMIT_EXCEEDED`, `ROW_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list cashless cards | `FinanceRead` + `StoreSell` | `GET /cashless_card` | Ada (API) |
| A-02 | create cashless card | `FinanceWrite` | `POST /cashless_card` | Ada (API) |
| A-03 | set cashless card status | `FinanceWrite` | `POST /cashless_card/{id}/status` | Ada (API) |
| A-04 | set cashless card limit | `FinanceWrite` | `POST /cashless_card/{id}/limit` | Ada (API) |
| A-05 | topup cashless card | `FinanceWrite` | `POST /cashless_card/{id}/topup` | Ada (API) |
| A-06 | purchase with cashless card | `FinanceWrite` atau `StoreSell` | `POST /cashless_card/purchase` | Ada (API) |
| A-07 | list cashless transactions | `FinanceRead` + `StoreSell` | `GET /cashless_card/transactions` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `csl_cards` | Ada | Ada | status/aksi | Belum (arsip lewat status) |
| `csl_transactions` | Ada | Ada | status/aksi | Belum (arsip lewat status) |

## 10. Alur Status

Kartu: ACTIVE ↔ BLOCKED; LOST bersifat akhir.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Belanja tidak melebihi saldo. | `INSUFFICIENT_BALANCE` | Ada |
| R-02 | Belanja tidak melebihi batas harian. | `DAILY_LIMIT_EXCEEDED` | Ada |
| R-03 | Kartu nonaktif tidak bisa dipakai. | `CARD_NOT_ACTIVE` | Ada |
| R-04 | Transaksi ganda ditolak. | `UNIQUE (card_id, client_nonce)` | Ada |

## 12. Hak Akses

Izin yang dipakai: `FinanceRead`, `FinanceWrite`, `StoreSell`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Pemegang kartu dirujuk lewat `core_persons`. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Isi saldo dari wali lewat portal belum ada. | Isi saldo lewat petugas. | P1 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `cashless_card` |
| Nama manifest | Kartu Non-Tunai & Uang Saku |
| Tier | Plugin |
| Kategori | Keuangan (`Finance`) |
| Crate | `mod-services` |
| Prefix API | `/api/v1/cashless_card` |
| Prasyarat (informasi, tidak ditegakkan) | `wallet` |
| Peran terkait | — |
| UI web generik `/modules/cashless_card` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 7 / 2 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/cashless_card` | `list_cashless_cards` | staff | FinanceRead + StoreSell | ListQuery | halaman `Value` | — | — |
| POST | `/cashless_card` | `create_cashless_card` | staff | FinanceWrite | CardRequest | `Value` | gateway | — |
| POST | `/cashless_card/{id}/status` | `set_cashless_card_status` | staff | FinanceWrite | StatusRequest | `Value` | gateway | — |
| POST | `/cashless_card/{id}/limit` | `set_cashless_card_limit` | staff | FinanceWrite | LimitRequest | `Value` | gateway | — |
| POST | `/cashless_card/{id}/topup` | `topup_cashless_card` | staff | FinanceWrite | TopupRequest | `Value` | gateway | — |
| POST | `/cashless_card/purchase` | `purchase_with_cashless_card` | staff | FinanceWrite atau StoreSell | PurchaseRequest | `Value` | gateway | — |
| GET | `/cashless_card/transactions` | `list_cashless_transactions` | staff | FinanceRead + StoreSell | ListQuery | halaman `Value` | — | — |

### A.3 DTO request

**`ListQuery`** — dipakai `GET /cashless_card`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |
| `q` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `parent_id` | `Option<Uuid>` | tidak | — |

**`CardRequest`** — dipakai `POST /cashless_card`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `card_uid` | `String` | ya | — |
| `holder_name` | `String` | ya | — |
| `holder_person_id` | `Option<Uuid>` | tidak | — |
| `daily_limit_minor` | `Option<i64>` | tidak | — |

**`StatusRequest`** — dipakai `POST /cashless_card/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`LimitRequest`** — dipakai `POST /cashless_card/{id}/limit`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `daily_limit_minor` | `i64` | ya | — |

**`TopupRequest`** — dipakai `POST /cashless_card/{id}/topup`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `amount_minor` | `i64` | ya | — |
| `client_nonce` | `Option<String>` | tidak | — |

**`PurchaseRequest`** — dipakai `POST /cashless_card/purchase`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `card_uid` | `String` | ya | — |
| `amount_minor` | `i64` | ya | — |
| `merchant` | `Option<String>` | tidak | — |
| `client_nonce` | `String` | ya | Kunci unik per transaksi dari kasir, supaya kirim ulang tidak memotong dua kali. |

### A.4 DTO response

_Tidak ada DTO response terstruktur._

### A.5 Tabel dan kolom

**`csl_cards`** — migrasi `20261210000102_module_cashless_card.sql`; RLS: ya; Kartu, gelang, atau QR non-tunai.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `card_uid` | `VARCHAR(64)` | ya | — | — | — |
| `holder_person_id` | `UUID` | tidak | — | — | `core_persons` |
| `holder_name` | `VARCHAR(160)` | ya | — | — | — |
| `daily_limit_minor` | `BIGINT` | ya | 0 | — | — |
| `balance_minor` | `BIGINT` | ya | 0 | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `BLOCKED`, `LOST` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_type, scope_id, card_uid)`

**`csl_transactions`** — migrasi `20261210000102_module_cashless_card.sql`; RLS: ya; Mutasi saldo kartu: isi ulang dan belanja.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `card_id` | `UUID` | ya | — | — | `csl_cards` |
| `kind` | `VARCHAR(10)` | ya | — | `TOPUP`, `PURCHASE`, `REFUND` | — |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `merchant` | `VARCHAR(120)` | tidak | — | — | — |
| `client_nonce` | `VARCHAR(64)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (card_id, client_nonce)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `csl_cards.holder_person_id` | `core_persons` | `core` | tidak |
| `csl_transactions.card_id` | `csl_cards` | `cashless_card` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `CARD_EXISTS` | — | Nomor kartu ini sudah terdaftar. | POST /cashless_card |
| `CARD_LOST` | — | Kartu dilaporkan hilang; buat kartu pengganti. | POST /cashless_card/{id}/topup |
| `CARD_NOT_ACTIVE` | — | Kartu sedang diblokir atau dilaporkan hilang. | POST /cashless_card/purchase |
| `CARD_NOT_FOUND` | — | Kartu tidak ditemukan. | POST /cashless_card/purchase; POST /cashless_card/{id}/limit; POST /cashless_card/{id}/topup |
| `DAILY_LIMIT_EXCEEDED` | — | Belanja hari ini sudah mencapai batas dari wali. | POST /cashless_card/purchase |
| `INSUFFICIENT_BALANCE` | — | Saldo kartu tidak cukup. | POST /cashless_card/purchase |
| `INVALID_LIMIT` | — | Batas harian tidak boleh negatif. | POST /cashless_card; POST /cashless_card/{id}/limit |
| `INVALID_STATUS` | — | Status tidak dikenal. Pilihan: {}. | POST /cashless_card/{id}/status |
| `ROW_NOT_FOUND` | — | Data tidak ditemukan. | POST /cashless_card; POST /cashless_card/purchase; POST /cashless_card/{id}/limit; POST /cashless_card/{id}/status; POST /cashless_card/{id}/topup |

### A.8 Konfigurasi UI web generik

Judul: **Kartu Non-Tunai & Uang Saku** — layar `/cashless_card/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `kartu` | Kartu | `csl_cards` | ya |
| `transaksi` | Transaksi | `csl_transactions` | ya |

<!-- AUTO:END -->
