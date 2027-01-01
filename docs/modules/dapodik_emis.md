# Konektor Dapodik & EMIS — `dapodik_emis`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `dapodik_emis` |
| Nama tampil | Konektor Dapodik & EMIS |
| Tier / kategori | Plugin / Integrasi |
| Prefix API | `/api/v1/dapodik_emis` |
| Crate | `mod-integrations` |
| Skema data | `m_dapodik_emis` |
| Menu | Plugin › Integrasi › Konektor Dapodik & EMIS |
| Prasyarat | `students` |
| Status implementasi | Tahap rencana: kode dasar (status, pengaturan, rute aksi 503) tersedia. |

## 2. Tujuan dan Ruang Lingkup

> **Belum tersedia.** Layanan luarnya belum tersambung. Modul tampil di Katalog Modul dengan keterangan itu dan tidak dapat dipasang (`ModuleCode::not_ready`, K-121).

**Tujuan.** Menyamakan data siswa, GTK, dan rombel dengan Dapodik dan EMIS (tahap rencana).

**Termasuk.** Status modul, pengaturan sinkron, rute sinkron.

**Tidak termasuk.** Pelaporan PDDikti (`pddikti`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Status | Tahap dan rencana. | Ada |
| F-02 | Pengaturan | Simpan pengaturan tanpa rahasia. | Ada |
| F-03 | Sinkron | Menjawab 503 sampai konektor dibangun. | Sebagian (kode dasar) |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Pengaturan Konektor Dapodik & EMIS per ruang kerja (tanpa rahasia) | `dpd_settings` | Pengaturan Konektor Dapodik & EMIS per ruang kerja (tanpa rahasia) | — |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/dapodik_emis/settings` (Pengaturan) | daftar + form | `dpd_settings` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 save_dapodik_settings | `POST /dapodik_emis/settings` | `npsn`, `nsm`, `sync_students`, `sync_employees`, `sync_study_groups` | — | Ada (API) |
| FM-02 dapodik_sync | `POST /dapodik_emis/sync` | — | `INTEGRATION_NOT_AVAILABLE` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | dapodik status | `Manage` | `GET /dapodik_emis/status` | Ada (API) |
| A-02 | list dapodik settings | `Manage` | `GET /dapodik_emis/settings` | Ada (API) |
| A-03 | save dapodik settings | `Manage` | `POST /dapodik_emis/settings` | Ada (API) |
| A-04 | dapodik sync | `Manage` | `POST /dapodik_emis/sync` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `dpd_settings` | Ada | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Tidak ada siklus status.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Sinkron tidak menimpa data tanpa pratinjau. | rencana | Belum |

## 12. Hak Akses

Izin yang dipakai: `Manage`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Modul ini **tahap rencana**: kode dasar (status, pengaturan, dan rute aksi) sudah ada di crate `mod-integrations`, tetapi aksi yang memerlukan layanan luar selalu menjawab 503 `INTEGRATION_NOT_AVAILABLE` sampai konektornya dibangun. Pengaturan yang disimpan tidak memuat rahasia. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Konektor Dapodik/EMIS belum ada. | Data diinput dua kali. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `dapodik_emis` |
| Nama manifest | Konektor Dapodik & EMIS |
| Tier | Plugin |
| Kategori | Integration (`Integration`) |
| Crate | `mod-integrations` |
| Prefix API | `/api/v1/dapodik_emis` |
| Prasyarat (informasi, tidak ditegakkan) | `students` |
| Peran terkait | — |
| UI web generik `/modules/dapodik_emis` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 4 / 1 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/dapodik_emis/status` | `dapodik_status` | staff | Manage | — | `Value` | — | — |
| GET | `/dapodik_emis/settings` | `list_dapodik_settings` | staff | Manage | — | daftar `Value` | — | — |
| POST | `/dapodik_emis/settings` | `save_dapodik_settings` | staff | Manage | DapodikSettingsRequest | `Value` | gateway | — |
| POST | `/dapodik_emis/sync` | `dapodik_sync` | staff | Manage | — | `Value` | gateway | — |

### A.3 DTO request

**`DapodikSettingsRequest`** — dipakai `POST /dapodik_emis/settings`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `npsn` | `Option<String>` | tidak | — |
| `nsm` | `Option<String>` | tidak | — |
| `sync_students` | `Option<bool>` | tidak | — |
| `sync_employees` | `Option<bool>` | tidak | — |
| `sync_study_groups` | `Option<bool>` | tidak | — |

### A.4 DTO response

_Tidak ada DTO response terstruktur._

### A.5 Tabel dan kolom

**`dpd_settings`** — migrasi `20261210000112_module_dapodik_emis.sql`; RLS: ya; Pengaturan Konektor Dapodik & EMIS per ruang kerja (tanpa rahasia).

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `npsn` | `VARCHAR(16)` | tidak | — | — | — |
| `nsm` | `VARCHAR(16)` | tidak | — | — | — |
| `sync_students` | `BOOLEAN` | ya | TRUE | — | — |
| `sync_employees` | `BOOLEAN` | ya | TRUE | — | — |
| `sync_study_groups` | `BOOLEAN` | ya | TRUE | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_type, scope_id)`

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `INTEGRATION_NOT_AVAILABLE` | — | {what} masih dalam tahap rencana dan belum tersambung ke layanan luar. | POST /dapodik_emis/sync |

### A.8 Konfigurasi UI web generik

Judul: **Konektor Dapodik & EMIS** — layar `/dapodik_emis/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `pengaturan` | Pengaturan | `dpd_settings` | ya |

<!-- AUTO:END -->
