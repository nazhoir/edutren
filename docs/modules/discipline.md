# Poin Pelanggaran & Pengasuhan — `discipline`

> Spesifikasi fungsional dan UI modul. Versi 2 (2026-12-21).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `discipline` |
| Nama tampil | Poin Pelanggaran & Pengasuhan |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/discipline`, `/api/v1/portal/discipline` (portal) |
| Crate | `mod-discipline` (sidecar `edutren-mod-discipline`) |
| Skema data | `m_discipline` |
| Menu | Plugin › Pendidikan › Poin Pelanggaran & Pengasuhan |
| Prasyarat | `students`; disarankan bersama `counseling` |
| Status implementasi | Backend, rujukan ke BK, portal, dan UI web generik tersedia. |

Sejak versi 2 modul ini **berdiri sendiri** untuk semua jenis lembaga (sekolah, pesantren, perguruan tinggi), bukan lagi facet Kesiswaan. Migrasi `20261210000115_discipline_module.sql` memindahkan tabel `saf_discipline_points` dan `saf_warning_letters` dari `m_student_affairs` ke `m_discipline` tanpa mengubah data, menyalin catatan pelanggaran pesantren (`m_boarding.pst_violations`) ke `saf_discipline_points` lalu menghapus tabel lama, dan memasang modul ini di ruang kerja yang memasang Kesiswaan atau Pesantren (aktif bila modul asalnya aktif, terpasang nonaktif bila modul asalnya sedang dinonaktifkan). Data tetap per lembaga (`scope_type`, `scope_id`); yayasan tidak membaca catatan lembaga.

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Satu tempat mencatat pelanggaran dan prestasi peserta didik, sanksi atau takzir, penanganannya, dan surat peringatan, lalu menghubungkannya ke BK bila perlu pendampingan.

**Termasuk.** Catatan poin, sanksi, status penanganan, surat peringatan, rujukan ke BK, poin saya di portal siswa dan wali.

**Tidak termasuk.** Ekstrakurikuler, organisasi, dan e-vote (`student_affairs`, `evote`); sesi dan kasus konseling (`counseling`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Catatan poin | Pelanggaran atau prestasi per siswa, 0–100 poin per catatan, kategori, uraian, sanksi. | Ada |
| F-02 | Surat peringatan | SP berjenjang per siswa. | Ada |
| F-03 | Poin saya | Siswa/wali melihat poin dari portal. | Ada |
| F-04 | Status penanganan | `OPEN` → `PROCESSED` → `CLOSED`, sanksi dapat dilengkapi saat diproses. | Ada |
| F-05 | Rujuk ke BK | Satu catatan dirujuk sekali; BK menerima sesi bersumber `DISCIPLINE_ALERT`. | Ada |
| F-07 | Kabar untuk wali | Wali dengan akun aktif diberi tahu sekali per catatan baru; uraian catatan tidak ikut dikirim. | Ada |
| F-06 | Ambang sanksi otomatis | SP terbit saat poin melewati batas. | Belum |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Catatan poin | `saf_discipline_points` | `sanction`, `status`, `referred_at`; catatan pesantren lama ikut di sini | `OPEN` → `PROCESSED` → `CLOSED` |
| Surat peringatan | `saf_warning_letters` | `level` SP1–SP3 | — |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/discipline/poin` (Catatan poin) | daftar + form + aksi Ubah penanganan, Rujuk ke BK | `saf_discipline_points` |
| H-02 | `/modules/discipline/sp` (Surat peringatan) | daftar + form | `saf_warning_letters` |
| H-03 | Portal `/teacher/student-affairs` | daftar modul untuk guru | `saf_discipline_points` |
| H-04 | Portal `/student/student-affairs`, `/guardian/student-affairs` | poin saya / poin anak | `saf_discipline_points` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_points | `POST /discipline/points` | `student_id` (wajib), `points` (wajib, 0–100), `category` (wajib), `note`, `recorded_on`, `sanction` | `SAF_POINTS_INVALID`, `SAF_CATEGORY_INVALID`, `SAF_DATE_INVALID`, `SAF_STUDENT_NOT_FOUND` | Ada |
| FM-02 create_letter | `POST /discipline/warning-letters` | `student_id` (wajib), `level` (wajib), `reason` (wajib), `signed_document_key` | `SAF_REASON_INVALID`, `SAF_STUDENT_NOT_FOUND` | Ada |
| FM-03 set_point_status | `POST /discipline/points/{id}/status` | `status` (wajib), `sanction` | `SAF_VALUE_INVALID`, `SAF_POINT_NOT_FOUND` | Ada |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Daftar poin (saring `student_id`, `status`) | `AcademicRead` | `GET /discipline/points` | Ada |
| A-02 | Catat poin | `AcademicWrite` | `POST /discipline/points` | Ada |
| A-03 | Ubah penanganan | `AcademicWrite` | `POST /discipline/points/{id}/status` | Ada |
| A-04 | Rujuk ke BK | `AcademicWrite` | `POST /discipline/points/{id}/refer` | Ada |
| A-05 | Daftar SP | `AcademicRead` | `GET /discipline/warning-letters` | Ada |
| A-06 | Terbitkan SP | `AcademicWrite` | `POST /discipline/warning-letters` | Ada |
| A-07 | Poin saya | terautentikasi (portal, data milik sendiri) | `GET /portal/discipline/points` | Ada |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `saf_discipline_points` | Ada | Ada | Status dan sanksi lewat aksi | Tidak (riwayat ditutup lewat status) |
| `saf_warning_letters` | Ada | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Catatan poin: `OPEN` (baru dicatat) → `PROCESSED` (sedang ditangani, otomatis saat dirujuk ke BK) → `CLOSED`. Catatan sekolah sebelum versi 2 dianggap `CLOSED`. Surat peringatan berjenjang `SP1`, `SP2`, `SP3`; setiap surat dicatat terpisah.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Poin dicatat per kejadian dan tidak dihapus. | tabel tanpa endpoint hapus | Ada |
| R-02 | Catatan baru 0–100 poin; catatan pesantren lama tetap dengan nilai aslinya. | `create_points` | Ada |
| R-03 | Rujukan ke BK hanya bila modul BK aktif di lembaga itu, dan satu catatan sekali. | `refer_point` (`SAF_COUNSELING_DISABLED`, `SAF_POINT_ALREADY_REFERRED`), kunci idempotensi outbox | Ada |

## 12. Hak Akses

Izin yang dipakai: `AcademicRead`, `AcademicWrite`. Semua data dibatasi cakupan lembaga lewat RLS; yayasan tidak membaca catatan lembaga.
 Rute portal hanya mengembalikan data milik pengguna atau anak walinya.

## 13. Integrasi, Audit, dan Notifikasi

Memakai data siswa dari `students`. Audit gateway mencatat setiap endpoint tulis.

**Notifikasi wali.** `POST /discipline/points` mengantrekan `GuardianNotice` (target outbox `guardian_notices`, templat `discipline.point.recorded`); worker gateway mengirimnya ke wali siswa itu (K-99).

**Hubungan dengan BK (`counseling`).** Kedua modul terpisah dan bisa diaktifkan sendiri-sendiri. `POST /discipline/points/{id}/refer` menandai `referred_at`, menaikkan status ke `PROCESSED`, dan mengantrekan event `discipline.point.referred.v1` (skema `crates/modules/mod-discipline/contracts/discipline-referral.v1.schema.json`) di `core_integration_outbox` dengan target `counseling`. Worker gateway meneruskannya ke `mod_counseling::apply_discipline_referral`, yang membuat sesi BK bersumber `DISCIPLINE_ALERT` dengan `source_ref` = id catatan; event yang terkirim ulang tidak membuat sesi ganda. Bila BK dinonaktifkan sebelum event diproses, worker mengembalikan `BK_MODULE_DISABLED` sehingga outbox mencoba ulang lalu menyimpannya sebagai dead-letter, bukan menandainya selesai tanpa sesi. Tidak ada query lintas skema. BK membaca poin satu siswa dengan `GET /discipline/points?student_id=`.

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
| Crate | `mod-discipline` |
| Prefix API | `/api/v1/discipline`, `/api/v1/portal/discipline` |
| Prasyarat (informasi, tidak ditegakkan) | `students` |
| Peran terkait | — |
| UI web generik `/modules/discipline` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 7 / 2 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/discipline/points` | `list_points` | staff | AcademicRead | PointsQuery | halaman `PointsRow` | — | — |
| POST | `/discipline/points` | `create_points` | staff | AcademicWrite | CreatePointsRequest | `PointsRow` | gateway | — |
| POST | `/discipline/points/{id}/status` | `set_point_status` | staff | AcademicWrite | PointStatusRequest | `PointsRow` | gateway | — |
| POST | `/discipline/points/{id}/refer` | `refer_point` | staff | AcademicWrite | path:Uuid | `PointsRow` | gateway | — |
| GET | `/discipline/warning-letters` | `list_letters` | staff | AcademicRead | KeysetQuery | halaman `LetterRow` | — | — |
| POST | `/discipline/warning-letters` | `create_letter` | staff | AcademicWrite | CreateLetterRequest | `LetterRow` | gateway | — |
| GET | `/portal/discipline/points` | `portal_points` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | Response | — | — |

### A.3 DTO request

**`PointsQuery`** — dipakai `GET /discipline/points`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |
| `student_id` | `Option<Uuid>` | tidak | Filter one student (e.g. from the BK screen). |
| `status` | `Option<String>` | tidak | — |

**`CreatePointsRequest`** — dipakai `POST /discipline/points`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `points` | `i32` | ya | — |
| `category` | `String` | ya | — |
| `note` | `Option<String>` | tidak | — |
| `recorded_on` | `Option<String>` | tidak | — |
| `sanction` | `Option<String>` | tidak | The sanction given (e.g. pesantren ta'zir), may be empty. |

**`PointStatusRequest`** — dipakai `POST /discipline/points/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |
| `sanction` | `Option<String>` | tidak | The sanction may be completed while the case is being handled. |

**`KeysetQuery`** — dipakai `GET /discipline/warning-letters`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateLetterRequest`** — dipakai `POST /discipline/warning-letters`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `level` | `String` | ya | — |
| `reason` | `String` | ya | — |
| `signed_document_key` | `Option<String>` | tidak | — |
| `issued_on` | `Option<chrono::NaiveDate>` | tidak | — |

### A.4 DTO response

- **`PointsRow`**: `id`, `student_id`, `points`, `category`, `note`?, `recorded_on`, `sanction`?, `status`, `referred_at`?, `created_at`
- **`LetterRow`**: `id`, `student_id`, `level`, `reason`, `issued_on`, `signed_document_key`?, `created_at`

### A.5 Tabel dan kolom

**`saf_discipline_points`** — migrasi `20261209000080_fase4_student_affairs.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `points` | `SMALLINT` | ya | — | — | — |
| `category` | `VARCHAR(60)` | ya | — | — | — |
| `note` | `TEXT` | tidak | — | — | — |
| `recorded_on` | `DATE` | ya | CURRENT_DATE | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |
| `sanction` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'OPEN' | — | — |
| `referred_at` | `TIMESTAMPTZ` | tidak | — | — | — |

**`saf_warning_letters`** — migrasi `20261209000080_fase4_student_affairs.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `level` | `VARCHAR(10)` | ya | — | `SP1`, `SP2`, `SP3` | — |
| `reason` | `TEXT` | ya | — | — | — |
| `issued_on` | `DATE` | ya | CURRENT_DATE | — | — |
| `signed_document_key` | `VARCHAR(200)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `saf_discipline_points.student_id` | `mod_students` | `students` | ya |
| `saf_discipline_points.person_id` | `core_persons` | `core` | tidak |
| `saf_warning_letters.student_id` | `mod_students` | `students` | ya |
| `saf_warning_letters.person_id` | `core_persons` | `core` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `SAF_CATEGORY_INVALID` | FR-EDU-10 | Kategori wajib diisi, maksimal 60 karakter. | POST /discipline/points |
| `SAF_COUNSELING_DISABLED` | — | Modul BK belum aktif di lembaga ini. | POST /discipline/points/{id}/refer |
| `SAF_DATE_INVALID` | FR-EDU-10 | Tanggal harus YYYY-MM-DD. | POST /discipline/points |
| `SAF_POINTS_INVALID` | FR-EDU-10 | points harus 0-100. | POST /discipline/points |
| `SAF_POINT_ALREADY_REFERRED` | — | Catatan poin ini sudah dirujuk ke BK. | POST /discipline/points/{id}/refer |
| `SAF_POINT_NOT_FOUND` | — | Catatan poin tidak ditemukan. | POST /discipline/points/{id}/refer; POST /discipline/points/{id}/status |
| `SAF_REASON_INVALID` | FR-EDU-10 | Alasan wajib diisi, maksimal 2000 karakter. | POST /discipline/warning-letters |
| `SAF_STUDENT_NOT_FOUND` | — | Siswa tidak ditemukan pada ruang kerja ini. | POST /discipline/points; POST /discipline/warning-letters |

### A.8 Konfigurasi UI web generik

Judul: **Poin Pelanggaran & Pengasuhan** — layar `/discipline/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `poin` | Catatan poin | `saf_discipline_points` | ya |
| `sp` | Surat peringatan | `saf_warning_letters` | ya |

<!-- AUTO:END -->
