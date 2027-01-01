# Kursus / LKP — `courses`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-14).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `courses` |
| Nama tampil | Kursus / LKP |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/courses`, `/api/v1/portal/courses` |
| Crate | `mod-courses` |
| Rute web | `/modules/courses` (+ layar per `key`, lihat §5) |
| Menu | Plugin › Pendidikan › Kursus / LKP |
| Prasyarat (informasi) | `students` |
| Dipakai oleh | — |
| Status implementasi | Backend: program, angkatan, pendaftaran, penilaian unit kompetensi, sertifikat, portal peserta. UI web: generik (`DynamicModuleView`) untuk semua layar. Sesi dan presensinya ditulis instruktur lewat endpoint modul (K-79). Unit kompetensi, penyaluran, dan evaluasi instruktur belum punya endpoint modul; ditulis lewat jalur generik `/api/v1/rows/courses/<tabel>`. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Lembaga kursus dan pelatihan (LKP) menyelenggarakan program berbasis unit kompetensi:
angkatan/gelombang, pendaftaran peserta, sesi pertemuan, penilaian per unit, dan sertifikat kelulusan.

**Termasuk.** Program + biaya + durasi, angkatan dengan instruktur dan kuota, pendaftaran peserta,
penilaian unit (K/BK), penerbitan sertifikat bernomor + QR, penyaluran kerja, evaluasi instruktur,
portal peserta.

**Tidak termasuk.** Tagihan program (lewat `invoicing`), berkas sertifikat PDF bersegel (lewat `sign`),
presensi harian kehadiran (lewat `attendance`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Program kursus | Kode unik per ruang kerja, nama, durasi jam, biaya, deskripsi, status. | Ada | — |
| F-02 | Unit kompetensi | Daftar unit per program dengan ambang nilai (`min_score`). | Sebagian (tabel ada, tanpa endpoint) | — |
| F-03 | Angkatan/gelombang | Program, nama, instruktur, rentang tanggal, kuota. | Ada | — |
| F-04 | Pendaftaran peserta | Satu baris per (angkatan, siswa); status aktif/selesai/berhenti. | Ada | — |
| F-05 | Sesi & jurnal | Pertemuan per angkatan: nomor sesi (otomatis bila kosong), tanggal, topik, catatan. | Ada | — |
| F-06 | Presensi sesi | PRESENT/LATE/PERMIT/SICK/ABSENT per peserta; satu layar untuk satu pertemuan (**Isi presensi**). | Ada | — |
| F-07 | Penilaian unit | Skor per unit per pendaftaran; hasil `K`/`BK` dihitung dari `min_score`. | Ada | — |
| F-08 | Sertifikat | Nomor sertifikat + QR per pendaftaran; hanya `Approve` yang menerbitkan. | Ada | — |
| F-09 | Penyaluran kerja | Penempatan peserta di perusahaan setelah lulus. | Sebagian (tabel ada, tanpa endpoint) | — |
| F-10 | Evaluasi instruktur | Skor + komentar peserta per angkatan. | Sebagian (tabel ada, tanpa endpoint) | — |
| F-11 | Portal peserta | Peserta melihat hasil penilaian unit miliknya/anaknya sendiri. | Ada | — |
| F-12 | Pencabutan sertifikat | `ISSUED → REVOKED` dengan alasan. | Belum | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Program | `crs_programs` | `code` | `ACTIVE`/`INACTIVE` |
| Unit kompetensi | `crs_competency_units` | `code` per program | — |
| Angkatan | `crs_batches` | — | `DRAFT → OPEN → RUNNING → COMPLETED` (`CANCELLED`) |
| Pendaftaran | `crs_enrollments` | unik per (angkatan, siswa) | `ACTIVE`, `COMPLETED`, `DROPPED` |
| Sesi | `crs_sessions` | nomor sesi per angkatan | — |
| Presensi sesi | `crs_session_attendance` | unik per (sesi, siswa) | PRESENT/LATE/PERMIT/SICK/ABSENT |
| Penilaian | `crs_assessments` | unik `(enrollment_id, unit_id)` | hasil `K`/`BK` |
| Sertifikat | `crs_certificates` | nomor sertifikat | `ISSUED` → `REVOKED` |
| Penyaluran kerja | `crs_placements` | — | `PLACED`, `ACTIVE`, `ENDED` |
| Evaluasi instruktur | `crs_ratings` | — | — |

Relasi: angkatan → program, `mod_employees` (instruktur); pendaftaran → angkatan, `mod_students`;
sesi → angkatan; presensi → sesi, `mod_students`; penilaian → pendaftaran, unit; sertifikat → pendaftaran;
penyaluran & evaluasi → `mod_students`.

```mermaid
erDiagram
    crs_programs ||--o{ crs_competency_units : unit
    crs_programs ||--o{ crs_batches : angkatan
    mod_employees ||--o{ crs_batches : instruktur
    crs_batches ||--o{ crs_enrollments : peserta
    mod_students ||--o{ crs_enrollments : siswa
    crs_batches ||--o{ crs_sessions : sesi
    crs_sessions ||--o{ crs_session_attendance : presensi
    crs_enrollments ||--o{ crs_assessments : nilai
    crs_competency_units ||--o{ crs_assessments : unit
    crs_enrollments ||--o| crs_certificates : sertifikat
    crs_batches ||--o{ crs_ratings : evaluasi
```

## 5. Halaman dan UI

Layar dirender `DynamicModuleView` dari konfigurasi `frontend/apps/web/src/lib/shared/modules/courses.ts`; kolom, form, dan
aksi diturunkan dari skema tabel + `capabilities.ts`.

| ID | Rute web | Key | Tabel | Jenis | Izin lihat |
|---|---|---|---|---|---|
| H-01 | `/modules/courses` | — | — | beranda modul (kartu layar) | `AcademicRead` |
| H-02 | `/modules/courses/programs` | `program` | `crs_programs` | list + form | `AcademicRead` |
| H-03 | `/modules/courses/unit-kompetensi` | `unit-kompetensi` | `crs_competency_units` | list + form | `AcademicRead` |
| H-04 | `/modules/courses/cohorts` | `angkatan` | `crs_batches` | list + form | `AcademicRead` |
| H-05 | `/modules/courses/participants` | `peserta` | `crs_enrollments` | list + form | `AcademicRead` |
| H-06 | `/modules/courses/sessions` | `sesi` | `crs_sessions` | list + form | `AcademicRead` |
| H-07 | `/modules/courses/assessments` | `penilaian` | `crs_assessments` | list + form (unit) | `AcademicRead` |
| H-08 | `/modules/courses/competency-summary` (custom `courses/competency`) | `rekap-kompetensi` | `crs_assessments` | list (rekap per peserta) | `AcademicRead` |
| H-09 | `/modules/courses/certificates` | `sertifikat` | `crs_certificates` | list + aksi terbitkan | `AcademicRead` |
| H-10 | `/modules/courses/placement` | `penyaluran` | `crs_placements` | list + form | `AcademicRead` |
| H-11 | `/modules/courses/evaluations` | `evaluasi` | `crs_ratings` | list + form | `AcademicRead` |
| H-12 | `/modules/courses/board` (custom `courses/board`) | `papan` | `crs_batches` | dasbor angkatan | `AcademicRead` |
| H-13 | `/student/competencies` (ada; memanggil `/api/v1/portal/courses/assessments`) | — | `crs_assessments` | portal peserta: hasil unit saya | `PortalSelf` |
| H-14 | (tersembunyi) | `presensi` | `crs_session_attendance` | tab anak sesi | `AcademicRead` |

**H-01 Papan angkatan:** kartu jumlah angkatan berjalan, peserta aktif, sertifikat terbit bulan ini.
**H-04 Angkatan:** filter program, status, instruktur; kolom Nama, Program, Instruktur, Periode, Kuota,
Status; aksi Ubah, Lihat peserta.
**H-06 Sesi:** tombol **Isi presensi** membuka semua peserta angkatan; tab Presensi (H-14) memuat hasilnya per sesi.
**H-07 Penilaian:** pilih angkatan + unit → baris peserta; skor 0–100; hasil `K` bila skor ≥ `min_score`.
**H-09 Sertifikat:** tombol **Terbitkan** hanya untuk `Approve`; nomor unik + QR.

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Program | `POST /courses/programs` | Kode* , Nama* , Durasi jam, Biaya (`fee_minor`), Deskripsi | `INVALID_FEE` (biaya negatif) | Ada |
| FM-02 Angkatan | `POST /courses/batches` | Program* (picker), Nama* , Instruktur (picker pegawai), Mulai* , Selesai* , Kuota | `INVALID_DATE_RANGE` | Ada |
| FM-03 Pendaftaran | `POST /courses/enrollments` | Angkatan* (picker), Siswa* (picker), Tanggal daftar | unik (angkatan, siswa) | Ada |
| FM-04 Penilaian unit | `POST /courses/assessments` | Pendaftaran* (picker), Unit* (picker), Skor* (0–100), Tanggal | `NOT_FOUND` (unit tidak ada); unik (pendaftaran, unit) | Ada |
| FM-05 Sertifikat | `POST /courses/certificates` | Pendaftaran* (picker), Nomor* , Tanggal terbit* | `Approve`; nomor unik | Ada |
| FM-06 Unit kompetensi | `/api/v1/rows/courses/crs_competency_units` | Program* , Kode* , Judul* , Ambang nilai | — | Sebagian (jalur generik) |
| FM-07 Sesi | `POST /courses/sessions`, `PATCH /courses/sessions/{id}` | Angkatan* , Nomor sesi (lanjutan bila kosong), Tanggal* , Topik* , Catatan | `COURSES_SESSION_NO_INVALID`, `DUPLICATE_VALUE`, `REFERENCE_NOT_FOUND` | Ada |
| FM-08 Presensi sesi | `POST /courses/sessions/{id}/attendance` | `marks[]` (peserta, status) | `COURSES_SESSION_NOT_FOUND`, `SHEET_STUDENT_UNKNOWN`, `SHEET_STUDENT_TWICE`, `VALUE_UNKNOWN` | Ada |
| FM-08b Presensi satu peserta | `POST /courses/session-attendance`, `PATCH /courses/session-attendance/{id}` | Sesi* , Siswa* , Status* | `COURSES_NOT_ENROLLED`, `DUPLICATE_VALUE` | Ada |
| FM-09 Penyaluran kerja | `/api/v1/rows/courses/crs_placements` | Siswa* , Perusahaan* , Posisi, Mulai, Status | — | Sebagian (jalur generik) |
| FM-10 Evaluasi instruktur | `/api/v1/rows/courses/crs_ratings` | Angkatan* , Siswa* , Skor* , Komentar | — | Sebagian (jalur generik) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Konfirmasi | Endpoint | Status |
|---|---|---|---|---|---|
| A-01 | Lihat/tambah program | `AcademicRead` / `AcademicWrite` | — | `GET /courses/programs`, `POST /courses/programs` | Ada |
| A-02 | Lihat/tambah angkatan | `AcademicRead` / `AcademicWrite` | — | `GET /courses/batches`, `POST /courses/batches` | Ada |
| A-03 | Lihat/tambah pendaftaran | `AcademicRead` / `AcademicWrite` | — | `GET /courses/enrollments`, `POST /courses/enrollments` | Ada |
| A-04 | Lihat/isi penilaian | `AcademicRead` / `AcademicWrite` | — | `GET /courses/assessments`, `POST /courses/assessments` | Ada |
| A-05 | Lihat sertifikat | `AcademicRead` | — | `GET /courses/certificates` | Ada |
| A-06 | Terbitkan sertifikat | `Approve` | ya: nomor & peserta | `POST /courses/certificates` | Ada |
| A-07 | Ubah program/angkatan/pendaftaran | `AcademicWrite` | — | `PATCH /api/v1/rows/courses/<tabel>/{id}` | Ada (jalur generik) |
| A-08 | Hapus draf | `AcademicWrite` | ya | `DELETE /api/v1/rows/courses/<tabel>/{id}` | Ada (jalur generik, ditolak bila dirujuk) |
| A-09 | Cabut sertifikat | `Approve` | ya + alasan | target, belum ada di kode: `POST /courses/certificates/{id}/revoke` | Belum |
| A-10 | Portal peserta | `PortalSelf` | — | `GET /portal/courses/assessments` | Ada |
| A-11 | Sesi: daftar, detail | `AcademicRead` | — | `GET /courses/sessions`, `GET /courses/sessions/{id}` | Ada |
| A-12 | Sesi: tambah, ubah, hapus | `AcademicWrite` | hapus: ya | `POST /courses/sessions`, `PATCH /courses/sessions/{id}`, `DELETE /courses/sessions/{id}` | Ada |
| A-13 | **Isi presensi** satu sesi | `AcademicRead` / `AcademicWrite` | — | `GET /courses/sessions/{id}/attendance`, `POST /courses/sessions/{id}/attendance` | Ada |
| A-14 | Presensi satu peserta: daftar, detail | `AcademicRead` | — | `GET /courses/session-attendance`, `GET /courses/session-attendance/{id}` | Ada |
| A-15 | Presensi satu peserta: tambah, ubah, hapus | `AcademicWrite` | hapus: ya | `POST /courses/session-attendance`, `PATCH /courses/session-attendance/{id}`, `DELETE /courses/session-attendance/{id}` | Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Impor peserta | CSV `nis`/`nik`, angkatan; validasi semua baris dulu. | Belum |
| B-02 | Ekspor rekap kompetensi | Per angkatan: peserta × unit, hasil K/BK, sertifikat. | Belum |
| B-03 | Sertifikat massal | Peserta `COMPLETED` yang semua unitnya `K`. | Belum |
| B-04 | Presensi massal | Satu lembar per sesi; peserta yang kosong dapat diisi sekaligus. | Ada |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Program | Ada | Ada | generik | Ada (generik) | hapus bila tanpa angkatan |
| Unit kompetensi | generik | generik | generik | generik | generik |
| Angkatan | Ada | Ada | generik | Ada (generik) | hapus hanya `DRAFT` |
| Pendaftaran | Ada | Ada | generik | Ada (generik) | `DROPPED`, bukan hapus |
| Sesi & presensi | Ada | Ada | Ada | Ada | hapus Ada; presensi sesi ikut terhapus |
| Penilaian | Ada | Ada | generik | **Tidak boleh** (unik per unit) | hapus bila salah input; jejak audit |
| Sertifikat | Ada (`Approve`) | Ada | generik | **Tidak boleh** | cabut, bukan hapus |
| Penyaluran & evaluasi | generik | generik | generik | generik | generik |

## 10. Alur Status

- Angkatan: `DRAFT → OPEN → RUNNING → COMPLETED`; `CANCELLED` dari DRAFT/OPEN.
- Pendaftaran: `ACTIVE → COMPLETED` atau `DROPPED`.
- Penilaian: tanpa status; hasil `K` (kompeten) / `BK` (belum kompeten) dihitung dari `min_score` unit.
- Sertifikat: `ISSUED → REVOKED` (target).
- Penyaluran: `PLACED → ACTIVE → ENDED`.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Biaya program tidak boleh negatif. | `INVALID_FEE` | Ada |
| R-02 | Selesai ≥ mulai. | `INVALID_DATE_RANGE` | Ada |
| R-03 | Satu peserta satu penilaian per unit. | UNIQUE `(enrollment_id, unit_id)` | Ada |
| R-04 | Sertifikat hanya oleh `Approve`, nomor unik. | guard + UNIQUE | Ada |
| R-05 | Unit harus milik program angkatan peserta. | `NOT_FOUND` pada unit tak dikenal | Sebagian (unit dicek ada, bukan kecocokan program) |
| R-06 | Peserta melihat hasil sendiri/anaknya saja. | `PortalSelf` + `OWNED_STUDENT` | Ada |

## 12. Hak Akses

Baca `AcademicRead`; tulis `AcademicWrite`; sertifikat `Approve`. Portal `PortalSelf` dengan identitas
dari token (bukan parameter). Semua endpoint staf memakai scope dari token.

## 13. Integrasi, Audit, dan Notifikasi

`students` (peserta), `invoicing` (biaya program, target), `sign` (PDF sertifikat, target),
`employees` (instruktur). Audit gateway `module_guard` untuk setiap tulis + audit domain bila ada.
Notifikasi (target): peserta saat angkatan dibuka, sertifikat terbit.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Tidak ada endpoint modul untuk unit, penyaluran, evaluasi. Sesi dan presensi ditutup K-79. | Ditulis lewat jalur generik tanpa aturan domain. | P1 | — |
| G-02 | Sertifikat belum bisa dicabut; tidak ada PDF bersegel. | Sertifikat salah tidak dapat ditarik. | P1 | — |
| G-03 | Tidak ada impor/ekspor dan sertifikat massal. | Pendaftaran manual. | P2 | — |
| G-04 | Unit tidak divalidasi terhadap program angkatan peserta. | Nilai bisa tercatat di unit program lain. | P2 | — |
| G-05 | Belum ada tagihan biaya program. | Biaya ditagih manual lewat `invoicing`. | P2 | — |
| G-06 | `DELETE /courses/programs/{id}` menghapus program secara fisik. Ditutup: program yang masih punya batch ditolak `COURSE_PROGRAM_HAS_BATCHES` (409), id di luar ruang kerja `COURSE_PROGRAM_NOT_FOUND` (404). Audit tidak perlu ditambah karena `module_guard` sudah mencatat setiap DELETE modul. | Sebelumnya galat FK jatuh ke 500 dan id tak dikenal tercatat sukses. | P1 | selesai (uji `courses_program_delete`) |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `courses` |
| Nama manifest | Kursus/LKP |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-courses` |
| Prefix API | `/api/v1/courses`, `/api/v1/portal/courses` |
| Prasyarat (informasi, tidak ditegakkan) | `students` |
| Peran terkait | — |
| UI web generik `/modules/courses` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/education/screens/marks/SessionAttendance.svelte` |
| Jumlah endpoint / tabel | 24 / 10 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/courses/programs` | `list_programs` | staff | AcademicRead | — | daftar `ProgramRow` | — | — |
| POST | `/courses/programs` | `create_program` | staff | AcademicWrite | CreateProgramRequest | `ProgramRow` | gateway | — |
| DELETE | `/courses/programs/{id}` | `delete_program` | staff | AcademicWrite | path:Uuid | `Value` | gateway | — |
| GET | `/courses/batches` | `list_batches` | staff | AcademicRead | — | daftar `BatchRow` | — | — |
| POST | `/courses/batches` | `create_batch` | staff | AcademicWrite | CreateBatchRequest | `BatchRow` | gateway | — |
| GET | `/courses/enrollments` | `list_enrollments` | staff | AcademicRead | KeysetQuery | halaman `EnrollmentRow` | — | — |
| POST | `/courses/enrollments` | `create_enrollment` | staff | AcademicWrite | CreateEnrollmentRequest | `EnrollmentRow` | gateway | — |
| GET | `/courses/certificates` | `list_certificates` | staff | AcademicRead | KeysetQuery | halaman `CertificateRow` | — | — |
| POST | `/courses/certificates` | `issue_certificate` | staff | Approve | IssueCertificateRequest | `CertificateRow` | gateway | — |
| GET | `/courses/assessments` | `list_assessments` | staff | AcademicRead | KeysetQuery | halaman `AssessmentRow` | — | — |
| POST | `/courses/assessments` | `record_assessment` | staff | AcademicWrite | RecordAssessmentRequest | `Value` | gateway | — |
| GET | `/courses/sessions` | `list_course_sessions` | staff | AcademicRead | ListQuery | halaman `Value` | — | — |
| POST | `/courses/sessions` | `create_course_session` | staff | AcademicWrite | CourseSessionRequest | `Value` | gateway | — |
| GET | `/courses/sessions/{id}` | `show_course_session` | staff | AcademicRead | path:Uuid | `Value` | — | — |
| PATCH | `/courses/sessions/{id}` | `update_course_session` | staff | AcademicWrite | CourseSessionRequest | `Value` | gateway | — |
| DELETE | `/courses/sessions/{id}` | `delete_course_session` | staff | AcademicWrite | path:Uuid | `Value` | gateway | — |
| GET | `/courses/sessions/{id}/attendance` | `show_attendance_sheet` | staff | AcademicRead | path:Uuid | `Sheet` | — | — |
| POST | `/courses/sessions/{id}/attendance` | `save_attendance_sheet` | staff | AcademicWrite | AttendanceSheetRequest | `Sheet` | gateway | — |
| GET | `/courses/session-attendance` | `list_session_attendances` | staff | AcademicRead | ListQuery | halaman `Value` | — | — |
| POST | `/courses/session-attendance` | `create_session_attendance` | staff | AcademicWrite | SessionAttendanceRequest | `Value` | gateway | — |
| GET | `/courses/session-attendance/{id}` | `show_session_attendance` | staff | AcademicRead | path:Uuid | `Value` | — | — |
| PATCH | `/courses/session-attendance/{id}` | `update_session_attendance` | staff | AcademicWrite | SessionAttendanceRequest | `Value` | gateway | — |
| DELETE | `/courses/session-attendance/{id}` | `delete_session_attendance` | staff | AcademicWrite | path:Uuid | `Value` | gateway | — |
| GET | `/portal/courses/assessments` | `portal_assessments` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | Response | — | — |

### A.3 DTO request

**`CreateProgramRequest`** — dipakai `POST /courses/programs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `code` | `String` | ya | — |
| `name` | `String` | ya | — |
| `duration_hours` | `Option<i32>` | tidak | — |
| `fee_minor` | `Option<i64>` | tidak | — |
| `description` | `Option<String>` | tidak | — |

**`CreateBatchRequest`** — dipakai `POST /courses/batches`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `program_id` | `Uuid` | ya | — |
| `name` | `String` | ya | — |
| `instructor_employee_id` | `Option<Uuid>` | tidak | — |
| `starts_on` | `NaiveDate` | ya | — |
| `ends_on` | `NaiveDate` | ya | — |
| `quota` | `Option<i32>` | tidak | — |

**`KeysetQuery`** — dipakai `GET /courses/enrollments`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateEnrollmentRequest`** — dipakai `POST /courses/enrollments`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `batch_id` | `Uuid` | ya | — |
| `student_id` | `Uuid` | ya | — |
| `enrolled_on` | `Option<NaiveDate>` | tidak | — |

**`IssueCertificateRequest`** — dipakai `POST /courses/certificates`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `enrollment_id` | `Uuid` | ya | — |
| `certificate_number` | `String` | tidak | Left empty, the next number in the certificate format of the workspace is used. |
| `issued_on` | `NaiveDate` | ya | — |

**`RecordAssessmentRequest`** — dipakai `POST /courses/assessments`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `enrollment_id` | `Uuid` | ya | — |
| `unit_id` | `Uuid` | ya | — |
| `score` | `f64` | ya | — |
| `assessed_on` | `Option<NaiveDate>` | tidak | — |

**`ListQuery`** — dipakai `GET /courses/sessions`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `q` | `Option<String>` | tidak | — |
| `sort` | `Option<String>` | tidak | — |
| `dir` | `Option<String>` | tidak | — |
| `archived` | `Option<bool>` | tidak | — |
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CourseSessionRequest`** — dipakai `POST /courses/sessions`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `batch_id` | `Uuid` | ya | — |
| `session_no` | `Option<i32>` | tidak | Without one, the session follows the last one of the batch. |
| `held_on` | `NaiveDate` | ya | — |
| `topic` | `String` | ya | — |
| `notes` | `Option<String>` | tidak | — |

**`AttendanceSheetRequest`** — dipakai `POST /courses/sessions/{id}/attendance`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `marks` | `Vec<Mark>` | ya | — |

**`SessionAttendanceRequest`** — dipakai `POST /courses/session-attendance`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `session_id` | `Uuid` | ya | — |
| `student_id` | `Uuid` | ya | — |
| `status` | `String` | ya | — |

### A.4 DTO response

- **`ProgramRow`**: `id`, `code`, `name`, `duration_hours`, `fee_minor`, `description`?, `status`
- **`BatchRow`**: `id`, `program_id`, `name`, `instructor_employee_id`?, `starts_on`, `ends_on`, `quota`, `status`
- **`EnrollmentRow`**: `id`, `batch_id`, `student_id`, `enrolled_on`?, `status`
- **`CertificateRow`**: `id`, `enrollment_id`, `certificate_number`, `issued_on`, `status`
- **`AssessmentRow`**: `id`, `enrollment_id`, `unit_id`, `score`, `result`, `assessed_on`?

### A.5 Tabel dan kolom

**`crs_assessments`** — migrasi `20261210000043_mod_courses.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `enrollment_id` | `UUID` | ya | — | — | `crs_enrollments` |
| `unit_id` | `UUID` | ya | — | — | `crs_competency_units` |
| `score` | `NUMERIC(5, 2)` | ya | — | — | — |
| `result` | `VARCHAR(8)` | ya | — | `K`, `BK` | — |
| `assessed_on` | `DATE` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (enrollment_id, unit_id)`

**`crs_batches`** — migrasi `20261210000043_mod_courses.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `program_id` | `UUID` | ya | — | — | `crs_programs` |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `instructor_employee_id` | `UUID` | tidak | — | — | `mod_employees` |
| `starts_on` | `DATE` | ya | — | — | — |
| `ends_on` | `DATE` | ya | — | — | — |
| `quota` | `INTEGER` | ya | 20 | — | — |
| `status` | `VARCHAR(16)` | ya | 'OPEN' | `DRAFT`, `OPEN`, `RUNNING`, `COMPLETED`, `CANCELLED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`crs_certificates`** — migrasi `20261210000043_mod_courses.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `enrollment_id` | `UUID` | ya | — | — | `crs_enrollments` |
| `certificate_number` | `VARCHAR(80)` | ya | — | — | — |
| `issued_on` | `DATE` | ya | — | — | — |
| `qr_token` | `VARCHAR(80)` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ISSUED' | `ISSUED`, `REVOKED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, certificate_number)`

**`crs_competency_units`** — migrasi `20261210000043_mod_courses.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `program_id` | `UUID` | ya | — | — | `crs_programs` |
| `code` | `VARCHAR(40)` | ya | — | — | — |
| `title` | `VARCHAR(200)` | ya | — | — | — |
| `min_score` | `NUMERIC(5, 2)` | ya | 70 | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`crs_enrollments`** — migrasi `20261210000043_mod_courses.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `batch_id` | `UUID` | ya | — | — | `crs_batches` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `enrolled_on` | `DATE` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `COMPLETED`, `DROPPED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (batch_id, student_id)`

**`crs_placements`** — migrasi `20261210000043_mod_courses.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `company_name` | `VARCHAR(200)` | ya | — | — | — |
| `role_title` | `VARCHAR(120)` | tidak | — | — | — |
| `started_on` | `DATE` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'PLACED' | `PLACED`, `ACTIVE`, `ENDED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`crs_programs`** — migrasi `20261210000043_mod_courses.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `code` | `VARCHAR(30)` | ya | — | — | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `duration_hours` | `INTEGER` | ya | 0 | — | — |
| `fee_minor` | `BIGINT` | ya | 0 | — | — |
| `description` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, code)`

**`crs_ratings`** — migrasi `20261210000043_mod_courses.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `batch_id` | `UUID` | ya | — | — | `crs_batches` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `score` | `SMALLINT` | ya | — | — | — |
| `comment` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (batch_id, student_id)`

**`crs_session_attendance`** — migrasi `20261210000043_mod_courses.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `session_id` | `UUID` | ya | — | — | `crs_sessions` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `status` | `VARCHAR(16)` | ya | — | `PRESENT`, `LATE`, `PERMIT`, `SICK`, `ABSENT` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (session_id, student_id)`

**`crs_sessions`** — migrasi `20261210000043_mod_courses.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `batch_id` | `UUID` | ya | — | — | `crs_batches` |
| `session_no` | `INTEGER` | ya | — | — | — |
| `held_on` | `DATE` | ya | — | — | — |
| `topic` | `VARCHAR(200)` | ya | — | — | — |
| `notes` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `crs_assessments.enrollment_id` | `crs_enrollments` | `courses` | tidak |
| `crs_assessments.unit_id` | `crs_competency_units` | `courses` | tidak |
| `crs_batches.program_id` | `crs_programs` | `courses` | tidak |
| `crs_batches.instructor_employee_id` | `mod_employees` | `employees` | ya |
| `crs_batches.person_id` | `core_persons` | `core` | tidak |
| `crs_certificates.enrollment_id` | `crs_enrollments` | `courses` | tidak |
| `crs_competency_units.program_id` | `crs_programs` | `courses` | tidak |
| `crs_enrollments.batch_id` | `crs_batches` | `courses` | tidak |
| `crs_enrollments.student_id` | `mod_students` | `students` | ya |
| `crs_enrollments.person_id` | `core_persons` | `core` | tidak |
| `crs_placements.student_id` | `mod_students` | `students` | ya |
| `crs_placements.person_id` | `core_persons` | `core` | tidak |
| `crs_ratings.batch_id` | `crs_batches` | `courses` | tidak |
| `crs_ratings.student_id` | `mod_students` | `students` | ya |
| `crs_ratings.person_id` | `core_persons` | `core` | tidak |
| `crs_session_attendance.session_id` | `crs_sessions` | `courses` | tidak |
| `crs_session_attendance.student_id` | `mod_students` | `students` | ya |
| `crs_session_attendance.person_id` | `core_persons` | `core` | tidak |
| `crs_sessions.batch_id` | `crs_batches` | `courses` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `BATCH_FULL` | — | Batch ini hanya menerima {quota} peserta. | POST /courses/enrollments |
| `COURSES_SESSION_NOT_FOUND` | — | Pertemuan tidak ditemukan pada ruang kerja ini. | GET /courses/sessions/{id}/attendance; POST /courses/sessions/{id}/attendance |
| `COURSE_PROGRAM_HAS_BATCHES` | — | Program masih memiliki batch. Hapus atau pindahkan batch terlebih dahulu. | DELETE /courses/programs/{id} |
| `COURSE_PROGRAM_NOT_FOUND` | — | Program tidak ditemukan pada ruang kerja ini. | DELETE /courses/programs/{id} |
| `INVALID_DATE_RANGE` | — | Tanggal selesai harus setelah atau sama dengan tanggal mulai. | POST /courses/batches |
| `INVALID_FEE` | — | Biaya program tidak boleh negatif. | POST /courses/programs |
| `NOT_FOUND` | — | Batch kursus tidak ditemukan. | POST /courses/assessments; POST /courses/enrollments |

### A.8 Konfigurasi UI web generik

Judul: **Kursus/LKP** — layar `/courses/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `papan` | Papan angkatan | `crs_batches` | ya |
| `program` | Program kursus | `crs_programs` | ya |
| `unit-kompetensi` | Unit kompetensi | `crs_competency_units` | ya |
| `angkatan` | Angkatan / gelombang | `crs_batches` | ya |
| `peserta` | Pendaftaran peserta | `crs_enrollments` | ya |
| `sesi` | Sesi & jurnal | `crs_sessions` | ya |
| `presensi` | Presensi sesi | `crs_session_attendance` | tidak (tab anak/tautan) |
| `penilaian` | Penilaian & uji kompetensi | `crs_assessments` | ya |
| `rekap-kompetensi` | Rekap kompetensi | `crs_assessments` | ya |
| `sertifikat` | Sertifikat | `crs_certificates` | ya |
| `penyaluran` | Penyaluran kerja | `crs_placements` | ya |
| `evaluasi` | Evaluasi instruktur | `crs_ratings` | ya |

<!-- AUTO:END -->
