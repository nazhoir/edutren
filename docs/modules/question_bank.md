# Bank Soal — `question_bank`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `question_bank` |
| Nama tampil | Bank Soal |
| Tier / kategori | Plugin / Web & Pembelajaran |
| Prefix API | `/api/v1/cbt` |
| Crate | `mod-cbt` |
| Skema data | `m_cbt` (milik modul induk `cbt`) |
| Menu | Plugin › Web & Pembelajaran › Bank Soal |
| Prasyarat | `cbt` |
| Status implementasi | Backend dan UI web generik tersedia. |

Modul ini adalah **facet**: tabel dan handler tetap di modul induk `cbt` (skema `m_cbt`), tetapi menu, izin pasang, dan langganan dipisah sebagai modul sendiri. Rute di bawah prefix induk ditolak `MODULE_NOT_ENABLED` bila facet ini tidak aktif, walaupun modul induk aktif (`edutren-shared/src/facets.rs`, `module_guard`, `authorize_table_module`). Migrasi `20261210000099_module_facets.sql` mengaktifkan facet otomatis untuk lembaga yang sudah memakai modul induk. Memasang modul induk ikut memasang facet-nya; menonaktifkan atau mencopot modul induk ikut menonaktifkan atau mencopot facet-nya.

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Menyimpan bank soal yang dapat dipakai bersama antar guru dan antar unit.

**Termasuk.** Bank soal dan butir soal.

**Tidak termasuk.** Sesi ujian dan penilaian (`cbt`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Bank soal | Nama, mapel, pemilik. | Ada |
| F-02 | Butir soal | Pertanyaan, pilihan, kunci. | Ada |
| F-03 | Berbagi antar unit | Bank soal dipakai unit lain di yayasan. | Belum |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| cbt_question_banks | `cbt_question_banks` |  | — |
| cbt_questions | `cbt_questions` |  | — |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/question_bank/question-banks` (Bank soal) | daftar + form | `cbt_question_banks` |
| H-02 | `/modules/question_bank/questions` (Soal) | daftar + form | `cbt_questions` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_bank | `POST /cbt/banks` | `name` (wajib), `subject` (wajib), `shared_with_foundation` | `CBT_BANK_NAME_INVALID`, `CBT_SUBJECT_INVALID`, `CBT_BANK_DUPLICATE` | Ada (API) |
| FM-02 create_question | `POST /cbt/banks/{id}/questions` | `question_type` (wajib), `prompt` (wajib), `options`, `answer_key`, `media_key` | `CBT_PROMPT_INVALID`, `CBT_BANK_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list banks | `AcademicRead` | `GET /cbt/banks` | Ada (API) |
| A-02 | create bank | `TeachingWrite` | `POST /cbt/banks` | Ada (API) |
| A-03 | list questions | `TeachingWrite` | `GET /cbt/banks/{id}/questions` | Ada (API) |
| A-04 | create question | `TeachingWrite` | `POST /cbt/banks/{id}/questions` | Ada (API) |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Impor soal | Impor dari berkas. | Belum |

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `cbt_question_banks` | Ada | Ada | — | Belum (arsip lewat status) |
| `cbt_questions` | — | Ada | status/aksi | Belum (arsip lewat status) |

## 10. Alur Status

Tidak ada siklus status.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Kunci jawaban hanya terbaca pengelola. | izin `TeachingWrite` pada daftar soal | Ada |

## 12. Hak Akses

Izin yang dipakai: `AcademicRead` (daftar bank), `TeachingWrite` (bank dan soal). Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Dipakai oleh `cbt` untuk menyusun ujian. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Berbagi antar unit belum ada. | Soal disalin manual. | P3 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `question_bank` |
| Nama manifest | Bank Soal & Konten Belajar |
| Tier | Plugin |
| Kategori | Web & Pembelajaran (`WebAndLearning`) |
| Crate | `mod-cbt` |
| Prefix API | `/api/v1/cbt` |
| Prasyarat (informasi, tidak ditegakkan) | `cbt` |
| Peran terkait | — |
| UI web generik `/modules/question_bank` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/web/panels/AttemptGradingPanel.svelte`, `frontend/apps/web/src/lib/modules/web/screens/SharedBanks.svelte` |
| Jumlah endpoint / tabel | 4 / 0 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/cbt/banks` | `list_banks` | staff | AcademicRead | KeysetQuery | halaman `BankRow` | — | — |
| POST | `/cbt/banks` | `create_bank` | staff | TeachingWrite | CreateBankRequest | `BankRow` | gateway | — |
| GET | `/cbt/banks/{id}/questions` | `list_questions` | staff | TeachingWrite | KeysetQuery | halaman `QuestionRow` | — | — |
| POST | `/cbt/banks/{id}/questions` | `create_question` | staff | TeachingWrite | CreateQuestionRequest | `QuestionRow` | gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /cbt/banks`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateBankRequest`** — dipakai `POST /cbt/banks`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `subject` | `String` | ya | — |
| `shared_with_foundation` | `bool` | tidak | — |

**`CreateQuestionRequest`** — dipakai `POST /cbt/banks/{id}/questions`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `question_type` | `String` | ya | — |
| `prompt` | `String` | ya | — |
| `options` | `Option<Value>` | tidak | — |
| `answer_key` | `Option<Value>` | tidak | — |
| `media_key` | `Option<String>` | tidak | — |

### A.4 DTO response

- **`BankRow`**: `id`, `name`, `subject`, `shared_with_foundation`, `created_at`
- **`QuestionRow`**: `id`, `bank_id`, `question_type`, `prompt`, `options`, `answer_key`, `media_key`?, `created_at`

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `CBT_BANK_DUPLICATE` | FR-EDU-08 | Nama bank soal sudah ada pada ruang kerja ini. | POST /cbt/banks |
| `CBT_BANK_NAME_INVALID` | FR-EDU-08 | Nama bank soal wajib, maks 80 karakter. | POST /cbt/banks |
| `CBT_BANK_NOT_FOUND` | — | Bank soal tidak ditemukan. | POST /cbt/banks/{id}/questions |
| `CBT_SUBJECT_INVALID` | FR-EDU-08 | Mapel wajib, maks 80 karakter. | POST /cbt/banks |

### A.8 Konfigurasi UI web generik

Judul: **Bank Soal & Konten Belajar** — layar `/question_bank/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `bank-soal` |  | `cbt_question_banks` | ya |
| `soal` |  | `cbt_questions` | ya |

<!-- AUTO:END -->
