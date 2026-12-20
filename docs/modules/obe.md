# Kurikulum OBE — `obe`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `obe` |
| Nama tampil | Kurikulum OBE |
| Tier / kategori | Plugin / Perguruan Tinggi |
| Prefix API | `/api/v1/obe` |
| Crate | `mod-services` |
| Skema data | `m_obe` |
| Menu | Plugin › Perguruan Tinggi › Kurikulum OBE |
| Prasyarat | `academic` |
| Status implementasi | Backend dan UI web generik tersedia. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Memetakan capaian pembelajaran lulusan (CPL) ke mata kuliah dan mengukur ketercapaiannya.

**Termasuk.** Daftar CPL per program studi, pemetaan CPL ke mata kuliah dengan bobot, nilai ketercapaian, rekap.

**Tidak termasuk.** Perkuliahan dan KRS (`course_registration`), penjaminan mutu (`spmi`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | CPL | Kode unik per prodi, ranah sikap/pengetahuan/keterampilan. | Ada |
| F-02 | Pemetaan | Bobot kontribusi mata kuliah ke CPL, total ≤ 100%. | Ada |
| F-03 | Ketercapaian | Skor 0–100 per CPL per periode (upsert). | Ada |
| F-04 | Rekap | Rata-rata ketercapaian per CPL. | Ada |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Ketercapaian CPL per periode | `obe_attainments` | Ketercapaian CPL per periode | — |
| Pemetaan CPL ke mata kuliah dengan bobot | `obe_course_maps` | Pemetaan CPL ke mata kuliah dengan bobot | — |
| Capaian Pembelajaran Lulusan (CPL) | `obe_outcomes` | Capaian Pembelajaran Lulusan (CPL) | — |

Relasi: `obe_attainments.outcome_id` → `obe_outcomes`; `obe_course_maps.outcome_id` → `obe_outcomes`. Rujukan ke modul lain memakai kolom rujukan tanpa FK lintas modul.

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/obe/learning-outcomes` (CPL) | daftar + form | `obe_outcomes` |
| H-02 | `/modules/obe/mappings` (Pemetaan mata kuliah) | daftar + form | `obe_course_maps` |
| H-03 | `/modules/obe/attainments` (Ketercapaian) | daftar + form | `obe_attainments` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_obe_outcome | `POST /obe/outcomes` | `program_code` (wajib), `code` (wajib), `description` (wajib), `domain`, `target_percent` | `INVALID_DOMAIN`, `OUTCOME_EXISTS`, `ROW_NOT_FOUND` | Ada (API) |
| FM-02 map_obe_course | `POST /obe/course-maps` | `outcome_id` (wajib), `course_code` (wajib), `contribution_percent` (wajib) | `INVALID_CONTRIBUTION`, `CONTRIBUTION_OVER_100`, `ROW_NOT_FOUND` | Ada (API) |
| FM-03 record_obe_attainment | `POST /obe/attainments` | `outcome_id` (wajib), `period_label` (wajib), `attained_percent` (wajib), `note` | `ROW_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list obe outcomes | `AcademicRead` | `GET /obe/outcomes` | Ada (API) |
| A-02 | create obe outcome | `AcademicWrite` | `POST /obe/outcomes` | Ada (API) |
| A-03 | list obe course maps | `AcademicRead` | `GET /obe/course-maps` | Ada (API) |
| A-04 | map obe course | `AcademicWrite` | `POST /obe/course-maps` | Ada (API) |
| A-05 | list obe attainments | `AcademicRead` | `GET /obe/attainments` | Ada (API) |
| A-06 | record obe attainment | `AcademicWrite` | `POST /obe/attainments` | Ada (API) |
| A-07 | obe report | `AcademicRead` | `GET /obe/report` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `obe_attainments` | Ada | Ada | — | Belum (arsip lewat status) |
| `obe_course_maps` | Ada | Ada | — | Belum (arsip lewat status) |
| `obe_outcomes` | Ada | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Tidak ada siklus status.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Kode CPL unik per program. | `UNIQUE` + `OUTCOME_EXISTS` | Ada |
| R-02 | Total kontribusi ke satu CPL tidak lebih dari 100%. | `CONTRIBUTION_OVER_100` | Ada |
| R-03 | Skor 0–100. | validasi handler | Ada |

## 12. Hak Akses

Izin yang dipakai: `AcademicRead`, `AcademicWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Mata kuliah dirujuk lewat kode (`course_code`), tanpa FK lintas modul. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Skor belum ditarik otomatis dari nilai mata kuliah. | Ketercapaian diisi manual. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `obe` |
| Nama manifest | Kurikulum OBE |
| Tier | Plugin |
| Kategori | Perguruan Tinggi (`HigherEducation`) |
| Crate | `mod-services` |
| Prefix API | `/api/v1/obe` |
| Prasyarat (informasi, tidak ditegakkan) | `academic` |
| Peran terkait | — |
| UI web generik `/modules/obe` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 7 / 3 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/obe/outcomes` | `list_obe_outcomes` | staff | AcademicRead | ListQuery | halaman `Value` | — | — |
| POST | `/obe/outcomes` | `create_obe_outcome` | staff | AcademicWrite | OutcomeRequest | `Value` | gateway | — |
| GET | `/obe/course-maps` | `list_obe_course_maps` | staff | AcademicRead | ListQuery | halaman `Value` | — | — |
| POST | `/obe/course-maps` | `map_obe_course` | staff | AcademicWrite | CourseMapRequest | `Value` | gateway | — |
| GET | `/obe/attainments` | `list_obe_attainments` | staff | AcademicRead | ListQuery | halaman `Value` | — | — |
| POST | `/obe/attainments` | `record_obe_attainment` | staff | AcademicWrite | AttainmentRequest | `Value` | gateway | — |
| GET | `/obe/report` | `obe_report` | staff | AcademicRead | ReportQuery | daftar `Value` | — | — |

### A.3 DTO request

**`ListQuery`** — dipakai `GET /obe/outcomes`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |
| `q` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `parent_id` | `Option<Uuid>` | tidak | — |

**`OutcomeRequest`** — dipakai `POST /obe/outcomes`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `program_code` | `String` | ya | — |
| `code` | `String` | ya | — |
| `description` | `String` | ya | — |
| `domain` | `Option<String>` | tidak | — |
| `target_percent` | `Option<i32>` | tidak | — |

**`CourseMapRequest`** — dipakai `POST /obe/course-maps`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `outcome_id` | `Uuid` | ya | — |
| `course_code` | `String` | ya | — |
| `contribution_percent` | `i32` | ya | — |

**`AttainmentRequest`** — dipakai `POST /obe/attainments`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `outcome_id` | `Uuid` | ya | — |
| `period_label` | `String` | ya | — |
| `attained_percent` | `i32` | ya | — |
| `note` | `Option<String>` | tidak | — |

**`ReportQuery`** — dipakai `GET /obe/report`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `program_code` | `Option<String>` | tidak | — |

### A.4 DTO response

_Tidak ada DTO response terstruktur._

### A.5 Tabel dan kolom

**`obe_attainments`** — migrasi `20261210000110_module_obe.sql`; RLS: ya; Ketercapaian CPL per periode.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `outcome_id` | `UUID` | ya | — | — | `obe_outcomes` |
| `period_label` | `VARCHAR(40)` | ya | — | — | — |
| `attained_percent` | `INTEGER` | ya | — | — | — |
| `note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (outcome_id, period_label)`

**`obe_course_maps`** — migrasi `20261210000110_module_obe.sql`; RLS: ya; Pemetaan CPL ke mata kuliah dengan bobot.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `outcome_id` | `UUID` | ya | — | — | `obe_outcomes` |
| `course_code` | `VARCHAR(40)` | ya | — | — | — |
| `contribution_percent` | `INTEGER` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (outcome_id, course_code)`

**`obe_outcomes`** — migrasi `20261210000110_module_obe.sql`; RLS: ya; Capaian Pembelajaran Lulusan (CPL).

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `program_code` | `VARCHAR(40)` | ya | — | — | — |
| `code` | `VARCHAR(20)` | ya | — | — | — |
| `description` | `TEXT` | ya | — | — | — |
| `domain` | `VARCHAR(16)` | ya | 'KNOWLEDGE' | `ATTITUDE`, `KNOWLEDGE`, `GENERAL_SKILL`, `SPECIFIC_SKILL` | — |
| `target_percent` | `INTEGER` | ya | 70 | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_type, scope_id, program_code, code)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `obe_attainments.outcome_id` | `obe_outcomes` | `obe` | tidak |
| `obe_course_maps.outcome_id` | `obe_outcomes` | `obe` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `CONTRIBUTION_OVER_100` | — | Sisa kontribusi CPL ini {}%. | POST /obe/course-maps |
| `INVALID_CONTRIBUTION` | — | Kontribusi harus 1 sampai 100 persen. | POST /obe/course-maps |
| `INVALID_DOMAIN` | — | Ranah CPL tidak dikenal. | POST /obe/outcomes |
| `OUTCOME_EXISTS` | — | Kode CPL ini sudah ada di prodi tersebut. | POST /obe/outcomes |
| `ROW_NOT_FOUND` | — | Data tidak ditemukan. | POST /obe/attainments; POST /obe/course-maps; POST /obe/outcomes |

### A.8 Konfigurasi UI web generik

Judul: **Kurikulum OBE** — layar `/obe/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `cpl` | CPL | `obe_outcomes` | ya |
| `pemetaan` | Pemetaan mata kuliah | `obe_course_maps` | ya |
| `ketercapaian` | Ketercapaian | `obe_attainments` | ya |

<!-- AUTO:END -->
