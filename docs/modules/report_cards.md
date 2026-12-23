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
| F-04 | Rapor di portal | Siswa/wali melihat rapor terbit. | Ada |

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

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list report cards | `AcademicRead` | `GET /academic/report-cards` | Ada (API) |
| A-02 | create report card | `AcademicWrite` | `POST /academic/report-cards` | Ada (API) |
| A-03 | grant dispensation | `AcademicWrite` | `POST /academic/report-cards/{id}/dispensations` | Ada (API) |
| A-03a | Cetak rapor (panel di detail rapor; nilai berbobot per mapel, kokurikuler, ekstrakurikuler, wali kelas; kop dan kertas dari Kop & cetak, jenis Rapor) | `AcademicRead` | `GET /academic/report-cards/{id}/print` | Ada |
| A-04 | list report periods | `AcademicRead` | `GET /academic/report-periods` | Ada (API) |
| A-05 | create report period | `AcademicWrite` | `POST /academic/report-periods` | Ada (API) |
| A-06 | get report period | `AcademicRead` | `GET /academic/report-periods/{id}` | Ada (API) |
| A-07 | update report period | `AcademicWrite` | `PATCH /academic/report-periods/{id}` | Ada (API) |
| A-08 | delete report period | `AcademicWrite` | `DELETE /academic/report-periods/{id}` | Ada (API) |
| A-09 | report period pdf | `AcademicRead` | `GET /academic/report-periods/{id}/pdf` | Ada (API) |
| A-10 | portal report cards | terautentikasi (portal, data milik sendiri) | `GET /portal/academic/report-cards` | Ada (API) |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Terbitkan rapor satu rombel | Terbitkan semua rapor rombel sekaligus. | Sebagian (PDF per periode) |

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `rpt_cards` | Ada | Ada | — | Belum (arsip lewat status) |
| `rpt_cocurricular` | — | Ada | — | Belum (arsip lewat status) |
| `rpt_dispensations` | — | Ada | status/aksi | Belum (arsip lewat status) |
| `rpt_extracurricular_grades` | — | Ada | — | Belum (arsip lewat status) |
| `rpt_report_periods` | Ada | Ada | status/aksi | Belum (arsip lewat status) |
| `rpt_templates` | — | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Periode rapor: `DRAFT → ACTIVE → COMPLETED`. Kartu rapor: `DRAFT → PUBLISHED`.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Rapor hanya terlihat di portal setelah terbit. | `portal_report_cards` memfilter `status = 'PUBLISHED'` (diperbaiki di PR 63 modul; sebelumnya draf ikut tampil) | Ada |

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

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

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
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/app/DynamicModuleView.svelte`, `frontend/apps/web/src/lib/app/screens/SubjectCatalog.svelte`, `frontend/apps/web/src/lib/report-cards/ReportCardPanel.svelte`, `frontend/apps/web/src/routes/reports/+page.svelte` |
| Jumlah endpoint / tabel | 11 / 0 |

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
| GET | `/portal/academic/report-cards` | `portal_report_cards` | portal | terautentikasi (tanpa izin khusus) | — | daftar `Value` | — | — |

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

### A.4 DTO response

- **`ReportCardRow`**: `id`, `period_id`, `student_id`, `template_id`, `payload`, `status`, `published_at`?, `created_at`
- **`ReportPeriodRow`**: `id`, `name`, `report_type`, `period_id`, `period_name`, `semester`, `study_group_id`?, `study_group_name`?, `fill_starts_on`, `fill_ends_on`, `status`, `note`?, `created_at`, `updated_at`

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ACADEMIC_CARD_DUPLICATE` | FR-EDU-06 | Rapor siswa untuk periode dan template itu sudah ada. | POST /academic/report-cards |
| `ACADEMIC_CARD_NOT_FOUND` | — | Rapor tidak ditemukan pada ruang kerja ini. | GET /academic/report-cards/{id}/print; POST /academic/report-cards/{id}/dispensations |
| `ACADEMIC_DATE_INVALID` | FR-EDU-04 | {field} harus berformat YYYY-MM-DD. | PATCH /academic/report-periods/{id}; POST /academic/report-cards/{id}/dispensations; POST /academic/report-periods |
| `ACADEMIC_DISPENSATION_DUPLICATE` | FR-EDU-06 | Dispensasi untuk rapor ini sudah ada. | POST /academic/report-cards/{id}/dispensations |
| `ACADEMIC_DISPENSATION_REASON_INVALID` | FR-EDU-06 | Alasan dispensasi wajib diisi, maksimal 200 karakter. | POST /academic/report-cards/{id}/dispensations |
| `ACADEMIC_PAYLOAD_INVALID` | FR-EDU-06 | payload harus berupa objek JSON. | POST /academic/report-cards |
| `ACADEMIC_REFERENCE_NOT_FOUND` | — | {field} tidak ditemukan pada ruang kerja ini. | PATCH /academic/report-periods/{id}; POST /academic/report-cards; POST /academic/report-periods |
| `ACADEMIC_REPORT_DUPLICATE` | FR-EDU-06 | Nama rapor sudah ada pada ruang kerja ini. | PATCH /academic/report-periods/{id}; POST /academic/report-periods |
| `ACADEMIC_REPORT_NAME_INVALID` | FR-EDU-06 | Nama rapor wajib diisi, maksimal 120 karakter. | PATCH /academic/report-periods/{id}; POST /academic/report-periods |
| `ACADEMIC_REPORT_NOTE_INVALID` | FR-EDU-06 | Keterangan maksimal 500 karakter. | PATCH /academic/report-periods/{id} |
| `ACADEMIC_REPORT_PERIOD_NOT_FOUND` | — | Rapor tidak ditemukan pada ruang kerja ini. | DELETE /academic/report-periods/{id}; GET /academic/report-periods/{id}; GET /academic/report-periods/{id}/pdf; PATCH /academic/report-periods/{id}; POST /academic/report-periods |
| `ACADEMIC_REPORT_RANGE_INVALID` | FR-EDU-06 | Tanggal penutupan tidak boleh sebelum tanggal mulai pengisian. | PATCH /academic/report-periods/{id}; POST /academic/report-periods |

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
