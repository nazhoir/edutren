# Tugas Akhir & Wisuda — `thesis`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `thesis` |
| Nama tampil | Tugas Akhir & Wisuda |
| Tier / kategori | Plugin / Perguruan Tinggi |
| Prefix API | `/api/v1/higher_ed` |
| Crate | `mod-higher-ed` |
| Skema data | `m_academic` (milik modul induk `academic`) |
| Menu | Plugin › Perguruan Tinggi › Tugas Akhir & Wisuda |
| Prasyarat | `academic` |
| Status implementasi | Backend dan UI web generik tersedia. |

Modul ini adalah **facet**: tabel dan handler tetap di modul induk `academic` (skema `m_academic`), tetapi menu, izin pasang, dan langganan dipisah sebagai modul sendiri. Rute di bawah prefix induk ditolak `MODULE_NOT_ENABLED` bila facet ini tidak aktif, walaupun modul induk aktif (`edutren-shared/src/facets.rs`, `module_guard`, `authorize_table_module`). Migrasi `20261210000099_module_facets.sql` mengaktifkan facet otomatis untuk lembaga yang sudah memakai modul induk. Memasang modul induk ikut memasang facet-nya; menonaktifkan atau mencopot modul induk ikut menonaktifkan atau mencopot facet-nya.

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Mendampingi tugas akhir dari pengajuan judul sampai yudisium dan wisuda.

**Termasuk.** Tugas akhir dan tahapannya, yudisium, upacara wisuda.

**Tidak termasuk.** KRS dan nilai (`course_registration`), alumni (`alumni`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Tugas akhir | Judul, pembimbing, tahap. | Ada |
| F-02 | Yudisium | Kelulusan per mahasiswa. | Ada |
| F-03 | Wisuda | Acara wisuda. | Ada |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| pt_theses | `pt_theses` |  | `PROPOSAL`, `SEMINAR`, `DEFENSE`, `REVISION`, `GRADUATED` |
| pt_yudisium_graduations | `pt_yudisium_graduations` |  | — |
| pt_ceremonies | `pt_ceremonies` |  | `PLANNED`, `OPEN`, `DONE` |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/thesis/theses` (Tugas akhir) | daftar + form | `pt_theses` |
| H-02 | `/modules/thesis/yudisium` (Yudisium) | daftar + form | `pt_yudisium_graduations` |
| H-03 | `/modules/thesis/graduation-ceremonies` (Wisuda) | daftar + form | `pt_ceremonies` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_thesis | `POST /higher_ed/theses` | `student_id` (wajib), `study_program_id` (wajib), `title` (wajib), `advisor_employee_id` | `PT_TITLE_INVALID`, `PT_THESIS_DUPLICATE` | Ada (API) |
| FM-02 set_thesis_stage | `POST /higher_ed/theses/{id}/stage` | `status` (wajib) | `PT_THESIS_NOT_FOUND` | Ada (API) |
| FM-03 create_yudisium | `POST /higher_ed/yudisium` | `student_id` (wajib), `gpa` (wajib), `graduated_on` (wajib), `ijazah_no` | `PT_GPA_INVALID`, `PT_THESIS_REQUIRED`, `PT_THESIS_NOT_GRADUATED`, `PT_YUDISIUM_DUPLICATE` | Ada (API) |
| FM-04 create_ceremony | `POST /higher_ed/ceremonies` | `name` (wajib), `held_on` (wajib), `location`, `quota` | — | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list theses | `AcademicRead` | `GET /higher_ed/theses` | Ada (API) |
| A-02 | create thesis | `AcademicWrite` | `POST /higher_ed/theses` | Ada (API) |
| A-03 | set thesis stage | `AcademicWrite` | `POST /higher_ed/theses/{id}/stage` | Ada (API) |
| A-04 | list yudisium | `AcademicRead` | `GET /higher_ed/yudisium` | Ada (API) |
| A-05 | create yudisium | `AcademicWrite` | `POST /higher_ed/yudisium` | Ada (API) |
| A-06 | list ceremonies | `AcademicRead` | `GET /higher_ed/ceremonies` | Ada (API) |
| A-07 | create ceremony | `AcademicWrite` | `POST /higher_ed/ceremonies` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `pt_theses` | Ada | Ada | status/aksi | Belum (arsip lewat status) |
| `pt_yudisium_graduations` | Ada | Ada | — | Belum (arsip lewat status) |
| `pt_ceremonies` | Ada | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Tugas akhir: `PROPOSAL → SEMINAR → DEFENSE → REVISION → GRADUATED`.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Tahap berubah lewat aksi tahap. | `POST /higher_ed/theses/{id}/stage` | Ada |

## 12. Hak Akses

Izin yang dipakai: `AcademicRead`, `AcademicWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Lulusan dapat diteruskan ke `alumni`. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Jadwal sidang belum ada. | Sidang dijadwalkan di luar aplikasi. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `thesis` |
| Nama manifest | Tugas Akhir & Wisuda |
| Tier | Plugin |
| Kategori | Perguruan Tinggi (`HigherEducation`) |
| Crate | `mod-higher-ed` |
| Prefix API | `/api/v1/higher_ed` |
| Prasyarat (informasi, tidak ditegakkan) | `academic` |
| Peran terkait | — |
| UI web generik `/modules/thesis` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/education/screens/academic/KrsClasses.svelte`, `frontend/apps/web/src/lib/modules/education/screens/marks/ClassGrades.svelte` |
| Jumlah endpoint / tabel | 7 / 0 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/higher_ed/theses` | `list_theses` | staff | AcademicRead | KeysetQuery | halaman `ThesisRow` | — | — |
| POST | `/higher_ed/theses` | `create_thesis` | staff | AcademicWrite | CreateThesisRequest | `ThesisRow` | gateway | — |
| POST | `/higher_ed/theses/{id}/stage` | `set_thesis_stage` | staff | AcademicWrite | StatusRequest | `ThesisRow` | gateway | — |
| GET | `/higher_ed/yudisium` | `list_yudisium` | staff | AcademicRead | KeysetQuery | halaman `YudisiumRow` | — | — |
| POST | `/higher_ed/yudisium` | `create_yudisium` | staff | AcademicWrite | CreateYudisiumRequest | `YudisiumRow` | gateway | — |
| GET | `/higher_ed/ceremonies` | `list_ceremonies` | staff | AcademicRead | — | daftar `CeremonyRow` | — | — |
| POST | `/higher_ed/ceremonies` | `create_ceremony` | staff | AcademicWrite | CreateCeremonyRequest | `CeremonyRow` | gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /higher_ed/theses`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateThesisRequest`** — dipakai `POST /higher_ed/theses`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `study_program_id` | `Uuid` | ya | — |
| `title` | `String` | ya | — |
| `advisor_employee_id` | `Option<Uuid>` | tidak | — |

**`StatusRequest`** — dipakai `POST /higher_ed/theses/{id}/stage`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`CreateYudisiumRequest`** — dipakai `POST /higher_ed/yudisium`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `gpa` | `f64` | ya | — |
| `graduated_on` | `String` | ya | — |
| `ijazah_no` | `Option<String>` | tidak | — |
| `skpi` | `Option<Value>` | tidak | Diploma supplement (SKPI) parts, by name. |
| `ceremony_id` | `Option<Uuid>` | tidak | — |
| `predicate` | `Option<String>` | tidak | — |

**`CreateCeremonyRequest`** — dipakai `POST /higher_ed/ceremonies`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `held_on` | `NaiveDate` | ya | — |
| `location` | `Option<String>` | tidak | — |
| `quota` | `Option<i32>` | tidak | — |

### A.4 DTO response

- **`ThesisRow`**: `id`, `student_id`, `study_program_id`, `title`, `advisor_employee_id`?, `stage`, `decided_on`?, `created_at`
- **`YudisiumRow`**: `id`, `student_id`, `thesis_id`?, `gpa`, `graduated_on`, `ijazah_no`?, `skpi`, `created_at`, `ceremony_id`?, `predicate`?
- **`CeremonyRow`**: `id`, `name`, `held_on`, `location`?, `status`, `quota`?

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `PT_GPA_INVALID` | FR-EDU-01 | IPK harus 0-4. | POST /higher_ed/yudisium |
| `PT_SKPI_INVALID` | FR-EDU-01 | SKPI harus berisi bagian bernama. | POST /higher_ed/yudisium |
| `PT_THESIS_DUPLICATE` | FR-EDU-01 | Mahasiswa itu sudah punya tugas akhir. | POST /higher_ed/theses |
| `PT_THESIS_NOT_FOUND` | — | Tugas akhir tidak ditemukan pada ruang kerja ini. | POST /higher_ed/theses/{id}/stage |
| `PT_THESIS_NOT_GRADUATED` | FR-EDU-01 | Tugas akhir mahasiswa ini belum lulus. Pindahkan tahapnya ke Lulus, lalu ulangi yudisium. | POST /higher_ed/yudisium |
| `PT_THESIS_REQUIRED` | FR-EDU-01 | Yudisium memerlukan tugas akhir yang sudah lulus. | POST /higher_ed/yudisium |
| `PT_TITLE_INVALID` | FR-EDU-01 | Judul tugas akhir wajib diisi, maksimal 300 karakter. | POST /higher_ed/theses |
| `PT_YUDISIUM_DUPLICATE` | FR-EDU-01 | Mahasiswa itu sudah diyudisium. | POST /higher_ed/yudisium |

### A.8 Konfigurasi UI web generik

Judul: **Tugas Akhir & Wisuda** — layar `/thesis/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `tugas-akhir` |  | `pt_theses` | ya |
| `yudisium` |  | `pt_yudisium_graduations` | ya |
| `wisuda` |  | `pt_ceremonies` | ya |

<!-- AUTO:END -->
