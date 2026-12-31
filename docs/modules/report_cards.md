# Rapor — `report_cards`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `report_cards` |
| Nama tampil | Rapor |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/academic`, `/api/v1/portal/academic` (portal) |
| Crate | `mod-academic` |
| Skema data | `m_academic` (milik modul induk `academic`) |
| Menu | Plugin › Pendidikan › Rapor |
| Prasyarat | `academic` |
| Status implementasi | Backend dan UI web generik tersedia. |

Modul ini adalah **facet**: tabel dan handler tetap di modul induk `academic` (skema `m_academic`), tetapi menu, izin pasang, dan langganan dipisah sebagai modul sendiri. Rute di bawah prefix induk ditolak `MODULE_NOT_ENABLED` bila facet ini tidak aktif, walaupun modul induk aktif (`edutren-shared/src/facets.rs`, `module_guard`, `authorize_table_module`). Migrasi `20261210000099_module_facets.sql` mengaktifkan facet otomatis untuk lembaga yang sudah memakai modul induk. Memasang modul induk ikut memasang facet-nya; menonaktifkan atau mencopot modul induk ikut menonaktifkan atau mencopot facet-nya.

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Menerbitkan rapor dari satu data nilai untuk format Kurikulum Merdeka, madrasah, dan diniyah.

**Termasuk.** Periode rapor, kartu rapor, templat, kokurikuler, nilai ekskul, dispensasi, unduh PDF, rapor di portal.

**Tidak termasuk.** Input nilai harian (`academic`), CBT (`cbt`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Periode rapor | Buat, ubah, hapus periode, unduh PDF. | Ada |
| F-02 | Kartu rapor | Rapor per siswa per periode. | Ada |
| F-03 | Dispensasi | Pengecualian syarat rapor per siswa. | Ada |
| F-04 | Rapor di portal | Siswa/wali melihat dan mencetak rapor terbit. | Ada |
| F-05 | Kokurikuler | Capaian per siswa, tema, dan dimensi; diisi koordinator kokurikuler rombel (dipilih di Akademik > Rombel), satu per satu atau sekelas (**Isi kokurikuler**). Admin hanya melihat (K-107). | Ada |
| F-06 | Nilai ekstrakurikuler | Satu nilai per siswa, kegiatan, dan semester; diisi pembina untuk peserta ekskulnya, satu per satu atau sekaligus (**Isi nilai ekskul**), juga dari layar Ekstrakurikuler (K-107). | Ada |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| rpt_cards | `rpt_cards` |  | `DRAFT`, `PUBLISHED` |
| rpt_cocurricular | `rpt_cocurricular` |  | — |
| rpt_dispensations | `rpt_dispensations` |  | — |
| rpt_extracurricular_grades | `rpt_extracurricular_grades` |  | — |
| rpt_report_periods | `rpt_report_periods` |  | `DRAFT`, `ACTIVE`, `COMPLETED` |
| rpt_templates | `rpt_templates` |  | — |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/report_cards/report-cards` (Rapor) | daftar (baca saja) | `rpt_cards` |
| H-02 | `/modules/report_cards/report-periods` (Periode rapor) | daftar + form | `rpt_report_periods` |
| H-03 | `/modules/report_cards/report-templates` (Templat rapor) | daftar + form | `rpt_templates` |
| H-04 | `/modules/report_cards/cocurricular` (Kokurikuler) | daftar + form | `rpt_cocurricular` |
| H-05 | `/modules/report_cards/extracurricular-grades` (Nilai ekstrakurikuler) | daftar + form | `rpt_extracurricular_grades` |
| H-06 | `/modules/report_cards/dispensations` (Dispensasi rapor) | daftar + form | `rpt_dispensations` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_report_card | `POST /academic/report-cards` | `period_id` (wajib), `student_id` (wajib), `template_id` (wajib), `payload` | `ACADEMIC_PAYLOAD_INVALID`, `ACADEMIC_REFERENCE_NOT_FOUND`, `ACADEMIC_CARD_DUPLICATE` | Ada (API) |
| FM-02 grant_dispensation | `POST /academic/report-cards/{id}/dispensations` | `reason` (wajib), `valid_until` | `ACADEMIC_DISPENSATION_REASON_INVALID`, `ACADEMIC_CARD_NOT_FOUND`, `ACADEMIC_DISPENSATION_DUPLICATE`, `ACADEMIC_DATE_INVALID` | Ada (API) |
| FM-03 create_report_period | `POST /academic/report-periods` | `name` (wajib), `report_type` (wajib), `period_id` (wajib), `semester` (wajib), `study_group_id`, `fill_starts_on` (wajib), `fill_ends_on` (wajib), `note` | `ACADEMIC_REPORT_RANGE_INVALID`, `ACADEMIC_REFERENCE_NOT_FOUND`, `ACADEMIC_REPORT_DUPLICATE`, `ACADEMIC_REPORT_PERIOD_NOT_FOUND`, `ACADEMIC_REPORT_NAME_INVALID`, `ACADEMIC_DATE_INVALID` | Ada (API) |
| FM-04 update_report_period | `PATCH /academic/report-periods/{id}` | `name`, `report_type`, `period_id`, `semester`, `study_group_id`, `fill_starts_on`, `fill_ends_on`, `status`, `note` | `ACADEMIC_REPORT_PERIOD_NOT_FOUND`, `ACADEMIC_REPORT_RANGE_INVALID`, `ACADEMIC_REFERENCE_NOT_FOUND`, `ACADEMIC_REPORT_DUPLICATE`, `ACADEMIC_REPORT_NOTE_INVALID`, `ACADEMIC_REPORT_NAME_INVALID`, `ACADEMIC_DATE_INVALID` | Ada (API) |
| FM-05 kokurikuler | `POST /academic/cocurricular`, `PATCH /academic/cocurricular/{id}` | `student_id` (wajib), `period_id` (wajib), `theme` (wajib), `dimension` (wajib), `level` (wajib: `BB`, `MB`, `BSH`, `SB`), `note` | `STUDENT_NOT_FOUND`, `REFERENCE_NOT_FOUND`, `DUPLICATE_VALUE`, `VALUE_REQUIRED` | Ada |
| FM-06 kokurikuler sekelas | `POST /academic/cocurricular/sheet` | `study_group_id`, `theme`, `dimension`, `marks[]` (`student_id`, `mark`, `note`) | `SHEET_SIZE_INVALID`, `SHEET_STUDENT_UNKNOWN`, `SHEET_STUDENT_TWICE`, `VALUE_UNKNOWN` | Ada |
| FM-07 nilai ekskul | `POST /academic/extracurricular-grades`, `PATCH /academic/extracurricular-grades/{id}` | `student_id` (wajib), `period_id` (wajib), `extracurricular_id` (wajib), `predicate` (wajib), `note` | seperti FM-05 | Ada |
| FM-08 nilai ekskul per peserta | `POST /academic/extracurricular-grades/sheet` | `period_id`, `extracurricular_id`, `marks[]` | seperti FM-06 | Ada |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list report cards | `AcademicRead` | `GET /academic/report-cards` | Ada (API) |
| A-02 | create report card | `AcademicWrite` | `POST /academic/report-cards` | Ada (API) |
| A-03 | grant dispensation | `AcademicWrite` | `POST /academic/report-cards/{id}/dispensations` | Ada (API) |
| A-03a | Cetak rapor (panel di detail rapor; nilai berbobot per mapel, kokurikuler, ekstrakurikuler, wali kelas; kop dan kertas dari Kop & cetak, jenis Rapor) | `AcademicRead` | `GET /academic/report-cards/{id}/print` | Ada |
| A-03b | **Terbitkan per kelas** | `AcademicRead` / `AcademicWrite` | `GET /academic/report-cards/class`, `POST /academic/report-cards/publish` | Ada |
| A-03c | **Terbitkan**, **Tarik kembali** | `AcademicWrite` | `POST /academic/report-cards/{id}/status` | Ada |
| A-03d | **Cetak rapor** di portal | terautentikasi (portal, data milik sendiri) | `GET /portal/academic/report-cards/{id}/print` | Ada |
| A-04 | list report periods | `AcademicRead` | `GET /academic/report-periods` | Ada (API) |
| A-05 | create report period | `AcademicWrite` | `POST /academic/report-periods` | Ada (API) |
| A-06 | get report period | `AcademicRead` | `GET /academic/report-periods/{id}` | Ada (API) |
| A-07 | update report period | `AcademicWrite` | `PATCH /academic/report-periods/{id}` | Ada (API) |
| A-08 | delete report period | `AcademicWrite` | `DELETE /academic/report-periods/{id}` | Ada (API) |
| A-09 | report period pdf | `AcademicRead` | `GET /academic/report-periods/{id}/pdf` | Ada (API) |
| A-10 | portal report cards | terautentikasi (portal, data milik sendiri) | `GET /portal/academic/report-cards` | Ada (API) |
| A-11 | Kokurikuler: daftar, detail, tema yang pernah dipakai | `TeachingRead` | `GET /academic/cocurricular`, `GET /academic/cocurricular/{id}`, `GET /academic/cocurricular/themes` | Ada |
| A-12 | Kokurikuler: tambah, ubah, hapus | `TeachingWrite` | `POST /academic/cocurricular`, `PATCH /academic/cocurricular/{id}`, `DELETE /academic/cocurricular/{id}` | Ada |
| A-13 | Kokurikuler: **Isi kokurikuler** | `TeachingRead` / `TeachingWrite` | `GET /academic/cocurricular/sheet`, `POST /academic/cocurricular/sheet` | Ada |
| A-13a | Kokurikuler: rombel yang saya koordinatori | `TeachingRead` | `GET /academic/cocurricular/classes` | Ada |
| A-14 | Nilai ekskul: daftar, detail | `TeachingRead` | `GET /academic/extracurricular-grades`, `GET /academic/extracurricular-grades/{id}` | Ada |
| A-15 | Nilai ekskul: tambah, ubah, hapus | `TeachingWrite` | `POST /academic/extracurricular-grades`, `PATCH /academic/extracurricular-grades/{id}`, `DELETE /academic/extracurricular-grades/{id}` | Ada |
| A-16 | Nilai ekskul: **Isi nilai ekskul** | `TeachingRead` / `TeachingWrite` | `GET /academic/extracurricular-grades/sheet`, `POST /academic/extracurricular-grades/sheet` | Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Terbitkan rapor satu rombel | Siswa bernilai langsung terpilih; rapor yang belum ada dibuat, yang sudah terbit tidak berubah. | Ada |
| B-02 | Kokurikuler dan nilai ekskul sekelas | Semua siswa rombel (kokurikuler) atau peserta (ekskul) di satu layar. Hanya baris yang berubah yang dikirim; baris yang dikosongkan dihapus. Satu simpan, satu transaksi. | Ada |

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `rpt_cards` | Ada | Ada | — | Belum (arsip lewat status) |
| `rpt_cocurricular` | Ada | Ada | Ada | hapus Ada |
| `rpt_dispensations` | — | Ada | status/aksi | Belum (arsip lewat status) |
| `rpt_extracurricular_grades` | Ada | Ada | Ada | hapus Ada |
| `rpt_report_periods` | Ada | Ada | status/aksi | Belum (arsip lewat status) |
| `rpt_templates` | — | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Periode rapor: `DRAFT → ACTIVE → COMPLETED`. Kartu rapor: `DRAFT ⇄ PUBLISHED` (ditarik kembali untuk dikoreksi).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Rapor hanya terlihat di portal setelah terbit. | `portal_report_cards` memfilter `status = 'PUBLISHED'` (diperbaiki di PR 63 modul; sebelumnya draf ikut tampil) | Ada |
| R-02 | Satu capaian per siswa, semester, tema, dan dimensi; satu nilai per siswa, semester, dan kegiatan. | indeks unik (migrasi `…139_staff_records_once`), `DUPLICATE_VALUE` | Ada |
| R-04 | Kokurikuler hanya diisi koordinator rombel; nilai ekskul hanya diisi pembinanya, untuk peserta. | `COCURRICULAR_COORDINATOR_MISSING`, `NOT_COCURRICULAR_COORDINATOR`, `NOT_EXTRACURRICULAR_COACH`, `EXTRACURRICULAR_NOT_MEMBER` | Ada |
| R-03 | Semester pada lembar kelas mengikuti semester rombel. | dibaca server dari rombel | Ada |

## 12. Hak Akses

Izin yang dipakai: `AcademicRead`, `AcademicWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.
 Rute portal hanya mengembalikan data milik pengguna atau anak walinya.

## 13. Integrasi, Audit, dan Notifikasi

Mengambil nilai dari `academic`. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Format RDM madrasah belum dibedakan. | Madrasah memakai format umum. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `report_cards` |
| Nama manifest | Rapor |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-academic` |
| Prefix API | `/api/v1/academic` |
| Prasyarat (informasi, tidak ditegakkan) | `academic` |
| Peran terkait | — |
| UI web generik `/modules/report_cards` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/app/data/DynamicModuleView.svelte`, `frontend/apps/web/src/lib/modules/education/report-cards/ReportCardPanel.svelte`, `frontend/apps/web/src/lib/modules/education/screens/SubjectCatalog.svelte`, `frontend/apps/web/src/lib/modules/education/screens/academic/ClassMembers.svelte`, `frontend/apps/web/src/lib/modules/education/screens/marks/CocurricularSheet.svelte`, `frontend/apps/web/src/lib/modules/education/screens/marks/ExtracurricularSheet.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/BellTimes.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/EntryDialog.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/GroupRoster.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/TeachingHours.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/TimetableScreen.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/WeekBoard.svelte`, `frontend/apps/web/src/routes/reports/+page.svelte` |
| Jumlah endpoint / tabel | 31 / 0 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/academic/report-cards` | `list_report_cards` | staff | AcademicRead | CardFilter | halaman `ReportCardRow` | — | — |
| POST | `/academic/report-cards` | `create_report_card` | staff | AcademicWrite | CreateReportCardRequest | `ReportCardRow` | gateway | — |
| POST | `/academic/report-cards/{id}/dispensations` | `grant_dispensation` | staff | AcademicWrite | DispensationRequest | `Value` | gateway | — |
| GET | `/academic/report-cards/{id}/print` | `report_card_print` | staff | AcademicRead | path:Uuid | `Value` | — | — |
| GET | `/academic/report-periods` | `list_report_periods` | staff | AcademicRead | ReportPeriodFilter | halaman `ReportPeriodRow` | — | — |
| POST | `/academic/report-periods` | `create_report_period` | staff | AcademicWrite | CreateReportPeriodRequest | `ReportPeriodRow` | gateway | — |
| GET | `/academic/report-periods/{id}` | `get_report_period` | staff | AcademicRead | path:Uuid | `ReportPeriodRow` | — | — |
| PATCH | `/academic/report-periods/{id}` | `update_report_period` | staff | AcademicWrite | UpdateReportPeriodRequest | `ReportPeriodRow` | gateway | — |
| DELETE | `/academic/report-periods/{id}` | `delete_report_period` | staff | AcademicWrite | path:Uuid | `Value` | gateway | — |
| GET | `/academic/report-periods/{id}/pdf` | `report_period_pdf` | staff | AcademicRead | path:Uuid | Response | — | — |
| GET | `/academic/cocurricular` | `list_cocurriculars` | staff | TeachingRead | ListQuery | halaman `Value` | — | — |
| POST | `/academic/cocurricular` | `create_cocurricular` | staff | TeachingWrite | CocurricularRequest | `Value` | gateway | — |
| GET | `/academic/cocurricular/{id}` | `show_cocurricular` | staff | TeachingRead | path:Uuid | `Value` | — | — |
| PATCH | `/academic/cocurricular/{id}` | `update_cocurricular` | staff | TeachingWrite | CocurricularRequest | `Value` | gateway | — |
| DELETE | `/academic/cocurricular/{id}` | `delete_cocurricular` | staff | TeachingWrite | path:Uuid | `Value` | gateway | — |
| GET | `/academic/cocurricular/classes` | `list_coordinated_classes` | staff | TeachingRead | — | daftar `CoordinatedClass` | — | — |
| GET | `/academic/cocurricular/themes` | `list_cocurricular_themes` | staff | TeachingRead | — | daftar `String` | — | — |
| GET | `/academic/cocurricular/sheet` | `show_cocurricular_sheet` | staff | TeachingRead | CocurricularSheetQuery | `Sheet` | — | — |
| POST | `/academic/cocurricular/sheet` | `save_cocurricular_sheet` | staff | TeachingWrite | CocurricularSheetRequest | `Sheet` | domain + gateway | — |
| GET | `/academic/extracurricular-grades` | `list_extracurricular_grades` | staff | TeachingRead | ListQuery | halaman `Value` | — | — |
| POST | `/academic/extracurricular-grades` | `create_extracurricular_grade` | staff | TeachingWrite | ExtracurricularGradeRequest | `Value` | gateway | — |
| GET | `/academic/extracurricular-grades/{id}` | `show_extracurricular_grade` | staff | TeachingRead | path:Uuid | `Value` | — | — |
| PATCH | `/academic/extracurricular-grades/{id}` | `update_extracurricular_grade` | staff | TeachingWrite | ExtracurricularGradeRequest | `Value` | gateway | — |
| DELETE | `/academic/extracurricular-grades/{id}` | `delete_extracurricular_grade` | staff | TeachingWrite | path:Uuid | `Value` | gateway | — |
| GET | `/academic/extracurricular-grades/sheet` | `show_extracurricular_sheet` | staff | TeachingRead | ExtracurricularSheetQuery | `Sheet` | — | — |
| POST | `/academic/extracurricular-grades/sheet` | `save_extracurricular_sheet` | staff | TeachingWrite | ExtracurricularSheetRequest | `Sheet` | domain + gateway | — |
| GET | `/academic/report-cards/class` | `show_class_cards` | staff | AcademicRead | ClassCardsQuery | `ClassCards` | — | — |
| POST | `/academic/report-cards/publish` | `publish_class_cards` | staff | AcademicWrite | PublishCardsRequest | `Value` | gateway | — |
| POST | `/academic/report-cards/{id}/status` | `set_card_status` | staff | AcademicWrite | CardStatusRequest | `ReportCardRow` | gateway | — |
| GET | `/portal/academic/report-cards` | `portal_report_cards` | portal | terautentikasi (tanpa izin khusus) | — | daftar `Value` | — | — |
| GET | `/portal/academic/report-cards/{id}/print` | `portal_report_card_print` | portal | terautentikasi (tanpa izin khusus) | path:Uuid | `Value` | — | — |

### A.3 DTO request

**`CardFilter`** — dipakai `GET /academic/report-cards`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `period_id` | `Option<Uuid>` | tidak | — |
| `student_id` | `Option<Uuid>` | tidak | — |

**`CreateReportCardRequest`** — dipakai `POST /academic/report-cards`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `period_id` | `Uuid` | ya | — |
| `student_id` | `Uuid` | ya | — |
| `template_id` | `Uuid` | ya | — |
| `payload` | `Option<Value>` | tidak | — |

**`DispensationRequest`** — dipakai `POST /academic/report-cards/{id}/dispensations`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `reason` | `String` | ya | — |
| `valid_until` | `Option<String>` | tidak | — |

**`ReportPeriodFilter`** — dipakai `GET /academic/report-periods`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `period_id` | `Option<Uuid>` | tidak | — |
| `study_group_id` | `Option<Uuid>` | tidak | — |
| `semester` | `Option<String>` | tidak | — |
| `report_type` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `q` | `Option<String>` | tidak | — |

**`CreateReportPeriodRequest`** — dipakai `POST /academic/report-periods`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `report_type` | `String` | ya | — |
| `period_id` | `Uuid` | ya | — |
| `semester` | `String` | ya | — |
| `study_group_id` | `Option<Uuid>` | tidak | — |
| `fill_starts_on` | `String` | ya | — |
| `fill_ends_on` | `String` | ya | — |
| `note` | `Option<String>` | tidak | — |

**`UpdateReportPeriodRequest`** — dipakai `PATCH /academic/report-periods/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `Option<String>` | tidak | — |
| `report_type` | `Option<String>` | tidak | — |
| `period_id` | `Option<Uuid>` | tidak | — |
| `semester` | `Option<String>` | tidak | — |
| `study_group_id` | `Option<Uuid>` | tidak | — |
| `fill_starts_on` | `Option<String>` | tidak | — |
| `fill_ends_on` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `note` | `Option<String>` | tidak | — |

**`ListQuery`** — dipakai `GET /academic/cocurricular`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `q` | `Option<String>` | tidak | — |
| `sort` | `Option<String>` | tidak | — |
| `dir` | `Option<String>` | tidak | — |
| `archived` | `Option<bool>` | tidak | — |
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CocurricularRequest`** — dipakai `POST /academic/cocurricular`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `period_id` | `Uuid` | ya | — |
| `theme` | `String` | ya | — |
| `dimension` | `String` | ya | — |
| `level` | `String` | ya | — |
| `note` | `Option<String>` | tidak | — |

**`CocurricularSheetQuery`** — dipakai `GET /academic/cocurricular/sheet`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

**`CocurricularSheetRequest`** — dipakai `POST /academic/cocurricular/sheet`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `study_group_id` | `Uuid` | ya | — |
| `theme` | `String` | ya | — |
| `dimension` | `String` | ya | — |
| `marks` | `Vec<Mark>` | ya | — |

**`ExtracurricularGradeRequest`** — dipakai `POST /academic/extracurricular-grades`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `period_id` | `Uuid` | ya | — |
| `extracurricular_id` | `Uuid` | ya | — |
| `predicate` | `String` | ya | — |
| `note` | `Option<String>` | tidak | — |

**`ExtracurricularSheetQuery`** — dipakai `GET /academic/extracurricular-grades/sheet`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

**`ExtracurricularSheetRequest`** — dipakai `POST /academic/extracurricular-grades/sheet`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `extracurricular_id` | `Uuid` | ya | — |
| `period_id` | `Option<Uuid>` | tidak | — |
| `marks` | `Vec<Mark>` | ya | — |

**`ClassCardsQuery`** — dipakai `GET /academic/report-cards/class`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `study_group_id` | `Uuid` | ya | — |

**`PublishCardsRequest`** — dipakai `POST /academic/report-cards/publish`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `study_group_id` | `Uuid` | ya | — |
| `student_ids` | `Vec<Uuid>` | ya | — |
| `principal_name` | `Option<String>` | tidak | Head of the institution, printed under the signature line. |

**`CardStatusRequest`** — dipakai `POST /academic/report-cards/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

### A.4 DTO response

- **`ReportCardRow`**: `id`, `period_id`, `student_id`, `template_id`, `payload`, `status`, `published_at`?, `created_at`
- **`ReportPeriodRow`**: `id`, `name`, `report_type`, `period_id`, `period_name`, `semester`, `study_group_id`?, `study_group_name`?, `fill_starts_on`, `fill_ends_on`, `status`, `note`?, `created_at`, `updated_at`
- **`CoordinatedClass`**: `id`, `name`, `period_name`, `current_period`
- **`ClassCards`**: `class_name`, `principal_name`?, `students`

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ACADEMIC_CARD_DUPLICATE` | FR-EDU-06 | Rapor siswa untuk periode dan template itu sudah ada. | POST /academic/report-cards |
| `ACADEMIC_CARD_NOT_FOUND` | — | Rapor tidak ditemukan pada ruang kerja ini. | GET /academic/report-cards/{id}/print; GET /portal/academic/report-cards/{id}/print; POST /academic/report-cards/{id}/dispensations; POST /academic/report-cards/{id}/status |
| `ACADEMIC_DATE_INVALID` | FR-EDU-04 | {field} harus berformat YYYY-MM-DD. | PATCH /academic/report-periods/{id}; POST /academic/report-cards/{id}/dispensations; POST /academic/report-periods |
| `ACADEMIC_DISPENSATION_DUPLICATE` | FR-EDU-06 | Dispensasi untuk rapor ini sudah ada. | POST /academic/report-cards/{id}/dispensations |
| `ACADEMIC_DISPENSATION_REASON_INVALID` | FR-EDU-06 | Alasan dispensasi wajib diisi, maksimal 200 karakter. | POST /academic/report-cards/{id}/dispensations |
| `ACADEMIC_GROUP_NOT_FOUND` | — | Rombel tidak ditemukan. | POST /academic/cocurricular/sheet |
| `ACADEMIC_PAYLOAD_INVALID` | FR-EDU-06 | payload harus berupa objek JSON. | POST /academic/report-cards |
| `ACADEMIC_REFERENCE_NOT_FOUND` | — | {field} tidak ditemukan pada ruang kerja ini. | PATCH /academic/report-periods/{id}; POST /academic/report-cards; POST /academic/report-periods |
| `ACADEMIC_REPORT_DUPLICATE` | FR-EDU-06 | Nama rapor sudah ada pada ruang kerja ini. | PATCH /academic/report-periods/{id}; POST /academic/report-periods |
| `ACADEMIC_REPORT_NAME_INVALID` | FR-EDU-06 | Nama rapor wajib diisi, maksimal 120 karakter. | PATCH /academic/report-periods/{id}; POST /academic/report-periods |
| `ACADEMIC_REPORT_NOTE_INVALID` | FR-EDU-06 | Keterangan maksimal 500 karakter. | PATCH /academic/report-periods/{id} |
| `ACADEMIC_REPORT_PERIOD_NOT_FOUND` | — | Rapor tidak ditemukan pada ruang kerja ini. | DELETE /academic/report-periods/{id}; GET /academic/report-periods/{id}; GET /academic/report-periods/{id}/pdf; PATCH /academic/report-periods/{id}; POST /academic/report-periods |
| `ACADEMIC_REPORT_RANGE_INVALID` | FR-EDU-06 | Tanggal penutupan tidak boleh sebelum tanggal mulai pengisian. | PATCH /academic/report-periods/{id}; POST /academic/report-periods |
| `COCURRICULAR_CLASS_MISSING` | — | Siswa ini belum masuk rombel pada semester tersebut. | DELETE /academic/cocurricular/{id}; PATCH /academic/cocurricular/{id}; POST /academic/cocurricular |
| `COCURRICULAR_COORDINATOR_MISSING` | FR-EDU-09 | Rombel {class_name} belum punya koordinator kokurikuler. Pilih koordinatornya di Akademik > Rombel. | DELETE /academic/cocurricular/{id}; PATCH /academic/cocurricular/{id}; POST /academic/cocurricular; POST /academic/cocurricular/sheet |
| `NOT_COCURRICULAR_COORDINATOR` | FR-EDU-09 | Nilai kokurikuler rombel {class_name} hanya diisi oleh koordinatornya. | DELETE /academic/cocurricular/{id}; PATCH /academic/cocurricular/{id}; POST /academic/cocurricular; POST /academic/cocurricular/sheet |
| `REPORT_STUDENTS_REQUIRED` | — | Pilih minimal satu siswa. | POST /academic/report-cards/publish |
| `REPORT_STUDENT_NOT_IN_CLASS` | — | Ada siswa yang bukan anggota rombel ini. Muat ulang daftarnya. | POST /academic/report-cards/publish |
| `SUBJECT_FIELD_TOO_LONG` | — | {label} paling banyak {max} karakter. | POST /academic/report-cards/publish |

### A.8 Konfigurasi UI web generik

Judul: **Rapor** — layar `/report_cards/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `rapor` |  | `rpt_cards` | ya |
| `periode-rapor` |  | `rpt_report_periods` | ya |
| `templat-rapor` |  | `rpt_templates` | ya |
| `kokurikuler` |  | `rpt_cocurricular` | ya |
| `nilai-ekskul` |  | `rpt_extracurricular_grades` | ya |
| `dispensasi` |  | `rpt_dispensations` | ya |

<!-- AUTO:END -->
