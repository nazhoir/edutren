# Kesiswaan — `student_affairs`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `student_affairs` |
| Nama tampil | Kesiswaan |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/student_affairs` (staf), `/api/v1/portal/student_affairs` (siswa) |
| Crate | `mod-student-affairs` |
| Rute web | `/modules/student_affairs` (UI generik, ada); portal siswa `/student/student-affairs`, portal wali `/guardian/student-affairs` (ada) |
| Menu | Plugin › Pendidikan › Kesiswaan |
| Prasyarat (informasi) | `students`, `employees` |
| Status implementasi | Backend: poin pelanggaran/prestasi, surat peringatan, ekstrakurikuler, organisasi siswa (OSIS/OPPM/BEM). E-Vote dipisah ke modul `evote`. UI web generik tersedia. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Pembinaan kesiswaan: pencatatan poin, surat peringatan, ekstrakurikuler, dan organisasi siswa.

**Termasuk.** Poin (kategori, nilai), SP1–SP3, ekskul + pembina, organisasi per periode.

**Tidak termasuk.** Pemilihan/E-Vote (`evote`), konseling (`counseling`), presensi (`attendance`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Poin pelanggaran/prestasi | Siswa, poin 1–100, kategori, catatan, tanggal. | Ada | FR-EDU-10 |
| F-02 | Surat peringatan | SP1/SP2/SP3, alasan, dokumen bertanda tangan. | Ada | FR-EDU-10 |
| F-03 | Ekstrakurikuler | Nama unik, pembina (pegawai), catatan jadwal. | Ada | FR-EDU-10 |
| F-04 | Organisasi siswa | OSIS/OPPM/BEM per periode (unik). | Ada | FR-EDU-10 |
| F-05 | Anggota ekskul & organisasi | Keanggotaan siswa, jabatan, presensi ekskul, nilai ekskul ke rapor. | Belum | — |
| F-06 | Ambang poin → SP | Total poin melewati ambang memicu SP/panggilan BK. | Belum | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Poin | `saf_discipline_points` | — | — |
| Surat peringatan | `saf_warning_letters` | — | `level` `SP1`/`SP2`/`SP3` |
| Ekstrakurikuler | `saf_extracurriculars` | unik `(scope_id, name)` | — |
| Organisasi | `saf_student_orgs` | unik `(scope_id, org_type, period_label)` | `org_type` `OSIS`/`OPPM`/`BEM` |

Relasi: poin, SP → `mod_students`; ekskul → `mod_employees` (pembina).

```mermaid
erDiagram
    mod_students ||--o{ saf_discipline_points : poin
    mod_students ||--o{ saf_warning_letters : SP
    mod_employees ||--o{ saf_extracurriculars : pembina
```

## 5. Halaman dan UI

Semua **Belum**.

| ID | Rute web | Jenis | Izin lihat |
|---|---|---|---|
| H-01 | `/modules/student_affairs` | dashboard (poin bulan ini, SP terbit) | `AcademicRead` |
| H-02 | `/modules/student_affairs/points` | list + form (filter rombel, kategori; total poin per siswa) | `AcademicRead` |
| H-03 | `/modules/student_affairs/warning-letters` | list + form | `AcademicRead` |
| H-04 | `/modules/student_affairs/extracurriculars` | list + detail (anggota, pembina) | `AcademicRead` |
| H-05 | `/modules/student_affairs/organizations` | list + form | `AcademicRead` |

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Poin | `POST /student_affairs/discipline-points` | Siswa (picker; ya), Poin (1–100; ya), Kategori (ya, ≤60), Catatan, Tanggal | `SAF_POINTS_INVALID`, `SAF_CATEGORY_INVALID`, `SAF_DATE_INVALID`, `SAF_STUDENT_NOT_FOUND` | Ada (API) |
| FM-02 Surat peringatan | `POST /student_affairs/warning-letters` | Siswa (ya), Tingkat (SP1–SP3; ya), Alasan (ya, ≤2000), Dokumen | `SAF_REASON_INVALID` | Ada (API) |
| FM-03 Ekskul | `POST /student_affairs/extracurriculars` | Nama (ya, ≤80), Pembina (picker pegawai), Catatan jadwal | `SAF_NAME_INVALID`, `SAF_COACH_NOT_FOUND`, `SAF_EXTRACURRICULAR_DUPLICATE` | Ada (API) |
| FM-04 Organisasi | `POST /student_affairs/orgs` | Nama (ya), Jenis (OSIS/OPPM/BEM; ya), Periode (ya, ≤40) | `SAF_PERIOD_INVALID`, `SAF_ORG_DUPLICATE` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Poin: lihat/catat | login / `AcademicWrite` | `GET /student_affairs/discipline-points`, `POST /student_affairs/discipline-points` | Ada (API) |
| A-02 | SP: lihat/terbitkan | login / `AcademicWrite` | `GET /student_affairs/warning-letters`, `POST /student_affairs/warning-letters` | Ada (API) |
| A-03 | Ekskul: lihat/tambah | login / `AcademicWrite` | `GET /student_affairs/extracurriculars`, `POST /student_affairs/extracurriculars` | Ada (API) |
| A-04 | Organisasi: lihat/tambah | login / `AcademicWrite` | `GET /student_affairs/orgs`, `POST /student_affairs/orgs` | Ada (API) |
| A-12 | Portal siswa/wali: poin disiplin | `PortalSelf` | `GET /portal/student_affairs/discipline-points` | API Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-02 | Poin massal | Satu kejadian untuk banyak siswa (mis. terlambat upacara). | Belum |
| B-03 | Ekspor rekap poin | Per rombel/periode. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Poin | Ada | Ada | — | Belum (koreksi dengan alasan) | Tidak boleh (koreksi = poin balik) |
| Surat peringatan | Ada | Ada | — | Tidak boleh | Tidak boleh (cabut, Belum) |
| Ekskul, organisasi | Ada | Ada | Belum | Belum | arsip Belum |

## 10. Alur Status

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-05 | Validasi poin, kategori, nama, periode, tanggal. | `SAF_*` | Ada |

## 12. Hak Akses

Tulis: `AcademicWrite` (kesiswaan). Baca daftar poin/SP: login (target `AcademicRead`, wali lewat portal untuk anaknya).

## 13. Integrasi, Audit, dan Notifikasi

`students`, `employees`, `counseling` (ambang poin → panggilan BK, target), `academic` (nilai ekskul ke rapor,
target). Audit gateway. Notifikasi (target): wali — poin/SP anak.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI staf lanjutan (anggota ekskul/organisasi) belum ada. | Pengelolaan anggota manual. | P2 | T-111 |
| G-04 | Anggota ekskul/organisasi, ambang poin → SP belum ada. | — | P2 | — |
| G-05 | Poin & SP terbaca semua pengguna login. | Privasi siswa. | P1 | §10 standar |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `student_affairs` |
| Nama manifest | Kesiswaan |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-student-affairs` |
| Prefix API | `/api/v1/portal/student_affairs`, `/api/v1/student_affairs` |
| Prasyarat (informasi, tidak ditegakkan) | `students`, `employees` |
| Peran terkait | — |
| UI web generik `/modules/student_affairs` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 9 / 4 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/student_affairs/discipline-points` | `list_points` | staff | AcademicRead | KeysetQuery | halaman `PointsRow` | — | — |
| POST | `/student_affairs/discipline-points` | `create_points` | staff | AcademicWrite | CreatePointsRequest | `PointsRow` | gateway | — |
| GET | `/student_affairs/warning-letters` | `list_letters` | staff | AcademicRead | KeysetQuery | halaman `LetterRow` | — | — |
| POST | `/student_affairs/warning-letters` | `create_letter` | staff | AcademicWrite | CreateLetterRequest | `LetterRow` | gateway | — |
| GET | `/student_affairs/extracurriculars` | `list_extracurriculars` | staff | AcademicRead | KeysetQuery | halaman `ExtracurricularRow` | — | — |
| POST | `/student_affairs/extracurriculars` | `create_extracurricular` | staff | AcademicWrite | CreateExtracurricularRequest | `ExtracurricularRow` | gateway | — |
| GET | `/student_affairs/orgs` | `list_orgs` | staff | AcademicRead | KeysetQuery | halaman `OrgRow` | — | — |
| POST | `/student_affairs/orgs` | `create_org` | staff | AcademicWrite | CreateOrgRequest | `OrgRow` | gateway | — |
| GET | `/portal/student_affairs/discipline-points` | `portal_points` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | Response | — | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /student_affairs/discipline-points`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreatePointsRequest`** — dipakai `POST /student_affairs/discipline-points`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `points` | `i16` | ya | — |
| `category` | `String` | ya | — |
| `note` | `Option<String>` | tidak | — |
| `recorded_on` | `Option<String>` | tidak | — |

**`CreateLetterRequest`** — dipakai `POST /student_affairs/warning-letters`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `level` | `String` | ya | — |
| `reason` | `String` | ya | — |
| `signed_document_key` | `Option<String>` | tidak | — |

**`CreateExtracurricularRequest`** — dipakai `POST /student_affairs/extracurriculars`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `coach_employee_id` | `Option<Uuid>` | tidak | — |
| `schedule_note` | `Option<String>` | tidak | — |

**`CreateOrgRequest`** — dipakai `POST /student_affairs/orgs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `org_type` | `String` | ya | — |
| `period_label` | `String` | ya | — |

### A.4 DTO response

- **`PointsRow`**: `id`, `student_id`, `points`, `category`, `note`?, `recorded_on`, `created_at`
- **`LetterRow`**: `id`, `student_id`, `level`, `reason`, `issued_on`, `signed_document_key`?, `created_at`
- **`ExtracurricularRow`**: `id`, `name`, `coach_employee_id`?, `schedule_note`?, `created_at`
- **`OrgRow`**: `id`, `name`, `org_type`, `period_label`, `created_at`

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

**`saf_extracurriculars`** — migrasi `20261209000080_fase4_student_affairs.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(80)` | ya | — | — | — |
| `coach_employee_id` | `UUID` | tidak | — | — | `mod_employees` |
| `schedule_note` | `VARCHAR(120)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (scope_id, name)`

**`saf_student_orgs`** — migrasi `20261209000080_fase4_student_affairs.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(80)` | ya | — | — | — |
| `org_type` | `VARCHAR(20)` | ya | — | `OSIS`, `OPPM`, `BEM` | — |
| `period_label` | `VARCHAR(40)` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, org_type, period_label)`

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
| `saf_extracurriculars.coach_employee_id` | `mod_employees` | `employees` | ya |
| `saf_extracurriculars.person_id` | `core_persons` | `core` | tidak |
| `saf_warning_letters.student_id` | `mod_students` | `students` | ya |
| `saf_warning_letters.person_id` | `core_persons` | `core` | tidak |
| `rpt_extracurricular_grades.extracurricular_id` (modul `academic`) | `saf_extracurriculars` | `student_affairs` | masuk |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `SAF_CATEGORY_INVALID` | FR-EDU-10 | Kategori wajib diisi, maksimal 60 karakter. | POST /student_affairs/discipline-points |
| `SAF_COACH_NOT_FOUND` | — | Pembina tidak ditemukan pada ruang kerja ini. | POST /student_affairs/extracurriculars |
| `SAF_DATE_INVALID` | FR-EDU-10 | Tanggal harus YYYY-MM-DD. | POST /student_affairs/discipline-points |
| `SAF_EXTRACURRICULAR_DUPLICATE` | FR-EDU-10 | Nama ekskul sudah ada pada ruang kerja ini. | POST /student_affairs/extracurriculars |
| `SAF_NAME_INVALID` | FR-EDU-10 | Nama ekskul wajib diisi, maksimal 80 karakter. | POST /student_affairs/extracurriculars; POST /student_affairs/orgs |
| `SAF_ORG_DUPLICATE` | FR-EDU-10 | Organisasi dengan tipe dan periode itu sudah ada. | POST /student_affairs/orgs |
| `SAF_PERIOD_INVALID` | FR-EDU-10 | Periode wajib diisi, maksimal 40 karakter. | POST /student_affairs/orgs |
| `SAF_POINTS_INVALID` | FR-EDU-10 | points harus 1-100. | POST /student_affairs/discipline-points |
| `SAF_REASON_INVALID` | FR-EDU-10 | Alasan wajib diisi, maksimal 2000 karakter. | POST /student_affairs/warning-letters |
| `SAF_STUDENT_NOT_FOUND` | — | Siswa tidak ditemukan pada ruang kerja ini. | POST /student_affairs/discipline-points; POST /student_affairs/warning-letters |

### A.8 Konfigurasi UI web generik

Judul: **Kesiswaan** — layar `/student_affairs/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `poin` | Poin disiplin | `saf_discipline_points` | ya |
| `sp` | Surat peringatan | `saf_warning_letters` | ya |
| `ekskul` | Ekstrakurikuler | `saf_extracurriculars` | ya |
| `organisasi` | Organisasi | `saf_student_orgs` | ya |

<!-- AUTO:END -->
