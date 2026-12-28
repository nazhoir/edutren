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
| F-01 | KRS | Ajukan dan setujui KRS. | Ada |
| F-02 | Status semester | Aktif/cuti/nonaktif per semester. | Ada |
| F-03 | Nilai & KHS | Nilai mata kuliah dan IPS. | Ada |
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
| FM-01 create_krs | `POST /higher_ed/krs` | `student_id` (wajib), `study_program_id` (wajib), `period_id` (wajib), `semester` (wajib), `total_sks` (wajib) | `PT_KRS_INVALID`, `PT_KRS_DUPLICATE` | Ada (API) |
| FM-02 set_krs_status | `POST /higher_ed/krs/{id}/status` | `status` (wajib) | `PT_KRS_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | portal krs | terautentikasi (portal, data milik sendiri) | `GET /portal/academic/krs` | Ada (API) |
| A-02 | list student semesters | `AcademicRead` | `GET /higher_ed/student-semesters` | Ada (API) |
| A-03 | list grades | `AcademicRead` | `GET /higher_ed/grades` | Ada (API) |
| A-04 | list krs | `AcademicRead` | `GET /higher_ed/krs` | Ada (API) |
| A-05 | create krs | `AcademicWrite` | `POST /higher_ed/krs` | Ada (API) |
| A-06 | set krs status | `AcademicWrite` | `POST /higher_ed/krs/{id}/status` | Ada (API) |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Setujui KRS satu kelas | Dosen wali menyetujui semua KRS anak walinya. | Belum |

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `pt_krs_entries` | Ada | Ada | status/aksi | Belum (arsip lewat status) |
| `pt_krs_items` | — | Ada | — | Belum (arsip lewat status) |
| `pt_grades` | — | Ada | — | Belum (arsip lewat status) |
| `pt_student_semesters` | — | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

KRS: `DRAFT → SUBMITTED → APPROVED/REJECTED`.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Status KRS berubah lewat aksi status. | `POST /higher_ed/krs/{id}/status` | Ada |

## 12. Hak Akses

Izin yang dipakai: `AcademicRead`, `AcademicWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.
 Rute portal hanya mengembalikan data milik pengguna atau anak walinya.

## 13. Integrasi, Audit, dan Notifikasi

Pelaporan ke PDDikti lewat `pddikti` (konektor). Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Batas SKS dari IPS belum diterapkan. | Mahasiswa dapat mengambil SKS berlebih. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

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
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/app/data/DynamicModuleView.svelte`, `frontend/apps/web/src/lib/modules/education/report-cards/ReportCardPanel.svelte`, `frontend/apps/web/src/lib/modules/education/screens/SubjectCatalog.svelte`, `frontend/apps/web/src/lib/modules/education/screens/academic/ClassMembers.svelte`, `frontend/apps/web/src/lib/modules/education/screens/marks/CocurricularSheet.svelte`, `frontend/apps/web/src/lib/modules/education/screens/marks/ExtracurricularSheet.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/BellTimes.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/EntryDialog.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/GroupRoster.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/TeachingHours.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/TimetableScreen.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/WeekBoard.svelte`, `frontend/apps/web/src/routes/reports/+page.svelte` |
| Jumlah endpoint / tabel | 6 / 0 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/portal/academic/krs` | `portal_krs` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | halaman `Value` | — | — |
| GET | `/higher_ed/student-semesters` | `list_student_semesters` | staff | AcademicRead | KeysetQuery | halaman `StudentSemesterRow` | — | — |
| GET | `/higher_ed/grades` | `list_grades` | staff | TeachingRead | KeysetQuery | halaman `GradeRow` | — | — |
| GET | `/higher_ed/krs` | `list_krs` | staff | AcademicRead | KrsQuery | halaman `KrsRow` | — | — |
| POST | `/higher_ed/krs` | `create_krs` | staff | AcademicWrite | CreateKrsRequest | `KrsRow` | gateway | — |
| POST | `/higher_ed/krs/{id}/status` | `set_krs_status` | staff | AcademicWrite | StatusRequest | `KrsRow` | gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /portal/academic/krs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`KrsQuery`** — dipakai `GET /higher_ed/krs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Option<Uuid>` | tidak | — |
| `period_id` | `Option<Uuid>` | tidak | — |

**`CreateKrsRequest`** — dipakai `POST /higher_ed/krs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `study_program_id` | `Uuid` | ya | — |
| `period_id` | `Uuid` | ya | — |
| `semester` | `i16` | ya | — |
| `total_sks` | `i16` | ya | — |

**`StatusRequest`** — dipakai `POST /higher_ed/krs/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

### A.4 DTO response

- **`StudentSemesterRow`**: `id`, `student_id`, `period_id`, `semester_no`, `ips`, `ipk`, `credits_taken`, `credits_total`, `status`, `created_at`
- **`GradeRow`**: `id`, `krs_item_id`, `student_id`, `course_id`, `numeric_score`?, `letter_grade`?, `grade_point`?, `status`, `created_at`
- **`KrsRow`**: `id`, `student_id`, `study_program_id`, `period_id`, `semester`, `total_sks`, `status`, `created_at`

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `PT_KRS_DUPLICATE` | FR-EDU-01 | KRS mahasiswa untuk periode itu sudah ada. | POST /higher_ed/krs |
| `PT_KRS_INVALID` | FR-EDU-01 | Semester 1-14 dan total SKS 1-30. | POST /higher_ed/krs |
| `PT_KRS_NOT_FOUND` | — | KRS tidak ditemukan pada ruang kerja ini. | POST /higher_ed/krs/{id}/status |
| `PT_PERIOD_NOT_FOUND` | — | Periode akademik tidak ditemukan pada ruang kerja ini. | POST /higher_ed/krs |

### A.8 Konfigurasi UI web generik

Judul: **Perkuliahan & KRS** — layar `/course_registration/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `krs` |  | `pt_krs_entries` | ya |
| `krs-item` |  | `pt_krs_items` | ya |
| `nilai-mk` |  | `pt_grades` | ya |
| `status-semester` |  | `pt_student_semesters` | ya |
| `khs` |  | `pt_student_semesters` | ya |

<!-- AUTO:END -->
