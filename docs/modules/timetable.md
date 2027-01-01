# Jadwal Pelajaran — `timetable`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `timetable` |
| Nama tampil | Jadwal Pelajaran |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/academic`, `/api/v1/portal/academic` (portal) |
| Crate | `mod-academic` |
| Skema data | `m_academic` (milik modul induk `academic`) |
| Menu | Plugin › Pendidikan › Jadwal Pelajaran |
| Prasyarat | `academic` |
| Status implementasi | Backend dan papan jadwal web tersedia. |

Modul ini adalah **facet**: tabel dan handler tetap di modul induk `academic` (skema `m_academic`), tetapi menu, izin pasang, dan langganan dipisah sebagai modul sendiri. Rute di bawah prefix induk ditolak `MODULE_NOT_ENABLED` bila facet ini tidak aktif, walaupun modul induk aktif (`edutren-shared/src/facets.rs`, `module_guard`, `authorize_table_module`). Migrasi `20261210000099_module_facets.sql` mengaktifkan facet otomatis untuk lembaga yang sudah memakai modul induk. Memasang modul induk ikut memasang facet-nya; menonaktifkan atau mencopot modul induk ikut menonaktifkan atau mencopot facet-nya.

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Menyusun jadwal pelajaran pekanan per rombel tanpa bentrok guru maupun rombel, beserta guru pengganti harian.

**Termasuk.** Jadwal pekanan dan siklus pekan, jam pelajaran, guru pengganti per tanggal, jadwal saya di portal.

**Tidak termasuk.** Kalender akademik, periode, rombel, dan penugasan mengajar tetap di `academic`; presensi di `attendance`.

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Jadwal pekanan | Hari 1–7, jam mulai < selesai, mode pekanan/siklus/tanggal khusus. | Ada |
| F-02 | Cek bentrok | Guru, rombel, atau ruang tidak boleh dobel pada jam, pekan, dan kelompok yang sama. Ruang boleh dipakai bersama bila disetujui. | Ada |
| F-03 | Guru pengganti | Satu pengganti per jadwal per tanggal. | Ada |
| F-04 | Jadwal saya | Siswa dan guru melihat jadwal dari portal. | Ada |
| F-05 | Isi otomatis | Mengisi jam kosong dari jam mengajar per kelas dan hari hadir guru, tanpa bentrok. Jadwal yang sudah ada tidak digeser. Jam yang tidak muat disebut beserta sebabnya, dan hasilnya dapat dibatalkan. | Ada |
| F-06 | Papan pekanan | Taruh, seret, tukar, dan hapus pelajaran per kelas; sel yang bentrok ditandai dengan alasannya. Tampilan per guru dan cetak per kelas. | Ada |
| F-07 | Jam mengajar | Mapel, guru, dan JP per pekan diisi dalam satu tabel per kelas, beserta hari hadir guru. | Ada |
| F-08 | Jam pelajaran | Hari sekolah dan susunan jam; hari tertentu (mis. Jumat) boleh punya susunan sendiri. Jadwal ikut bergeser saat jam berubah. | Ada |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| edu_schedules | `edu_schedules` |  | — |
| edu_schedule_substitutions | `edu_schedule_substitutions` |  | — |
| edu_time_slots | `edu_time_slots` | Satu pola umum (`REGULER`) atau pola per hari | — |
| edu_timetable_settings | `edu_timetable_settings` | Hari sekolah, hari hadir guru, dan kode guru (`teacher_codes`), satu baris per ruang kerja | — |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/timetable/weekly-schedules` (Jadwal pekanan) | papan (`TimetableScreen.svelte`): Jadwal, Guru & jam mengajar, Jam pelajaran | `edu_schedules` |
| H-02 | `/modules/timetable/schedules` (Daftar jadwal) | daftar + form | `edu_schedules` |
| H-03 | `/modules/timetable/time-slots` (Jam pelajaran) | tab Jam pelajaran pada papan | `edu_time_slots` |
| H-04 | `/modules/timetable/substitutions` (Guru pengganti) | daftar + form | `edu_schedule_substitutions` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_schedule | `POST /academic/schedules` | `period_id` (wajib), `study_group_id` (wajib), `subject` (wajib), `employee_id`, `assignment_id`, `day_of_week` (wajib), `starts_at`, `ends_at`, `starts_minute`, `ends_minute`, `room`, `room_shared`, `schedule_mode`, `cycle_length`, `active_weeks`, `cycle_anchor_date`, `specific_dates`, `week_label` | `ACADEMIC_SUBJECT_INVALID`, `ACADEMIC_DAY_INVALID`, `ACADEMIC_TIME_RANGE_INVALID`, `ACADEMIC_CYCLE_LENGTH_INVALID`, `ACADEMIC_ACTIVE_WEEKS_INVALID`, `ACADEMIC_SPECIFIC_DATES_REQUIRED`, `ACADEMIC_WEEK_LABEL_INVALID`, `ACADEMIC_GROUP_NOT_FOUND`, `ACADEMIC_SCHEDULE_PERIOD_MISMATCH`, `ACADEMIC_HOMEROOM_NOT_FOUND`, `ACADEMIC_ASSIGNMENT_NOT_FOUND`, `ACADEMIC_ASSIGNMENT_MISMATCH`, `ACADEMIC_ASSIGNMENT_TEACHER_MISMATCH`, `ACADEMIC_SCHEDULE_CONFLICT`, `ACADEMIC_ROOM_BUSY`, `ACADEMIC_TIME_INVALID` | Ada (API) |
| FM-02 create_substitution | `POST /academic/schedules/{id}/substitutions` | `substitute_employee_id` (wajib), `substitute_date` (wajib), `reason` | `ACADEMIC_SCHEDULE_NOT_FOUND`, `ACADEMIC_HOMEROOM_NOT_FOUND`, `ACADEMIC_SUBSTITUTION_DUPLICATE`, `ACADEMIC_DATE_INVALID` | Ada |
| FM-03 jam pelajaran | `PUT /academic/timetable/hours` | `school_days`, `slots[]` (`day_group`, `label`, `starts_minute`, `ends_minute`, `kind`) | `TIMETABLE_HOURS_INVALID`, `TIMETABLE_HOURS_IN_USE` | Ada |
| FM-04 hari hadir guru | `PUT /academic/timetable/teachers/{id}/days` | `days` (kosong = tiap hari sekolah) | `ACADEMIC_HOMEROOM_NOT_FOUND` | Ada |
| FM-04a kode guru | `PUT /academic/timetable/teachers/{id}/code` | `code` (kosong = nomor bebas berikutnya), maksimal 8 karakter, unik per ruang kerja | `TEACHER_CODE_INVALID`, `TEACHER_CODE_TAKEN`, `ACADEMIC_HOMEROOM_NOT_FOUND` | Ada |
| FM-05 jam mengajar per kelas | `PUT /academic/timetable/groups/{id}/assignments` | `items[]` (`subject_id`, `employee_id`, `weekly_hours`, `group_label`) | `TIMETABLE_SUBJECT_REPEATED` | Ada |
| FM-06 satu pelajaran | `POST /academic/timetable/entries`, `PATCH /academic/timetable/entries/{id}` | `assignment_id`, hari, jam, `room`, `share_room`, `weeks` (`ALL`/`ODD`/`EVEN`), `swap_with` | `ACADEMIC_SCHEDULE_CONFLICT`, `ACADEMIC_ROOM_BUSY`, `TIMETABLE_ROOM_INVALID` | Ada |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list schedules | `AcademicRead` | `GET /academic/schedules` | Ada (API) |
| A-02 | create schedule | `AcademicWrite` | `POST /academic/schedules` | Ada (API) |
| A-03 | create substitution | `AcademicWrite` | `POST /academic/schedules/{id}/substitutions` | Ada (API) |
| A-05 | baca papan | `AcademicRead` | `GET /academic/timetable` | Ada |
| A-06 | hapus pelajaran | `AcademicWrite`, bukan peran guru | `DELETE /academic/timetable/entries/{id}` | Ada |
| A-04 | portal schedules | terautentikasi (portal, data milik sendiri) | `GET /portal/academic/schedules` | Ada (API) |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Salin semester lalu | `POST /academic/timetable/copy`; rombel dicocokkan menurut nama, jam mengajar dan jadwalnya ikut. Ruang yang sudah terpakai dikosongkan dan jumlahnya disebutkan. | Ada |
| B-02 | Isi otomatis | `POST /academic/timetable/generate` untuk satu kelas atau semua kelas. | Ada |
| B-03 | Kosongkan | `POST /academic/timetable/clear` untuk satu kelas, semua kelas, atau hasil isi otomatis terakhir. | Ada |

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `edu_schedules` | Ada | Ada | — | Belum (arsip lewat status) |
| `edu_schedule_substitutions` | — | Ada | status/aksi | Belum (arsip lewat status) |
| `edu_time_slots` | — | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Jadwal tidak memiliki siklus status; perubahan dilakukan dengan menyunting atau menambah jadwal baru.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Jadwal tidak bentrok. | `ACADEMIC_SCHEDULE_CONFLICT` | Ada |
| R-02 | Periode jadwal = periode rombel. | `ACADEMIC_SCHEDULE_PERIOD_MISMATCH` | Ada |
| R-03 | Pengganti tidak dobel per tanggal. | `ACADEMIC_SUBSTITUTION_DUPLICATE` | Ada |
| R-04 | Bentrok hanya dihitung untuk semester yang tanggalnya beririsan. | migrasi `20261223000131` | Ada |
| R-05 | Papan, Daftar jadwal (`POST /academic/schedules`), dan guru pengganti hanya diubah oleh peran penyusun jadwal; guru, musyrif, pustakawan, dan petugas UKS hanya melihat. | `TIMETABLE_VIEW_ONLY` | Ada |
| R-06 | Satu JP = satu baris `edu_schedules`, dasar hitung jam mengajar di penggajian. | `timetable.rs` | Ada |
| R-07 | Satu ruang satu kelas pada jam yang sama, kecuali `room_shared`; lapangan dan masjid tidak diperiksa. | migrasi `20261223000132`, `ACADEMIC_ROOM_BUSY` | Ada |

## 12. Hak Akses

Izin yang dipakai: `AcademicRead`, `AcademicWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.
 Rute portal hanya mengembalikan data milik pengguna atau anak walinya.

## 13. Integrasi, Audit, dan Notifikasi

Memakai rombel, periode, dan penugasan dari `academic`. Notifikasi (target): guru pengganti diberi tahu. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Ruang masih teks bebas, belum dipilih dari master ruang. | Ruang yang sama dengan nama berbeda tidak terdeteksi bentrok. | P3 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `timetable` |
| Nama manifest | Jadwal Pelajaran |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-academic` |
| Prefix API | `/api/v1/academic` |
| Prasyarat (informasi, tidak ditegakkan) | `academic` |
| Peran terkait | — |
| UI web generik `/modules/timetable` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/app/data/DynamicModuleView.svelte`, `frontend/apps/web/src/lib/modules/education/report-cards/ReportCardPanel.svelte`, `frontend/apps/web/src/lib/modules/education/screens/SubjectCatalog.svelte`, `frontend/apps/web/src/lib/modules/education/screens/academic/ClassMembers.svelte`, `frontend/apps/web/src/lib/modules/education/screens/marks/CocurricularSheet.svelte`, `frontend/apps/web/src/lib/modules/education/screens/marks/ExtracurricularSheet.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/BellTimes.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/EntryDialog.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/GroupRoster.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/TeachingHours.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/TimetableScreen.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/WeekBoard.svelte`, `frontend/apps/web/src/routes/reports/+page.svelte` |
| Jumlah endpoint / tabel | 15 / 0 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/academic/schedules` | `list_schedules` | staff | AcademicRead | ScheduleFilter | halaman `ScheduleRow` | — | — |
| POST | `/academic/schedules` | `create_schedule` | staff | AcademicWrite | CreateScheduleRequest | `ScheduleRow` | gateway | — |
| POST | `/academic/schedules/{id}/substitutions` | `create_substitution` | staff | AcademicWrite | CreateSubstitutionRequest | `SubstitutionRow` | gateway | — |
| GET | `/academic/timetable` | `board` | staff | AcademicRead | BoardQuery | `Board` | — | — |
| PUT | `/academic/timetable/hours` | `set_hours` | staff | AcademicWrite | HoursRequest | `HoursResult` | domain + gateway | — |
| PUT | `/academic/timetable/teachers/{id}/days` | `set_teacher_days` | staff | AcademicWrite | TeacherDaysRequest | daftar `i16` | domain + gateway | — |
| PUT | `/academic/timetable/teachers/{id}/code` | `set_teacher_code` | staff | AcademicWrite | TeacherCodeRequest | `String` | domain + gateway | — |
| PUT | `/academic/timetable/groups/{id}/assignments` | `set_assignments` | staff | AcademicWrite | AssignmentsRequest | `AssignmentsResult` | domain + gateway | — |
| POST | `/academic/timetable/entries` | `create_entry` | staff | AcademicWrite | EntryRequest | daftar `EntryRow` | domain + gateway | — |
| PATCH | `/academic/timetable/entries/{id}` | `update_entry` | staff | AcademicWrite | EntryUpdate | daftar `EntryRow` | domain + gateway | — |
| DELETE | `/academic/timetable/entries/{id}` | `delete_entry` | staff | AcademicWrite | path:Uuid | `Removed` | domain + gateway | — |
| POST | `/academic/timetable/generate` | `generate` | staff | AcademicWrite | PeriodRequest | `GenerateResult` | domain + gateway | — |
| POST | `/academic/timetable/clear` | `clear` | staff | AcademicWrite | ClearRequest | `Removed` | domain + gateway | — |
| POST | `/academic/timetable/copy` | `copy_period` | staff | AcademicWrite | CopyRequest | `CopyResult` | domain + gateway | — |
| GET | `/portal/academic/schedules` | `portal_schedules` | portal | terautentikasi (tanpa izin khusus) | PortalScheduleFilter | halaman `Value` | — | — |

### A.3 DTO request

**`ScheduleFilter`** — dipakai `GET /academic/schedules`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `period_id` | `Option<Uuid>` | tidak | — |
| `study_group_id` | `Option<Uuid>` | tidak | — |
| `employee_id` | `Option<Uuid>` | tidak | — |
| `date` | `Option<NaiveDate>` | tidak | — |

**`CreateScheduleRequest`** — dipakai `POST /academic/schedules`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `period_id` | `Uuid` | ya | — |
| `study_group_id` | `Uuid` | ya | — |
| `subject` | `String` | ya | — |
| `employee_id` | `Option<Uuid>` | tidak | — |
| `assignment_id` | `Option<Uuid>` | tidak | — |
| `day_of_week` | `i16` | ya | — |
| `starts_at` | `Option<String>` | tidak | — |
| `ends_at` | `Option<String>` | tidak | — |
| `starts_minute` | `Option<i16>` | tidak | — |
| `ends_minute` | `Option<i16>` | tidak | — |
| `room` | `Option<String>` | tidak | — |
| `room_shared` | `bool` | tidak | — |
| `schedule_mode` | `Option<String>` | tidak | — |
| `cycle_length` | `Option<i16>` | tidak | — |
| `active_weeks` | `Option<Vec<i16>>` | tidak | — |
| `cycle_anchor_date` | `Option<NaiveDate>` | tidak | — |
| `specific_dates` | `Option<Vec<NaiveDate>>` | tidak | — |
| `week_label` | `Option<String>` | tidak | — |

**`CreateSubstitutionRequest`** — dipakai `POST /academic/schedules/{id}/substitutions`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `substitute_employee_id` | `Uuid` | ya | — |
| `substitute_date` | `String` | ya | — |
| `reason` | `Option<String>` | tidak | — |

**`BoardQuery`** — dipakai `GET /academic/timetable`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

**`HoursRequest`** — dipakai `PUT /academic/timetable/hours`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

**`TeacherDaysRequest`** — dipakai `PUT /academic/timetable/teachers/{id}/days`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

**`TeacherCodeRequest`** — dipakai `PUT /academic/timetable/teachers/{id}/code`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

**`AssignmentsRequest`** — dipakai `PUT /academic/timetable/groups/{id}/assignments`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

**`EntryRequest`** — dipakai `POST /academic/timetable/entries`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

**`EntryUpdate`** — dipakai `PATCH /academic/timetable/entries/{id}`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

**`PeriodRequest`** — dipakai `POST /academic/timetable/generate`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

**`ClearRequest`** — dipakai `POST /academic/timetable/clear`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

**`CopyRequest`** — dipakai `POST /academic/timetable/copy`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

**`PortalScheduleFilter`** — dipakai `GET /portal/academic/schedules`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `date` | `Option<NaiveDate>` | tidak | — |

### A.4 DTO response

- **`ScheduleRow`**: `id`, `period_id`, `study_group_id`, `subject`, `employee_id`?, `employee_name`?, `assignment_id`?, `group_label`?, `day_of_week`, `starts_at`, `ends_at`, `starts_minute`, `ends_minute`, `room`?, `room_shared`, `schedule_mode`, `cycle_length`, `active_weeks`, `cycle_anchor_date`?, `specific_dates`, `week_label`?, `created_at`
- **`SubstitutionRow`**: `id`, `schedule_id`, `substitute_employee_id`, `substitute_date`, `reason`?, `created_at`

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ACADEMIC_ACTIVE_WEEKS_INVALID` | FR-EDU-05 | active_weeks harus berisi nomor pekan 1..cycle_length. | POST /academic/schedules |
| `ACADEMIC_ASSIGNMENT_MISMATCH` | FR-EDU-05 | Penugasan mengajar harus sesuai dengan periode dan rombel jadwal. | POST /academic/schedules |
| `ACADEMIC_ASSIGNMENT_NOT_FOUND` | — | Penugasan mengajar tidak ditemukan pada ruang kerja ini. | POST /academic/schedules; POST /academic/timetable/entries; PUT /academic/timetable/groups/{id}/assignments |
| `ACADEMIC_ASSIGNMENT_TEACHER_MISMATCH` | FR-EDU-05 | Guru pada jadwal harus sama dengan guru pada penugasan yang dipilih. | POST /academic/schedules |
| `ACADEMIC_CYCLE_LENGTH_INVALID` | FR-EDU-05 | cycle_length harus antara 1 dan 52 pekan. | POST /academic/schedules |
| `ACADEMIC_DATE_INVALID` | FR-EDU-04 | {field} harus berformat YYYY-MM-DD. | POST /academic/schedules/{id}/substitutions |
| `ACADEMIC_DAY_INVALID` | FR-EDU-05 | day_of_week harus 1 (Senin) sampai 7 (Minggu). | POST /academic/schedules |
| `ACADEMIC_GROUP_LABEL_INVALID` | — | Label kelompok maksimal 40 karakter. | PUT /academic/timetable/groups/{id}/assignments |
| `ACADEMIC_GROUP_NOT_FOUND` | — | Rombel tidak ditemukan pada ruang kerja ini. | POST /academic/schedules; POST /academic/timetable/entries; PUT /academic/timetable/groups/{id}/assignments |
| `ACADEMIC_HOMEROOM_NOT_FOUND` | — | Guru tidak ditemukan pada ruang kerja ini. | POST /academic/schedules; POST /academic/schedules/{id}/substitutions; PUT /academic/timetable/groups/{id}/assignments; PUT /academic/timetable/teachers/{id}/code; PUT /academic/timetable/teachers/{id}/days |
| `ACADEMIC_PERIOD_NOT_FOUND` | — | Semester tidak ditemukan pada ruang kerja ini. | GET /academic/timetable; POST /academic/timetable/copy; POST /academic/timetable/generate |
| `ACADEMIC_REFERENCE_NOT_FOUND` | — | Mata pelajaran tidak ditemukan pada ruang kerja ini. | PUT /academic/timetable/groups/{id}/assignments |
| `ACADEMIC_ROOM_BUSY` | FR-EDU-05 | — | POST /academic/schedules |
| `ACADEMIC_SCHEDULE_CONFLICT` | FR-EDU-05 | Jadwal bentrok dengan guru atau rombel lain pada jam, pekan, dan kelompok yang sama. | PATCH /academic/timetable/entries/{id}; POST /academic/schedules; POST /academic/timetable/copy; POST /academic/timetable/entries; PUT /academic/timetable/groups/{id}/assignments |
| `ACADEMIC_SCHEDULE_NOT_FOUND` | — | Jadwal tidak ditemukan pada ruang kerja ini. | DELETE /academic/timetable/entries/{id}; POST /academic/schedules/{id}/substitutions |
| `ACADEMIC_SCHEDULE_PERIOD_MISMATCH` | FR-EDU-05 | Periode jadwal harus sama dengan periode rombel. | POST /academic/schedules |
| `ACADEMIC_SPECIFIC_DATES_REQUIRED` | FR-EDU-05 | specific_dates wajib diisi jika schedule_mode adalah CUSTOM_DATES. | POST /academic/schedules |
| `ACADEMIC_SUBJECT_INVALID` | FR-EDU-05 | Mapel wajib diisi, maksimal 80 karakter. | POST /academic/schedules |
| `ACADEMIC_SUBSTITUTION_BUSY` | — | Guru pengganti sedang mengajar di {group} pada jam itu. | POST /academic/schedules/{id}/substitutions |
| `ACADEMIC_SUBSTITUTION_DATE_INVALID` | — | Pelajaran ini tidak berlangsung pada tanggal itu. Pilih tanggal sesuai hari, pekan, dan semester jadwalnya. | POST /academic/schedules/{id}/substitutions |
| `ACADEMIC_SUBSTITUTION_DUPLICATE` | FR-EDU-05 | Guru pengganti untuk tanggal tersebut sudah ditetapkan. | POST /academic/schedules/{id}/substitutions |
| `ACADEMIC_SUBSTITUTION_SAME_TEACHER` | — | Guru pengganti harus berbeda dari guru pengampunya. | POST /academic/schedules/{id}/substitutions |
| `ACADEMIC_TIME_INVALID` | FR-EDU-05 | {field} harus 0..1440 menit. | POST /academic/schedules |
| `ACADEMIC_TIME_RANGE_INVALID` | FR-EDU-05 | ends_at harus setelah starts_at. | PATCH /academic/timetable/entries/{id}; POST /academic/schedules; POST /academic/timetable/entries |
| `ACADEMIC_WEEKLY_HOURS_INVALID` | — | Jam per pekan harus 0 sampai {MAX_WEEKLY_HOURS}. | PUT /academic/timetable/groups/{id}/assignments |
| `ACADEMIC_WEEK_LABEL_INVALID` | FR-EDU-05 | week_label maksimal 60 karakter. | POST /academic/schedules |
| `TEACHER_CODE_INVALID` | — | Kode guru maksimal 8 karakter: huruf, angka, titik, atau tanda hubung. | PUT /academic/timetable/teachers/{id}/code |
| `TEACHER_CODE_TAKEN` | — | Kode {code} sudah dipakai {}. | PUT /academic/timetable/teachers/{id}/code |
| `TIMETABLE_GENERATE_FAILED` | — | Pengisian otomatis gagal diproses. Coba lagi. | POST /academic/timetable/generate |
| `TIMETABLE_HOURS_EMPTY` | — | Atur jam pelajaran dulu sebelum mengisi jadwal otomatis. | POST /academic/timetable/generate |
| `TIMETABLE_HOURS_INVALID` | — | — | PUT /academic/timetable/hours; PUT /academic/timetable/teachers/{id}/days |
| `TIMETABLE_HOURS_IN_USE` | — | Hari {name} masih punya jadwal, misalnya {} di {}. Pindahkan atau hapus dulu. | PUT /academic/timetable/hours |
| `TIMETABLE_ROOM_INVALID` | — | Nama ruang maksimal 60 karakter. | PATCH /academic/timetable/entries/{id}; POST /academic/timetable/entries |
| `TIMETABLE_SUBJECT_REPEATED` | — | Ada mapel yang diisi dua kali untuk kelas ini. Hapus salah satunya, atau beri label kelompok bila siswanya dibagi. | PUT /academic/timetable/groups/{id}/assignments |
| `TIMETABLE_VIEW_ONLY` | FR-EDU-05 | Peran Anda hanya dapat melihat jadwal. Perubahan dilakukan admin lembaga, kepala, atau tata usaha. | DELETE /academic/timetable/entries/{id}; PATCH /academic/timetable/entries/{id}; POST /academic/schedules; POST /academic/schedules/{id}/substitutions; POST /academic/timetable/clear; POST /academic/timetable/copy; POST /academic/timetable/entries; POST /academic/timetable/generate; PUT /academic/timetable/groups/{id}/assignments; PUT /academic/timetable/hours; PUT /academic/timetable/teachers/{id}/code; PUT /academic/timetable/teachers/{id}/days |

### A.8 Konfigurasi UI web generik

Judul: **Jadwal Pelajaran** — layar `/timetable/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `jadwal-pekanan` |  | `edu_schedules` | ya |
| `jadwal` |  | `edu_schedules` | ya |
| `jam-pelajaran` |  | `edu_time_slots` | ya |
| `pengganti` |  | `edu_schedule_substitutions` | ya |

<!-- AUTO:END -->
