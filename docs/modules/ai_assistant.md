# Asisten AI — `ai_assistant`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `ai_assistant` |
| Nama tampil | Asisten AI |
| Tier / kategori | Plugin / Integrasi |
| Prefix API | `/api/v1/ai_assistant` |
| Crate | `mod-integrations` |
| Skema data | `m_ai_assistant` |
| Menu | Plugin › Integrasi › Asisten AI |
| Prasyarat | — |
| Status implementasi | Tahap rencana: kode dasar (status, pengaturan, rute aksi 503) tersedia. |

## 2. Tujuan dan Ruang Lingkup

> **Belum tersedia.** Layanan luarnya belum tersambung. Modul tampil di Katalog Modul dengan keterangan itu dan tidak dapat dipasang (`ModuleCode::not_ready`, K-121).

**Tujuan.** Menjawab pertanyaan rutin sesuai hak akses pengguna (tahap rencana).

**Termasuk.** Status modul, pengaturan, dan rute tanya.

**Tidak termasuk.** Penyimpanan percakapan dan model bahasa (belum dibangun).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Status | Menampilkan tahap dan rencana. | Ada |
| F-02 | Pengaturan | Simpan pengaturan tanpa rahasia. | Ada |
| F-03 | Tanya | Menjawab 503 sampai layanan tersedia. | Sebagian (kode dasar) |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Pengaturan Asisten AI per ruang kerja (tanpa rahasia) | `ai_settings` | Pengaturan Asisten AI per ruang kerja (tanpa rahasia) | — |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/ai_assistant/settings` (Pengaturan) | daftar + form | `ai_settings` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 save_ai_settings | `POST /ai_assistant/settings` | `allow_staff`, `allow_guardians`, `daily_question_limit` | `INVALID_LIMIT` | Ada (API) |
| FM-02 ai_ask | `POST /ai_assistant/ask` | — | `INTEGRATION_NOT_AVAILABLE` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | ai status | `Manage` | `GET /ai_assistant/status` | Ada (API) |
| A-02 | list ai settings | `Manage` | `GET /ai_assistant/settings` | Ada (API) |
| A-03 | save ai settings | `Manage` | `POST /ai_assistant/settings` | Ada (API) |
| A-04 | ai ask | `SelfService` | `POST /ai_assistant/ask` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `ai_settings` | Ada | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Tidak ada siklus status.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Jawaban hanya dari data yang boleh dilihat penanya. | rencana | Belum |

## 12. Hak Akses

Izin yang dipakai: `Manage`, `SelfService`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Modul ini **tahap rencana**: kode dasar (status, pengaturan, dan rute aksi) sudah ada di crate `mod-integrations`, tetapi aksi yang memerlukan layanan luar selalu menjawab 503 `INTEGRATION_NOT_AVAILABLE` sampai konektornya dibangun. Pengaturan yang disimpan tidak memuat rahasia. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Layanan jawaban belum ada. | Tanya selalu 503. | P3 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `ai_assistant` |
| Nama manifest | Asisten AI |
| Tier | Plugin |
| Kategori | Integration (`Integration`) |
| Crate | `mod-integrations` |
| Prefix API | `/api/v1/ai_assistant` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/ai_assistant` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 4 / 1 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/ai_assistant/status` | `ai_status` | staff | Manage | — | `Value` | — | — |
| GET | `/ai_assistant/settings` | `list_ai_settings` | staff | Manage | — | daftar `Value` | — | — |
| POST | `/ai_assistant/settings` | `save_ai_settings` | staff | Manage | AiSettingsRequest | `Value` | gateway | — |
| POST | `/ai_assistant/ask` | `ai_ask` | staff | SelfService | — | `Value` | gateway | — |

### A.3 DTO request

**`AiSettingsRequest`** — dipakai `POST /ai_assistant/settings`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `allow_staff` | `Option<bool>` | tidak | — |
| `allow_guardians` | `Option<bool>` | tidak | — |
| `daily_question_limit` | `Option<i32>` | tidak | — |

### A.4 DTO response

_Tidak ada DTO response terstruktur._

### A.5 Tabel dan kolom

**`ai_settings`** — migrasi `20261210000114_module_ai_assistant.sql`; RLS: ya; Pengaturan Asisten AI per ruang kerja (tanpa rahasia).

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `allow_staff` | `BOOLEAN` | ya | TRUE | — | — |
| `allow_guardians` | `BOOLEAN` | ya | FALSE | — | — |
| `daily_question_limit` | `INTEGER` | ya | 50 | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_type, scope_id)`

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `INTEGRATION_NOT_AVAILABLE` | — | {what} masih dalam tahap rencana dan belum tersambung ke layanan luar. | POST /ai_assistant/ask |
| `INVALID_LIMIT` | — | Batas pertanyaan harian 1 sampai 10.000. | POST /ai_assistant/settings |

### A.8 Konfigurasi UI web generik

Judul: **Asisten AI** — layar `/ai_assistant/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `pengaturan` | Pengaturan | `ai_settings` | ya |

<!-- AUTO:END -->
