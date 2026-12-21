# Buku Tamu — `front_office`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `front_office` |
| Nama tampil | Buku Tamu |
| Tier / kategori | Plugin / Operasional |
| Prefix API | `/api/v1/front_office` |
| Crate | `mod-services` |
| Skema data | `m_front_office` |
| Menu | Plugin › Operasional › Buku Tamu |
| Prasyarat | — |
| Status implementasi | Backend dan UI web generik tersedia. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Mencatat tamu yang datang ke lembaga dan pegawai yang dituju.

**Termasuk.** Check-in dan check-out tamu, daftar tamu hari ini.

**Tidak termasuk.** Surat masuk (`letters`), penginapan (`guest_house`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Check-in | Nama, keperluan, pegawai yang dituju. | Ada |
| F-02 | Check-out | Waktu keluar. | Ada |
| F-03 | Tamu hari ini | Rekap tamu yang masih di dalam. | Ada |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Kunjungan tamu | `fo_visitors` | Kunjungan tamu | `IN`, `OUT` |

Relasi: `fo_visitors.host_person_id` → `core_persons`. Rujukan ke modul lain memakai kolom rujukan tanpa FK lintas modul.

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/front_office/visitors` (Tamu) | daftar + form | `fo_visitors` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 check_in_visitor | `POST /front_office/visitors` | `visitor_name` (wajib), `purpose` (wajib), `organization`, `phone`, `host_person_id`, `host_name` | `ROW_NOT_FOUND` | Ada (API) |
| FM-02 check_out_visitor | `POST /front_office/visitors/{id}/checkout` | — | `VISITOR_NOT_IN`, `ROW_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list front office visitors | `LetterProcess` | `GET /front_office/visitors` | Ada (API) |
| A-02 | check in visitor | `LetterProcess` | `POST /front_office/visitors` | Ada (API) |
| A-03 | check out visitor | `LetterProcess` | `POST /front_office/visitors/{id}/checkout` | Ada (API) |
| A-04 | front office today | `LetterProcess` | `GET /front_office/today` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `fo_visitors` | Ada | Ada | status/aksi | Belum (arsip lewat status) |

## 10. Alur Status

Tamu: IN → OUT.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Check-out hanya untuk tamu yang masih di dalam. | validasi handler | Ada |

## 12. Hak Akses

Izin yang dipakai: `LetterProcess`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Pegawai yang dituju dirujuk lewat `core_persons`. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Notifikasi ke pegawai yang dituju belum ada. | Pegawai dipanggil manual. | P3 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `front_office` |
| Nama manifest | Buku Tamu |
| Tier | Plugin |
| Kategori | Operasional (`Operations`) |
| Crate | `mod-services` |
| Prefix API | `/api/v1/front_office` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/front_office` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 4 / 1 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/front_office/visitors` | `list_front_office_visitors` | staff | LetterProcess | ListQuery | halaman `Value` | — | — |
| POST | `/front_office/visitors` | `check_in_visitor` | staff | LetterProcess | VisitorRequest | `Value` | gateway | — |
| POST | `/front_office/visitors/{id}/checkout` | `check_out_visitor` | staff | LetterProcess | path:Uuid | `Value` | gateway | — |
| GET | `/front_office/today` | `front_office_today` | staff | LetterProcess | — | `Value` | — | — |

### A.3 DTO request

**`ListQuery`** — dipakai `GET /front_office/visitors`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |
| `q` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `parent_id` | `Option<Uuid>` | tidak | — |

**`VisitorRequest`** — dipakai `POST /front_office/visitors`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `visitor_name` | `String` | ya | — |
| `purpose` | `String` | ya | — |
| `organization` | `Option<String>` | tidak | — |
| `phone` | `Option<String>` | tidak | — |
| `host_person_id` | `Option<Uuid>` | tidak | — |
| `host_name` | `Option<String>` | tidak | — |

### A.4 DTO response

_Tidak ada DTO response terstruktur._

### A.5 Tabel dan kolom

**`fo_visitors`** — migrasi `20261210000109_module_front_office.sql`; RLS: ya; Kunjungan tamu.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `visitor_name` | `VARCHAR(160)` | ya | — | — | — |
| `organization` | `VARCHAR(160)` | tidak | — | — | — |
| `phone` | `VARCHAR(32)` | tidak | — | — | — |
| `purpose` | `VARCHAR(240)` | ya | — | — | — |
| `host_person_id` | `UUID` | tidak | — | — | `core_persons` |
| `host_name` | `VARCHAR(160)` | tidak | — | — | — |
| `checked_in_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `checked_out_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `status` | `VARCHAR(8)` | ya | 'IN' | `IN`, `OUT` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `fo_visitors.host_person_id` | `core_persons` | `core` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ROW_NOT_FOUND` | — | Data tidak ditemukan. | POST /front_office/visitors; POST /front_office/visitors/{id}/checkout |
| `VISITOR_NOT_IN` | — | Tamu tidak ditemukan atau sudah keluar. | POST /front_office/visitors/{id}/checkout |

### A.8 Konfigurasi UI web generik

Judul: **Buku Tamu** — layar `/front_office/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `tamu` | Tamu | `fo_visitors` | ya |

<!-- AUTO:END -->
