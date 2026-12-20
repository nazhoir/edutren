# Poin Pelanggaran & Pengasuhan — `discipline`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `discipline` |
| Nama tampil | Poin Pelanggaran & Pengasuhan |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/student_affairs`, `/api/v1/portal/student_affairs` (portal) |
| Crate | `mod-student-affairs` |
| Skema data | `m_student_affairs` (milik modul induk `student_affairs`) |
| Menu | Plugin › Pendidikan › Poin Pelanggaran & Pengasuhan |
| Prasyarat | `student_affairs` |
| Status implementasi | Backend dan UI web generik tersedia. |

Modul ini adalah **facet**: tabel dan handler tetap di modul induk `student_affairs` (skema `m_student_affairs`), tetapi menu, izin pasang, dan langganan dipisah sebagai modul sendiri. Rute di bawah prefix induk ditolak `MODULE_NOT_ENABLED` bila facet ini tidak aktif, walaupun modul induk aktif (`edutren-shared/src/facets.rs`, `module_guard`, `authorize_table_module`). Migrasi `20261210000099_module_facets.sql` mengaktifkan facet otomatis untuk lembaga yang sudah memakai modul induk. Memasang modul induk ikut memasang facet-nya; menonaktifkan atau mencopot modul induk ikut menonaktifkan atau mencopot facet-nya.

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Mencatat poin pelanggaran dan prestasi serta surat peringatan dengan batas sanksi yang jelas.

**Termasuk.** Poin disiplin, surat peringatan, poin saya di portal.

**Tidak termasuk.** Ekstrakurikuler, organisasi, dan e-vote (`student_affairs`, `evote`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Poin | Pelanggaran (negatif) atau prestasi (positif) per siswa. | Ada |
| F-02 | Surat peringatan | SP berjenjang per siswa. | Ada |
| F-03 | Poin saya | Siswa/wali melihat poin dari portal. | Ada |
| F-04 | Ambang sanksi otomatis | SP terbit saat poin melewati batas. | Belum |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| saf_discipline_points | `saf_discipline_points` |  | — |
| saf_warning_letters | `saf_warning_letters` |  | — |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/discipline/points` (Poin disiplin) | daftar + form | `saf_discipline_points` |
| H-02 | `/modules/discipline/warning-letters` (Surat peringatan) | daftar + form | `saf_warning_letters` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_points | `POST /student_affairs/discipline-points` | `student_id` (wajib), `points` (wajib), `category` (wajib), `note`, `recorded_on` | `SAF_POINTS_INVALID`, `SAF_CATEGORY_INVALID`, `SAF_DATE_INVALID`, `SAF_STUDENT_NOT_FOUND` | Ada (API) |
| FM-02 create_letter | `POST /student_affairs/warning-letters` | `student_id` (wajib), `level` (wajib), `reason` (wajib), `signed_document_key` | `SAF_REASON_INVALID`, `SAF_STUDENT_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list points | `AcademicRead` | `GET /student_affairs/discipline-points` | Ada (API) |
| A-02 | create points | `AcademicWrite` | `POST /student_affairs/discipline-points` | Ada (API) |
| A-03 | list letters | `AcademicRead` | `GET /student_affairs/warning-letters` | Ada (API) |
| A-04 | create letter | `AcademicWrite` | `POST /student_affairs/warning-letters` | Ada (API) |
| A-05 | portal points | terautentikasi (portal, data milik sendiri) | `GET /portal/student_affairs/discipline-points` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `saf_discipline_points` | Ada | Ada | — | Belum (arsip lewat status) |
| `saf_warning_letters` | Ada | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Surat peringatan berjenjang `SP1`, `SP2`, `SP3`; setiap surat dicatat terpisah.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Poin dicatat per kejadian dan tidak dihapus. | tabel tanpa endpoint hapus | Ada |

## 12. Hak Akses

Izin yang dipakai: `AcademicRead`, `AcademicWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.
 Rute portal hanya mengembalikan data milik pengguna atau anak walinya.

## 13. Integrasi, Audit, dan Notifikasi

Memakai data siswa dari `students`. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Ambang sanksi otomatis belum ada. | SP diterbitkan manual. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `discipline` |
| Nama manifest | Poin Pelanggaran & Pengasuhan |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-student-affairs` |
| Prefix API | `/api/v1/student_affairs` |
| Prasyarat (informasi, tidak ditegakkan) | `student_affairs` |
| Peran terkait | — |
| UI web generik `/modules/discipline` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 5 / 0 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/student_affairs/discipline-points` | `list_points` | staff | AcademicRead | KeysetQuery | halaman `PointsRow` | — | — |
| POST | `/student_affairs/discipline-points` | `create_points` | staff | AcademicWrite | CreatePointsRequest | `PointsRow` | gateway | — |
| GET | `/student_affairs/warning-letters` | `list_letters` | staff | AcademicRead | KeysetQuery | halaman `LetterRow` | — | — |
| POST | `/student_affairs/warning-letters` | `create_letter` | staff | AcademicWrite | CreateLetterRequest | `LetterRow` | gateway | — |
| GET | `/portal/student_affairs/discipline-points` | `portal_points` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | Response | — | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /student_affairs/discipline-points`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreatePointsRequest`** — dipakai `POST /student_affairs/discipline-points`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `points` | `i16` | ya | — |
| `category` | `String` | ya | — |
| `note` | `Option<String>` | tidak | — |
| `recorded_on` | `Option<String>` | tidak | — |

**`CreateLetterRequest`** — dipakai `POST /student_affairs/warning-letters`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `level` | `String` | ya | — |
| `reason` | `String` | ya | — |
| `signed_document_key` | `Option<String>` | tidak | — |

### A.4 DTO response

- **`PointsRow`**: `id`, `student_id`, `points`, `category`, `note`?, `recorded_on`, `created_at`
- **`LetterRow`**: `id`, `student_id`, `level`, `reason`, `issued_on`, `signed_document_key`?, `created_at`

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `SAF_CATEGORY_INVALID` | FR-EDU-10 | Kategori wajib diisi, maksimal 60 karakter. | POST /student_affairs/discipline-points |
| `SAF_DATE_INVALID` | FR-EDU-10 | Tanggal harus YYYY-MM-DD. | POST /student_affairs/discipline-points |
| `SAF_POINTS_INVALID` | FR-EDU-10 | points harus 1-100. | POST /student_affairs/discipline-points |
| `SAF_REASON_INVALID` | FR-EDU-10 | Alasan wajib diisi, maksimal 2000 karakter. | POST /student_affairs/warning-letters |
| `SAF_STUDENT_NOT_FOUND` | — | Siswa tidak ditemukan pada ruang kerja ini. | POST /student_affairs/discipline-points; POST /student_affairs/warning-letters |

### A.8 Konfigurasi UI web generik

Judul: **Poin Pelanggaran & Pengasuhan** — layar `/discipline/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `poin` |  | `saf_discipline_points` | ya |
| `sp` |  | `saf_warning_letters` | ya |

<!-- AUTO:END -->
