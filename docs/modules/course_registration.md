# Perkuliahan & KRS — `course_registration`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `course_registration` |
| Nama tampil | Perkuliahan & KRS |
| Tier / kategori | Plugin / Perguruan Tinggi |
| Prefix API | `/api/v1/academic`, `/api/v1/higher_ed`, `/api/v1/portal/academic` (portal) |
| Crate | `mod-academic`, `mod-higher-ed` |
| Skema data | `m_academic` (milik modul induk `academic`) |
| Menu | Plugin › Perguruan Tinggi › Perkuliahan & KRS |
| Prasyarat | `academic` |
| Status implementasi | Backend dan UI web generik tersedia. |

Modul ini adalah **facet**: tabel dan handler tetap di modul induk `academic` (skema `m_academic`), tetapi menu, izin pasang, dan langganan dipisah sebagai modul sendiri. Rute di bawah prefix induk ditolak `MODULE_NOT_ENABLED` bila facet ini tidak aktif, walaupun modul induk aktif (`edutren-shared/src/facets.rs`, `module_guard`, `authorize_table_module`). Migrasi `20261210000099_module_facets.sql` mengaktifkan facet otomatis untuk lembaga yang sudah memakai modul induk. Memasang modul induk ikut memasang facet-nya; menonaktifkan atau mencopot modul induk ikut menonaktifkan atau mencopot facet-nya.

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Mengelola pengisian KRS, status semester mahasiswa, nilai mata kuliah, dan KHS.

**Termasuk.** KRS dan itemnya, persetujuan KRS, status semester, nilai, KRS saya di portal.

**Tidak termasuk.** Mata kuliah dan kelas (`higher_ed`/`academic`), tugas akhir (`thesis`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | KRS | Pilih kelas, ajukan, dan setujui KRS. Total SKS dihitung dari kelasnya. | Ada |
| F-02 | Status semester | Aktif/cuti/nonaktif per semester. | Ada |
| F-03 | Nilai & KHS | Dosen pengampu mengisi dan mengunci nilai per kelas; IPS dan IPK terhitung. | Ada |
| F-04 | Portal | Mahasiswa melihat KRS. | Ada |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| pt_krs_entries | `pt_krs_entries` |  | `DRAFT`, `SUBMITTED`, `APPROVED`, `REJECTED` |
| pt_krs_items | `pt_krs_items` |  | `DRAFT`, `SUBMITTED`, `APPROVED`, `REJECTED`, `DROPPED` |
| pt_grades | `pt_grades` |  | `DRAFT`, `FINAL` |
| pt_student_semesters | `pt_student_semesters` |  | `ACTIVE`, `LEAVE`, `INACTIVE`, `GRADUATED`, `DROPPED` |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/course_registration/study-plans` (KRS & perwalian) | daftar + form | `pt_krs_entries` |
| H-02 | `/modules/course_registration/study-plan-items` (Item KRS) | daftar + form | `pt_krs_items` |
| H-03 | `/modules/course_registration/course-grades` (Nilai mata kuliah) | daftar + form | `pt_grades` |
| H-04 | `/modules/course_registration/semester-status` (Status & IPK mahasiswa) | daftar (baca saja) | `pt_student_semesters` |
| H-05 | `/modules/course_registration/transcripts` (KHS & transkrip) | daftar + form | `pt_student_semesters` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_krs | `POST /higher_ed/krs` | `student_id` (wajib), `study_program_id` (wajib), `period_id` (wajib), `semester` (wajib) | `PT_KRS_INVALID`, `PT_KRS_DUPLICATE` | Ada (API) |
| FM-02 set_krs_status | `POST /higher_ed/krs/{id}/status` | `status` (wajib) | `PT_KRS_NOT_FOUND`, `PT_KRS_STATUS_ORDER`, `PT_KRS_EMPTY`, `PT_KRS_GRADED`, `PT_ADVISOR_MISSING`, `NOT_THE_ADVISOR` | Ada (API) |
| FM-03 set_krs_classes | `PUT /higher_ed/krs/{id}/classes` | `offering_ids` (wajib, pilihan lengkap) | `STATUS_FINAL`, `PT_CLASS_NOT_OFFERED`, `PT_COURSE_TWICE`, `PT_CLASS_FULL`, `PT_SKS_LIMIT`, `PT_PREREQUISITE_MISSING`, `PT_CLASS_CLASH` | Ada |
| FM-04 save_class_grades | `POST /higher_ed/class-offerings/{id}/grades` | `scores` (`krs_item_id`, `numeric_score`), `finalize` | `NOT_CLASS_LECTURER`, `PT_NOT_IN_CLASS`, `PT_SCORE_INVALID`, `PT_GRADES_INCOMPLETE`, `STATUS_FINAL` | Ada |
| FM-05 revise_grade | `POST /higher_ed/grades/{id}/revise` | `numeric_score` (wajib), `reason` (wajib) | `NOT_CLASS_LECTURER`, `PT_GRADE_NOT_FINAL`, `PT_SCORE_INVALID` | Ada |
| FM-06 create_prior | `POST /higher_ed/prior-courses` | `student_id` (wajib), `course_id` (wajib), `letter_grade` (wajib, A–D), `origin` (`EARLIER`, `TRANSFER`, `RPL`), `note` | `PT_GRADE_NOT_PASSED`, `PT_PRIOR_DUPLICATE`, `ACADEMIC_OFFICE_ONLY` | Ada |
| FM-07 update_prior | `PATCH /higher_ed/prior-courses/{id}` | `letter_grade`, `origin`, `note` | `PT_GRADE_NOT_PASSED`, `PT_PRIOR_NOT_FOUND`, `ACADEMIC_OFFICE_ONLY` | Ada |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | portal krs | terautentikasi (portal, data milik sendiri) | `GET /portal/academic/krs` | Ada |
| A-02 | list student semesters | `AcademicRead` | `GET /higher_ed/student-semesters` | Ada (API) |
| A-03 | list grades | `TeachingRead` | `GET /higher_ed/grades` | Ada (API) |
| A-04 | list krs | `AcademicRead` | `GET /higher_ed/krs` | Ada (API) |
| A-05 | create krs | `AcademicWrite` | `POST /higher_ed/krs` | Ada (API) |
| A-06 | set krs status | `AcademicWrite`; memutuskan hanya dosen PA atau ketua program studi | `POST /higher_ed/krs/{id}/status` | Ada (API) |
| A-07 | pilih kelas KRS | `AcademicWrite` | `PUT /higher_ed/krs/{id}/classes` | Ada |
| A-08 | isi dan kunci nilai kelas | `TeachingWrite`, dosen pengampu | `POST /higher_ed/class-offerings/{id}/grades` | Ada |
| A-09 | revisi nilai final | `TeachingWrite`, dosen pengampu | `POST /higher_ed/grades/{id}/revise` | Ada |
| A-10 | daftar kelas untuk KRS | `AcademicRead` | `GET /higher_ed/krs/{id}/classes` | Ada |
| A-11 | daftar nilai satu kelas | `TeachingRead` | `GET /higher_ed/class-offerings/{id}/grades` | Ada |
| A-12 | satu KRS, dengan penanda apakah pemanggil yang memutuskan | `AcademicRead` | `GET /higher_ed/krs/{id}` | Ada |
| A-13 | daftar mata kuliah yang sudah lulus | `AcademicRead` | `GET /higher_ed/prior-courses` | Ada |
| A-14 | catat mata kuliah yang sudah lulus | `AcademicWrite`, bagian akademik | `POST /higher_ed/prior-courses` | Ada |
| A-15 | ubah catatan mata kuliah lulus | `AcademicWrite`, bagian akademik | `PATCH /higher_ed/prior-courses/{id}` | Ada |
| A-16 | hapus catatan mata kuliah lulus | `AcademicWrite`, bagian akademik | `DELETE /higher_ed/prior-courses/{id}` | Ada |
| A-20 | mahasiswa membuat KRS-nya | portal, data milik sendiri; status aktif dan punya program studi | `GET /portal/higher_ed/krs/periods`, `POST /portal/higher_ed/krs` | Ada |
| A-21 | mahasiswa memilih kelas | portal, KRS sendiri yang draf atau ditolak, semester belum berakhir | `GET /portal/higher_ed/krs/{id}/classes`, `PUT /portal/higher_ed/krs/{id}/classes` | Ada |
| A-22 | mahasiswa mengajukan atau menarik KRS | portal, tidak pernah memutuskan (K-116) | `POST /portal/higher_ed/krs/{id}/status` | Ada |
| A-23 | mahasiswa melihat jadwal kuliahnya; wali melihat jadwal anaknya | portal, kelas dari KRS yang disetujui pada semester yang belum berakhir (K-117) | `GET /portal/higher_ed/schedule` | Ada |
| A-24 | dosen melihat jadwal mengajarnya | portal, kelas yang ia ajar pada semester yang belum berakhir (K-117) | `GET /portal/higher_ed/teaching-schedule` | Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Setujui KRS satu kelas | Dosen wali menyetujui semua KRS anak walinya. | Belum |

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `pt_krs_entries` | Ada | Ada | status/aksi | Belum (arsip lewat status) |
| `pt_krs_items` | lewat KRS | Ada | lewat KRS | Belum (arsip lewat status) |
| `pt_grades` | lewat kelas kuliah | Ada | revisi | Belum (arsip lewat status) |
| `pt_student_semesters` | — | Ada | — | Belum (arsip lewat status) |
| `pt_prior_courses` | Ada | Ada | Ada | hapus |

## 10. Alur Status

KRS: `DRAFT/REJECTED → SUBMITTED → APPROVED/REJECTED/DRAFT`; `APPROVED → DRAFT` selama belum ada nilai. Nilai: `DRAFT → FINAL`, lalu revisi dengan alasan.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Status KRS berubah lewat aksi status. | `POST /higher_ed/krs/{id}/status` | Ada |
| R-02 | Paling banyak 24 SKS, atau 21 bila IPS terakhir di bawah 3,00; satu mata kuliah satu kelas; kuota kelas ditegakkan (K-112). | `PUT /higher_ed/krs/{id}/classes` | Ada |
| R-03 | Nilai hanya diisi dosen pengampu; mata kuliah yang diulang dihitung sekali dengan nilai terbaik (K-112). | `mod-higher-ed/src/marks.rs` | Ada |
| R-04 | KRS diputuskan dosen PA mahasiswa atau ketua program studinya; tanpa keduanya KRS tidak bisa diajukan (K-113). | `mod-higher-ed/src/krs.rs` | Ada |
| R-05 | Kelas yang jamnya bentrok atau prasyaratnya belum lulus tidak bisa dipilih (K-113). | `mod-higher-ed/src/krs.rs` | Ada |
| R-06 | Mata kuliah yang lulus sebelum Edutren memenuhi prasyarat dan masuk IPK, tidak masuk IPS (K-113). | `mod-higher-ed/src/prior.rs`, `marks.rs` | Ada |

## 12. Hak Akses

Izin yang dipakai: `AcademicRead`, `AcademicWrite`, `TeachingRead`, `TeachingWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.
 Rute portal hanya mengembalikan data milik pengguna atau anak walinya.

## 13. Integrasi, Audit, dan Notifikasi

Pelaporan ke PDDikti lewat `pddikti` (konektor). Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Batas SKS dari IPS belum diterapkan. | Mahasiswa dapat mengambil SKS berlebih. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `course_registration` |
| Nama manifest | Perkuliahan & KRS |
| Tier | Plugin |
| Kategori | Perguruan Tinggi (`HigherEducation`) |
| Crate | `mod-academic`, `mod-higher-ed` |
| Prefix API | `/api/v1/academic`, `/api/v1/higher_ed` |
| Prasyarat (informasi, tidak ditegakkan) | `academic` |
| Peran terkait | — |
| UI web generik `/modules/course_registration` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/app/data/DynamicModuleView.svelte`, `frontend/apps/web/src/lib/modules/education/report-cards/ReportCardPanel.svelte`, `frontend/apps/web/src/lib/modules/education/screens/SubjectCatalog.svelte`, `frontend/apps/web/src/lib/modules/education/screens/academic/ClassMembers.svelte`, `frontend/apps/web/src/lib/modules/education/screens/academic/KrsClasses.svelte`, `frontend/apps/web/src/lib/modules/education/screens/marks/ClassGrades.svelte`, `frontend/apps/web/src/lib/modules/education/screens/marks/CocurricularSheet.svelte`, `frontend/apps/web/src/lib/modules/education/screens/marks/ExtracurricularSheet.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/BellTimes.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/EntryDialog.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/GroupRoster.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/TeachingHours.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/TimetableScreen.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/WeekBoard.svelte`, `frontend/apps/web/src/routes/reports/+page.svelte` |
| Jumlah endpoint / tabel | 21 / 0 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/portal/academic/krs` | `portal_krs` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | halaman `Value` | — | — |
| POST | `/portal/higher_ed/krs` | `open_own_krs` | portal | PortalSelf | OpenKrsRequest | `KrsRow` | gateway | — |
| GET | `/portal/higher_ed/krs/periods` | `own_krs_periods` | portal | PortalSelf | — | `KrsOpening` | — | — |
| GET | `/portal/higher_ed/krs/{id}/classes` | `list_own_krs_classes` | portal | PortalSelf | path:Uuid | `KrsClasses` | — | — |
| PUT | `/portal/higher_ed/krs/{id}/classes` | `set_own_krs_classes` | portal | PortalSelf | KrsClassesRequest | `KrsClasses` | gateway | — |
| POST | `/portal/higher_ed/krs/{id}/status` | `set_own_krs_status` | portal | PortalSelf | KrsStatusRequest | `KrsRow` | gateway | — |
| GET | `/higher_ed/student-semesters` | `list_student_semesters` | staff | AcademicRead | KeysetQuery | halaman `StudentSemesterRow` | — | — |
| GET | `/higher_ed/krs` | `list_krs` | staff | AcademicRead | KrsQuery | halaman `KrsRow` | — | — |
| POST | `/higher_ed/krs` | `create_krs` | staff | AcademicWrite | CreateKrsRequest | `KrsRow` | gateway | — |
| GET | `/higher_ed/krs/{id}` | `show_krs` | staff | AcademicRead | path:Uuid | `KrsRow` | — | — |
| POST | `/higher_ed/krs/{id}/status` | `set_krs_status` | staff | AcademicWrite | KrsStatusRequest | `KrsRow` | gateway | — |
| GET | `/higher_ed/krs/{id}/classes` | `list_krs_classes` | staff | AcademicRead | path:Uuid | `KrsClasses` | — | — |
| PUT | `/higher_ed/krs/{id}/classes` | `set_krs_classes` | staff | AcademicWrite | KrsClassesRequest | `KrsClasses` | gateway | — |
| GET | `/higher_ed/grades` | `list_grades` | staff | TeachingRead | KeysetQuery | halaman `GradeRow` | — | — |
| POST | `/higher_ed/grades/{id}/revise` | `revise_grade` | staff | TeachingWrite | ReviseGradeRequest | `GradeRow` | gateway | — |
| GET | `/higher_ed/class-offerings/{id}/grades` | `show_class_grades` | staff | TeachingRead | path:Uuid | `ClassGrades` | — | — |
| POST | `/higher_ed/class-offerings/{id}/grades` | `save_class_grades` | staff | TeachingWrite | ClassGradesRequest | `ClassGrades` | gateway | — |
| GET | `/higher_ed/prior-courses` | `list_prior` | staff | AcademicRead | PriorQuery | halaman `PriorCourse` | — | — |
| POST | `/higher_ed/prior-courses` | `create_prior` | staff | AcademicWrite | CreatePriorRequest | `PriorCourse` | gateway | — |
| PATCH | `/higher_ed/prior-courses/{id}` | `update_prior` | staff | AcademicWrite | UpdatePriorRequest | `PriorCourse` | gateway | — |
| DELETE | `/higher_ed/prior-courses/{id}` | `delete_prior` | staff | AcademicWrite | path:Uuid | `PriorCourse` | gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /portal/academic/krs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`OpenKrsRequest`** — dipakai `POST /portal/higher_ed/krs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `period_id` | `Uuid` | ya | — |

**`KrsClassesRequest`** — dipakai `PUT /portal/higher_ed/krs/{id}/classes`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `offering_ids` | `Vec<Uuid>` | ya | — |

**`KrsStatusRequest`** — dipakai `POST /portal/higher_ed/krs/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`KrsQuery`** — dipakai `GET /higher_ed/krs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Option<Uuid>` | tidak | — |
| `period_id` | `Option<Uuid>` | tidak | — |
| `mine` | `bool` | tidak | Only the plans the caller decides on. |

**`CreateKrsRequest`** — dipakai `POST /higher_ed/krs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `study_program_id` | `Uuid` | ya | — |
| `period_id` | `Uuid` | ya | — |
| `semester` | `i16` | ya | — |

**`ReviseGradeRequest`** — dipakai `POST /higher_ed/grades/{id}/revise`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `numeric_score` | `f64` | ya | — |
| `reason` | `String` | ya | — |

**`ClassGradesRequest`** — dipakai `POST /higher_ed/class-offerings/{id}/grades`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `scores` | `Vec<ScoreEntry>` | tidak | — |
| `finalize` | `bool` | tidak | Lock every grade of the class; all students need a score by then. |

**`PriorQuery`** — dipakai `GET /higher_ed/prior-courses`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Option<Uuid>` | tidak | — |

**`CreatePriorRequest`** — dipakai `POST /higher_ed/prior-courses`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `course_id` | `Uuid` | ya | — |
| `letter_grade` | `String` | ya | — |
| `origin` | `Option<String>` | tidak | `EARLIER` when empty. |
| `note` | `Option<String>` | tidak | — |

**`UpdatePriorRequest`** — dipakai `PATCH /higher_ed/prior-courses/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `letter_grade` | `Option<String>` | tidak | — |
| `origin` | `Option<String>` | tidak | — |
| `note` | `Option<Option<String>>` | tidak | — |

### A.4 DTO response

- **`KrsRow`**: `id`, `student_id`, `study_program_id`, `period_id`, `semester`, `total_sks`, `status`, `created_at`, `advisor_employee_id`?, `decided_by_me`, `has_advisor`
- **`KrsOpening`**: `blocked`?, `periods`
- **`KrsClasses`**: `id`, `title`, `status`, `editable`, `advisor_name`?, `total_sks`, `max_sks`, `last_gpa`?, `classes`
- **`StudentSemesterRow`**: `id`, `student_id`, `period_id`, `semester_no`, `ips`, `ipk`, `credits_taken`, `credits_total`, `status`, `created_at`
- **`GradeRow`**: `id`, `krs_item_id`, `student_id`, `course_id`, `numeric_score`?, `letter_grade`?, `grade_point`?, `status`, `taught_by_me`, `created_at`
- **`ClassGrades`**: `title`, `scale`, `students`
- **`PriorCourse`**: `id`, `student_id`, `course_id`, `letter_grade`, `grade_point`, `origin`, `note`?, `created_at`

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `NOT_A_STUDENT` | FR-EDU-01 | KRS hanya diisi mahasiswa yang bersangkutan. | GET /portal/higher_ed/krs/periods; GET /portal/higher_ed/krs/{id}/classes; POST /portal/higher_ed/krs; POST /portal/higher_ed/krs/{id}/status; PUT /portal/higher_ed/krs/{id}/classes |
| `NOT_THE_ADVISOR` | FR-EDU-01 | KRS ini hanya diputuskan dosen PA mahasiswa atau ketua program studinya. | POST /higher_ed/krs/{id}/status; POST /portal/higher_ed/krs/{id}/status |
| `PT_ADVISOR_MISSING` | FR-EDU-01 | Mahasiswa ini belum punya dosen PA. Tetapkan dulu lewat menu Dosen PA, lalu ajukan lagi. | POST /higher_ed/krs/{id}/status; POST /portal/higher_ed/krs/{id}/status |
| `PT_CLASS_NOT_FOUND` | — | Kelas kuliah tidak ditemukan pada ruang kerja ini. | GET /higher_ed/class-offerings/{id}/grades; POST /higher_ed/class-offerings/{id}/grades; POST /higher_ed/grades/{id}/revise |
| `PT_CLASS_NOT_OFFERED` | — | Ada kelas yang tidak dibuka untuk program studi dan semester KRS ini. Muat ulang daftarnya. | PUT /higher_ed/krs/{id}/classes; PUT /portal/higher_ed/krs/{id}/classes |
| `PT_GRADES_INCOMPLETE` | FR-EDU-06 | Belum ada mahasiswa dengan KRS yang disetujui di kelas ini. | POST /higher_ed/class-offerings/{id}/grades |
| `PT_GRADE_NOT_FINAL` | FR-EDU-06 | Nilai ini belum final. Ubah langsung lewat Isi nilai di Kelas kuliah. | POST /higher_ed/grades/{id}/revise |
| `PT_GRADE_NOT_FOUND` | — | Nilai tidak ditemukan pada ruang kerja ini. | POST /higher_ed/grades/{id}/revise |
| `PT_GRADE_NOT_PASSED` | — | Pilih nilai A, B, C, atau D. Mata kuliah yang belum lulus tidak dicatat di sini. | PATCH /higher_ed/prior-courses/{id}; POST /higher_ed/prior-courses |
| `PT_KRS_DUPLICATE` | FR-EDU-01 | KRS mahasiswa untuk semester itu sudah ada. | POST /higher_ed/krs; POST /portal/higher_ed/krs |
| `PT_KRS_EMPTY` | FR-EDU-01 | KRS ini belum memuat kelas. Tekan Pilih kelas dulu. | POST /higher_ed/krs/{id}/status; POST /portal/higher_ed/krs/{id}/status |
| `PT_KRS_GRADED` | FR-EDU-01 | KRS ini tidak bisa dibuka lagi karena sudah ada nilai mata kuliahnya. | POST /higher_ed/krs/{id}/status; POST /portal/higher_ed/krs/{id}/status |
| `PT_KRS_INVALID` | — | Semester harus antara 1 dan 14. | POST /higher_ed/krs |
| `PT_KRS_NOT_ALLOWED` | FR-EDU-01 | — | POST /portal/higher_ed/krs |
| `PT_KRS_STATUS_ORDER` | FR-EDU-01 | — | POST /higher_ed/krs/{id}/status; POST /portal/higher_ed/krs/{id}/status |
| `PT_NOT_IN_CLASS` | — | Ada mahasiswa yang KRS-nya tidak lagi disetujui untuk kelas ini. Muat ulang daftarnya. | POST /higher_ed/class-offerings/{id}/grades |
| `PT_PERIOD_CLOSED` | — | KRS semester ini tidak bisa dibuat: sudah ada, sudah berakhir, atau belum ada kelas yang dibuka. | POST /portal/higher_ed/krs |
| `PT_PERIOD_ENDED` | FR-EDU-01 | Semester KRS ini sudah berakhir, jadi tidak bisa diubah lagi. | POST /portal/higher_ed/krs/{id}/status; PUT /portal/higher_ed/krs/{id}/classes |
| `PT_PRIOR_DUPLICATE` | FR-EDU-01 | Mata kuliah ini sudah tercatat lulus untuk mahasiswa itu. Ubah catatan yang ada. | POST /higher_ed/prior-courses |
| `PT_SCORE_INVALID` | — | Nilai angka harus antara 0 dan 100. | POST /higher_ed/grades/{id}/revise |
| `STATUS_FINAL` | FR-EDU-01 | Kelas hanya bisa diubah selama KRS masih draf atau ditolak. Kembalikan KRS ke draf dulu. | POST /higher_ed/class-offerings/{id}/grades; PUT /higher_ed/krs/{id}/classes; PUT /portal/higher_ed/krs/{id}/classes |

### A.8 Konfigurasi UI web generik

Judul: **Perkuliahan & KRS** — layar `/course_registration/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `krs` |  | `pt_krs_entries` | ya |
| `krs-item` |  | `pt_krs_items` | ya |
| `nilai-mk` |  | `pt_grades` | ya |
| `mk-lulus` |  | `pt_prior_courses` | ya |
| `status-semester` |  | `pt_student_semesters` | ya |
| `khs` |  | `pt_student_semesters` | ya |

<!-- AUTO:END -->
