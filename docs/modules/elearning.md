# E-Learning (LMS) — `elearning`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `elearning` |
| Nama tampil | E-Learning |
| Tier / kategori | Plugin / Web & Pembelajaran |
| Prefix API | `/api/v1/elearning` |
| Crate | `mod-elearning` |
| Rute web | `/modules/elearning` (kelas, target); portal siswa `/portal/elearning` (target) |
| Menu | Plugin › Web & Pembelajaran › E-Learning |
| Prasyarat (informasi) | `academic`, `students` |
| Status implementasi | Backend: kelas per rombel+mapel, pendaftaran (swalayan siswa), pengumuman, materi, tugas, kuis (metadata). UI web: **belum ada**. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Kelas daring per rombel dan mapel: materi (terhubung modul ajar), pengumuman, tugas
dengan pengumpulan dan penilaian, kuis/remedial yang nilainya mengalir ke buku nilai.

**Termasuk.** Kelas, peserta, pengumuman, materi, tugas + pengumpulan + nilai, kuis/remedial, diskusi.

**Tidak termasuk.** Ujian berpengawas (`cbt`), pembuatan modul ajar (`teaching_modules`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Kelas | Satu kelas per rombel per mapel; judul, deskripsi; DRAFT/ACTIVE/ARCHIVED. | Ada | FR-EDU-07 |
| F-02 | Pendaftaran | Guru mendaftarkan siswa; anggota rombel ikut sendiri (F-09). Unik per kelas. | Ada | FR-EDU-07 |
| F-03 | Pengumuman | Judul + isi (≤ 4000). | Ada | — |
| F-04 | Materi | Judul, konten JSON, urutan, tautan modul ajar (`teaching_module_id`). | Ada | — |
| F-05 | Tugas | Judul, instruksi, tenggat, nilai maksimum (1–1000). | Ada | — |
| F-06 | Pengumpulan tugas | Siswa menulis jawaban dan melampirkan berkas; guru menilai dan memberi catatan. | Ada | K-121 |
| F-07 | Kuis & remedial | Soalnya dari bank soal CBT, dikerjakan di ruang ujian yang sama tanpa token; waktu buka, tutup, dan lama pengerjaan. | Ada | K-121 |
| F-08 | Nilai ke buku nilai | Nilai tugas yang dinilai dinormalkan ke 0–100 menjadi komponen nilai `academic` ; nilai kuis lewat jalur CBT. | Ada | T-053 |
| F-09 | Peserta otomatis | Anggota rombel otomatis menjadi peserta kelas. | Ada | K-121 |
| F-10 | Ruang siswa dan wali | Kelas saya, pengumuman, materi, tugas, kuis, nilai. Wali hanya melihat. | Ada | K-121 |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Kelas | `lms_courses` | unik `(scope_id, study_group_id, subject)` | `DRAFT`, `ACTIVE`, `ARCHIVED` |
| Peserta | `lms_enrollments` | unik `(course_id, student_id)` | — |
| Pengumuman | `lms_class_announcements` | — | — |
| Pengumpulan tugas | `lms_submissions` | unik `(assignment_id, student_id)` | `ASSIGNED → SUBMITTED`/`LATE → GRADED` |
| Materi | `lms_lessons` | urut `position` | `published_at` |
| Tugas | `lms_assignments` | — | — |
| Kuis | `lms_quizzes` | `bank_id`, `cbt_session_id` | mengikuti sesi CBT |

Relasi: kelas → `edu_study_groups` (`academic`); peserta → `mod_students`; materi → modul ajar
(`teaching_module_id`, tanpa FK); anak kelas → `lms_courses`.

```mermaid
erDiagram
    edu_study_groups ||--o{ lms_courses : rombel
    lms_courses ||--o{ lms_enrollments : peserta
    mod_students ||--o{ lms_enrollments : siswa
    lms_courses ||--o{ lms_lessons : materi
    lms_courses ||--o{ lms_assignments : tugas
    lms_courses ||--o{ lms_quizzes : kuis
    lms_courses ||--o{ lms_class_announcements : pengumuman
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat |
|---|---|---|---|
| H-01 | `/modules/elearning/classes` | daftar kelas; guru melihat kelasnya sendiri | `AcademicRead` |
| H-02 | `/modules/elearning/classes/{id}` | rincian bertab: Materi, Tugas, Kuis, Pengumuman, Peserta | `AcademicRead` |
| H-03 | `/modules/elearning/submissions` | pengumpulan tugas dan penilaiannya | `TeachingRead` |
| H-04 | `/student/classes`, `/student/classes/{id}` | kelas saya: baca, kumpulkan tugas, kerjakan kuis | `SelfService` (siswa) |
| H-05 | `/guardian/classes`, `/guardian/classes/{id}` | kelas anak, hanya lihat | `PortalSelf` |

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Kelas | `POST /elearning/courses` | Rombel (picker; ya), Mapel (ya, ≤80), Judul (ya, ≤120), Deskripsi | `LMS_SUBJECT_INVALID`, `LMS_TITLE_INVALID`, `LMS_GROUP_NOT_FOUND`, `LMS_COURSE_DUPLICATE` (FR-EDU-07) | Ada (API) |
| FM-02 Daftar kelas | `POST /elearning/courses/{id}/enroll` | Siswa (`student_id` = milik akun) | identitas siswa; `LMS_ENROLLMENT_DUPLICATE` | Ada (API, rute staf) |
| FM-03 Pengumuman | `POST /elearning/courses/{id}/announcements` | Judul (ya), Isi (ya, ≤4000) | `LMS_TITLE_INVALID`, `LMS_BODY_INVALID`, `LMS_COURSE_NOT_FOUND` | Ada (API) |
| FM-04 Materi | `POST /elearning/courses/{id}/lessons` | Judul (ya), Konten (editor blok), Posisi, Modul ajar (picker, target) | `LMS_TITLE_INVALID` | Ada (API) |
| FM-05 Tugas | `POST /elearning/courses/{id}/assignments` | Judul (ya), Instruksi, Tenggat (waktu RFC 3339), Nilai maks (1–1000) | `LMS_MAX_SCORE_INVALID`, `LMS_DUE_AT_INVALID` | Ada (API) |
| FM-06 Kuis | `POST /elearning/courses/{id}/quizzes` | Judul (ya), Tipe (QUIZ/REMEDIAL), KKTP (0–100), Jumlah soal | `LMS_QUIZ_TYPE_INVALID`, `LMS_KKTP_INVALID`, `LMS_QUESTION_COUNT_INVALID` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Lihat/buat kelas | login / `AcademicWrite` | `GET /elearning/courses`, `POST /elearning/courses` | Ada (API) |
| A-02 | Ikuti kelas | `SelfService` (siswa) | `POST /elearning/courses/{id}/enroll` | Sebagian (rute staf) |
| A-03 | Pengumuman | login / `AcademicWrite` | `GET /elearning/courses/{id}/announcements`, `POST /elearning/courses/{id}/announcements` | Ada (API) |
| A-04 | Materi | login / `AcademicWrite` | `GET /elearning/courses/{id}/lessons`, `POST /elearning/courses/{id}/lessons` | Ada (API) |
| A-05 | Tugas | login / `AcademicWrite` | `GET /elearning/courses/{id}/assignments`, `POST /elearning/courses/{id}/assignments` | Ada (API) |
| A-06 | Kuis | login / `AcademicWrite` | `GET /elearning/courses/{id}/quizzes`, `POST /elearning/courses/{id}/quizzes` | Ada (API) |
| A-07 | Kumpulkan tugas | `SelfService` | `POST /elearning/assignments/{id}/submit` | API Ada |
| A-08 | Nilai pengumpulan | `TeachingWrite` | `PATCH /elearning/submissions/{id}/grade` | API Ada |
| A-09 | Ubah/arsip kelas, materi, tugas | `AcademicWrite` | target `PATCH …/{id}` | Belum |
| A-10 | Portal siswa: kelas saya | `PortalSelf` | `GET /portal/elearning/courses` | API Ada |
| A-11 | Hapus kuis | `AcademicWrite` | `DELETE /elearning/quizzes/{id}` | Ada; ditolak bila sudah dikerjakan siswa |
| A-12 | Hasil kuis satu kelas | `TeachingRead` | `GET /elearning/quizzes/{id}/results` | Ada |
| A-13 | Portal: isi kelas (materi, tugas, kuis, pengumuman) | `PortalSelf` | `GET /portal/elearning/courses/{id}` | Ada |
| A-14 | Portal: kumpulkan tugas dengan teks atau berkas | `PortalSelf` | `POST /portal/elearning/assignments/{id}/submission` | Ada |
| A-15 | Portal: buka berkas materi atau kiriman | `PortalSelf` | `POST /portal/elearning/files/{id}/link` | Ada; tautan berlaku singkat |

### 7.1 Endpoint dari router gabungan

Endpoint berikut dipasang lewat `.merge(...)` di router modul dan baru terdata setelah inventaris mengikuti router gabungan (PR 63 modul). Ketentuannya sama dengan aksi di atas.

| Aksi | Izin | Endpoint | Galat utama | Status |
|---|---|---|---|---|
| list submissions | `TeachingRead` | `GET /elearning/submissions` | — | Ada (API) |
| submit assignment | `SelfService` | `POST /elearning/submissions` | — | Ada (API) |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Sinkron peserta dari rombel | Semua anggota rombel menjadi peserta. | Belum |
| B-02 | Buat kelas massal | Satu kelas per mapel jadwal untuk rombel terpilih. | Belum |
| B-03 | Nilai massal & ekspor | Lembar nilai tugas; ekspor ke buku nilai. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Kelas | Ada | Ada | Belum | Belum | arsip Belum |
| Peserta | Ada (enroll) | Belum | — | — | Belum (keluarkan) |
| Pengumuman, materi, tugas, kuis | Ada | Ada | Belum | Belum | Belum |
| Pengumpulan tugas | Belum | Belum | Belum | Belum | Tidak boleh setelah dinilai |

## 10. Alur Status

Kelas: `DRAFT → ACTIVE → ARCHIVED` (endpoint Belum; kode membuat `ACTIVE`). Pengumpulan (target):
`SUBMITTED → GRADED`, terlambat bila melewati tenggat.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Satu kelas per rombel per mapel. | `LMS_COURSE_DUPLICATE` (FR-EDU-07) | Ada |
| R-02 | Siswa mendaftar hanya untuk dirinya; sekali per kelas. | `require_self_student`, `LMS_ENROLLMENT_DUPLICATE` | Ada |
| R-03 | Batas panjang judul/isi; nilai maks 1–1000; KKTP 0–100. | kode `LMS_*` | Ada |
| R-04 | Hanya peserta (dan walinya) yang melihat isi kelas dari portal. | `portal_*` | Ada |

## 12. Hak Akses

Guru: `AcademicWrite` (target: hanya kelasnya). Siswa: `SelfService` lewat portal (target). Baca: kode hanya login.

## 13. Integrasi, Audit, dan Notifikasi

`academic` (rombel, buku nilai T-053), `teaching_modules` (materi dari modul ajar), `students`. Audit gateway.
Notifikasi (target): siswa — materi/tugas baru, tenggat; guru — pengumpulan baru.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Buat kelas massal per mapel jadwal belum ada. | Kelas dibuat satu per satu. | P2 | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `elearning` |
| Nama manifest | LMS |
| Tier | Plugin |
| Kategori | Web & Pembelajaran (`WebAndLearning`) |
| Crate | `mod-elearning` |
| Prefix API | `/api/v1/elearning`, `/api/v1/portal/elearning` |
| Prasyarat (informasi, tidak ditegakkan) | `academic`, `students` |
| Peran terkait | — |
| UI web generik `/modules/elearning` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/web/classroom/Classroom.svelte`, `frontend/apps/web/src/lib/modules/web/classroom/HandInDialog.svelte`, `frontend/apps/web/src/lib/modules/web/screens/GradeSubmission.svelte`, `frontend/apps/web/src/lib/modules/web/screens/QuizResults.svelte` |
| Jumlah endpoint / tabel | 21 / 7 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/elearning/courses` | `list_courses` | staff | AcademicRead | KeysetQuery | halaman `CourseRow` | — | — |
| POST | `/elearning/courses` | `create_course` | staff | AcademicWrite | CreateCourseRequest | `CourseRow` | gateway | — |
| POST | `/elearning/courses/{id}/enroll` | `enroll` | staff | SelfService + TeachingWrite; identitas: require_self_student | EnrollRequest | `Value` | gateway | — |
| GET | `/elearning/courses/{id}/announcements` | `list_announcements` | staff | AcademicRead | KeysetQuery | halaman `AnnouncementRow` | — | — |
| POST | `/elearning/courses/{id}/announcements` | `create_announcement` | staff | AcademicWrite | CreateAnnouncementRequest | `AnnouncementRow` | gateway | — |
| GET | `/elearning/courses/{id}/lessons` | `list_lessons` | staff | AcademicRead | KeysetQuery | halaman `LessonRow` | — | — |
| POST | `/elearning/courses/{id}/lessons` | `create_lesson` | staff | AcademicWrite | CreateLessonRequest | `LessonRow` | gateway | — |
| GET | `/elearning/courses/{id}/assignments` | `list_assignments` | staff | AcademicRead | KeysetQuery | halaman `AssignmentRow` | — | — |
| POST | `/elearning/courses/{id}/assignments` | `create_assignment` | staff | AcademicWrite | CreateAssignmentRequest | `AssignmentRow` | gateway | — |
| GET | `/elearning/submissions` | `list_submissions` | staff | TeachingRead | KeysetQuery | halaman `SubmissionRow` | — | — |
| POST | `/elearning/submissions` | `submit_assignment` | staff | SelfService + TeachingWrite; identitas: require_self_student | SubmitRequest | `SubmissionRow` | gateway | — |
| PATCH | `/elearning/submissions/{id}/grade` | `grade_submission` | staff | TeachingWrite | GradeSubmissionRequest | `SubmissionRow` | gateway | — |
| POST | `/elearning/assignments/{id}/submit` | `submit_assignment` | staff | SelfService + TeachingWrite; identitas: require_self_student | SubmitRequest | `SubmissionRow` | gateway | — |
| GET | `/elearning/courses/{id}/quizzes` | `list_quizzes` | staff | AcademicRead | KeysetQuery | halaman `QuizRow` | — | — |
| POST | `/elearning/courses/{id}/quizzes` | `create_quiz` | staff | AcademicWrite | CreateQuizRequest | `QuizRow` | gateway | — |
| DELETE | `/elearning/quizzes/{id}` | `delete_quiz` | staff | AcademicWrite | path:Uuid | `Value` | gateway | — |
| GET | `/elearning/quizzes/{id}/results` | `quiz_results` | staff | TeachingRead | path:Uuid | `QuizResults` | — | — |
| GET | `/portal/elearning/courses` | `portal_courses` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | Response | — | — |
| GET | `/portal/elearning/courses/{id}` | `classroom` | portal | TeachingRead | path:Uuid | `Classroom` | — | — |
| POST | `/portal/elearning/assignments/{id}/submission` | `hand_in` | portal | PortalSelf; identitas: current_student | HandInRequest | `SubmissionRow` | gateway | — |
| POST | `/portal/elearning/files/{id}/link` | `own_file` | portal | PortalSelf | path:Uuid | `FileLinkDto` | gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /elearning/courses`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateCourseRequest`** — dipakai `POST /elearning/courses`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `study_group_id` | `Uuid` | ya | — |
| `subject` | `String` | ya | — |
| `title` | `String` | ya | — |
| `description` | `Option<String>` | tidak | — |

**`EnrollRequest`** — dipakai `POST /elearning/courses/{id}/enroll`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |

**`CreateAnnouncementRequest`** — dipakai `POST /elearning/courses/{id}/announcements`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `body` | `String` | ya | — |

**`CreateLessonRequest`** — dipakai `POST /elearning/courses/{id}/lessons`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `content` | `Option<Value>` | tidak | — |
| `position` | `Option<i16>` | tidak | — |
| `teaching_module_id` | `Option<Uuid>` | tidak | The teaching module the lesson was made from. |

**`CreateAssignmentRequest`** — dipakai `POST /elearning/courses/{id}/assignments`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `instructions` | `Option<String>` | tidak | — |
| `due_at` | `Option<String>` | tidak | — |
| `max_score` | `Option<i16>` | tidak | — |

**`SubmitRequest`** — dipakai `POST /elearning/submissions`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `assignment_id` | `Uuid` | ya | — |
| `student_id` | `Uuid` | ya | — |
| `answer_text` | `Option<String>` | tidak | — |
| `file_key` | `Option<String>` | tidak | — |

**`GradeSubmissionRequest`** — dipakai `PATCH /elearning/submissions/{id}/grade`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `score` | `f64` | ya | — |
| `feedback` | `Option<String>` | tidak | — |

**`CreateQuizRequest`** — dipakai `POST /elearning/courses/{id}/quizzes`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `quiz_type` | `Option<String>` | tidak | — |
| `kktp` | `Option<i16>` | tidak | — |
| `bank_id` | `Uuid` | ya | — |
| `starts_at` | `Option<DateTime<Utc>>` | tidak | — |
| `ends_at` | `DateTime<Utc>` | ya | — |
| `duration_minutes` | `Option<i16>` | tidak | — |

**`HandInRequest`** — dipakai `POST /portal/elearning/assignments/{id}/submission`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

### A.4 DTO response

- **`CourseRow`**: `period_id`?, `id`, `study_group_id`, `subject`, `title`, `description`?, `status`, `created_at`
- **`AnnouncementRow`**: `id`, `course_id`, `title`, `body`, `created_at`
- **`LessonRow`**: `id`, `course_id`, `teaching_module_id`?, `title`, `content`, `position`, `published_at`, `created_at`
- **`AssignmentRow`**: `id`, `course_id`, `title`, `instructions`?, `due_at`?, `max_score`, `created_at`
- **`SubmissionRow`**: `id`, `assignment_id`, `student_id`, `answer_text`?, `file_key`?, `score`?, `feedback`?, `status`, `submitted_at`?
- **`QuizRow`**: `id`, `course_id`, `title`, `quiz_type`, `kktp`, `question_count`, `bank_id`?, `starts_at`?, `ends_at`?, `duration_minutes`?, `cbt_session_id`?, `created_at`

### A.5 Tabel dan kolom

**`lms_assignments`** — migrasi `20261209000040_fase4_elearning.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `course_id` | `UUID` | ya | — | — | `lms_courses` |
| `title` | `VARCHAR(120)` | ya | — | — | — |
| `instructions` | `TEXT` | tidak | — | — | — |
| `due_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `max_score` | `SMALLINT` | ya | 100 | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`lms_class_announcements`** — migrasi `20261209000040_fase4_elearning.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `course_id` | `UUID` | ya | — | — | `lms_courses` |
| `title` | `VARCHAR(120)` | ya | — | — | — |
| `body` | `TEXT` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`lms_courses`** — migrasi `20261209000040_fase4_elearning.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `study_group_id` | `UUID` | ya | — | — | `edu_study_groups` |
| `subject` | `VARCHAR(80)` | ya | — | — | — |
| `title` | `VARCHAR(120)` | ya | — | — | — |
| `description` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'ACTIVE' | `DRAFT`, `ACTIVE`, `ARCHIVED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `period_id` | `UUID` | tidak | — | — | — |

Unik: `UNIQUE (scope_id, study_group_id, subject)`

**`lms_enrollments`** — migrasi `20261209000040_fase4_elearning.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `course_id` | `UUID` | ya | — | — | `lms_courses` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `enrolled_on` | `DATE` | ya | CURRENT_DATE | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (course_id, student_id)`

**`lms_lessons`** — migrasi `20261209000040_fase4_elearning.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `course_id` | `UUID` | ya | — | — | `lms_courses` |
| `teaching_module_id` | `UUID` | tidak | — | — | — |
| `title` | `VARCHAR(120)` | ya | — | — | — |
| `content` | `JSONB` | ya | '{}' | — | — |
| `position` | `SMALLINT` | ya | 0 | — | — |
| `published_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`lms_quizzes`** — migrasi `20261209000040_fase4_elearning.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `course_id` | `UUID` | ya | — | — | `lms_courses` |
| `title` | `VARCHAR(120)` | ya | — | — | — |
| `quiz_type` | `VARCHAR(20)` | ya | 'QUIZ' | `QUIZ`, `REMEDIAL` | — |
| `kktp` | `SMALLINT` | ya | 75 | — | — |
| `question_count` | `SMALLINT` | ya | 0 | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `bank_id` | `UUID` | tidak | — | — | — |
| `starts_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `ends_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `duration_minutes` | `SMALLINT` | tidak | — | — | — |
| `cbt_session_id` | `UUID` | tidak | — | — | — |

**`lms_submissions`** — migrasi `20261210000041_lms_submissions_and_status_cols.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `assignment_id` | `UUID` | ya | — | — | `lms_assignments` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `submitted_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `answer_text` | `TEXT` | tidak | — | — | — |
| `file_key` | `TEXT` | tidak | — | — | — |
| `score` | `NUMERIC(6, 2)` | tidak | — | — | — |
| `feedback` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ASSIGNED' | `ASSIGNED`, `SUBMITTED`, `LATE`, `GRADED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (assignment_id, student_id)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `lms_assignments.course_id` | `lms_courses` | `elearning` | tidak |
| `lms_class_announcements.course_id` | `lms_courses` | `elearning` | tidak |
| `lms_courses.study_group_id` | `edu_study_groups` | `academic` | ya |
| `lms_enrollments.course_id` | `lms_courses` | `elearning` | tidak |
| `lms_enrollments.student_id` | `mod_students` | `students` | ya |
| `lms_enrollments.person_id` | `core_persons` | `core` | tidak |
| `lms_lessons.course_id` | `lms_courses` | `elearning` | tidak |
| `lms_quizzes.course_id` | `lms_courses` | `elearning` | tidak |
| `lms_submissions.assignment_id` | `lms_assignments` | `elearning` | tidak |
| `lms_submissions.student_id` | `mod_students` | `students` | ya |
| `lms_submissions.person_id` | `core_persons` | `core` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `CBT_NOT_ACTIVE` | — | Kuis memakai bank soal. Aktifkan modul Ujian CBT dulu di menu Aplikasi. | POST /elearning/courses/{id}/quizzes |
| `INVALID_SCORE` | — | Nilai tugas ini harus 0 sampai {max_score}. | PATCH /elearning/submissions/{id}/grade |
| `LMS_ANSWER_REQUIRED` | — | Tulis jawaban atau lampirkan berkas. | POST /portal/elearning/assignments/{id}/submission |
| `LMS_ANSWER_TOO_LONG` | — | Jawaban maksimal 20.000 karakter. Lampirkan sebagai berkas bila lebih panjang. | POST /portal/elearning/assignments/{id}/submission |
| `LMS_ASSIGNMENT_NOT_FOUND` | — | Tugas tidak ditemukan. | POST /portal/elearning/assignments/{id}/submission |
| `LMS_BODY_INVALID` | FR-EDU-07 | Isi pengumuman wajib diisi, maksimal 4000 karakter. | POST /elearning/courses/{id}/announcements |
| `LMS_COURSE_CLOSED` | — | Kelas ini sudah ditutup, jadi tugas tidak bisa dikumpulkan lagi. | POST /portal/elearning/assignments/{id}/submission |
| `LMS_COURSE_DUPLICATE` | FR-EDU-07 | Kelas daring untuk rombel dan mapel itu sudah ada. | POST /elearning/courses |
| `LMS_COURSE_NOT_FOUND` | — | Data tidak ditemukan pada ruang kerja ini. | GET /portal/elearning/courses/{id}; POST /elearning/courses/{id}/announcements; POST /elearning/courses/{id}/assignments; POST /elearning/courses/{id}/enroll; POST /elearning/courses/{id}/lessons; POST /elearning/courses/{id}/quizzes |
| `LMS_DUE_AT_INVALID` | FR-EDU-07 | due_at harus RFC 3339, mis. 2026-07-10T17:00:00+07:00. | POST /elearning/courses/{id}/assignments |
| `LMS_ENROLLMENT_DUPLICATE` | FR-EDU-07 | Siswa sudah terdaftar di kelas daring ini. | POST /elearning/courses/{id}/enroll |
| `LMS_GROUP_NOT_FOUND` | — | Rombel tidak ditemukan pada ruang kerja ini. | POST /elearning/courses |
| `LMS_KKTP_INVALID` | FR-EDU-07 | KKTP harus 0 sampai 100. | POST /elearning/courses/{id}/quizzes |
| `LMS_MAX_SCORE_INVALID` | FR-EDU-07 | max_score harus 1-1000. | POST /elearning/courses/{id}/assignments |
| `LMS_QUIZ_NOT_FOUND` | — | Kuis tidak ditemukan. | DELETE /elearning/quizzes/{id}; GET /elearning/quizzes/{id}/results |
| `LMS_QUIZ_TYPE_INVALID` | FR-EDU-07 | Jenis kuis harus Kuis atau Remedial. | POST /elearning/courses/{id}/quizzes |
| `LMS_STUDENT_NOT_FOUND` | — | Data tidak ditemukan pada ruang kerja ini. | POST /elearning/courses/{id}/enroll |
| `LMS_SUBJECT_INVALID` | FR-EDU-07 | Mapel wajib diisi, maksimal 80 karakter. | POST /elearning/courses |
| `LMS_SUBMISSION_GRADED` | — | Tugas ini sudah dinilai, jadi tidak bisa dikirim ulang. | POST /portal/elearning/assignments/{id}/submission |
| `LMS_TITLE_INVALID` | FR-EDU-07 | Judul wajib diisi, maksimal 120 karakter. | POST /elearning/courses; POST /elearning/courses/{id}/announcements; POST /elearning/courses/{id}/assignments; POST /elearning/courses/{id}/lessons; POST /elearning/courses/{id}/quizzes |
| `NOT_FOUND` | — | Pengumpulan tugas tidak ditemukan. | PATCH /elearning/submissions/{id}/grade |
| `PRIVATE_FILE_NOT_FOUND` | — | Lampirkan berkas lewat tombol unggah. | POST /portal/elearning/assignments/{id}/submission |
| `REFERENCE_NOT_IN_USE` | — | Kelas daring ini sudah diarsipkan. | POST /elearning/courses/{id}/quizzes |

### A.8 Konfigurasi UI web generik

Judul: **LMS** — layar `/elearning/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `kelas` | Kelas daring | `lms_courses` | ya |
| `materi` | Materi | `lms_lessons` | tidak (tab anak/tautan) |
| `tugas` | Tugas | `lms_assignments` | ya |
| `pengumpulan` | Pengumpulan tugas | `lms_submissions` | ya |
| `kuis` | Kuis | `lms_quizzes` | tidak (tab anak/tautan) |
| `pengumuman` | Pengumuman kelas | `lms_class_announcements` | tidak (tab anak/tautan) |
| `peserta` | Peserta kelas | `lms_enrollments` | tidak (tab anak/tautan) |

<!-- AUTO:END -->
