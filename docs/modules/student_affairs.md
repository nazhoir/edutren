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
| Status implementasi | Backend: ekstrakurikuler, organisasi siswa (OSIS/OPPM/BEM). Poin pelanggaran/prestasi dan surat peringatan dipindah ke modul `discipline` (migrasi `20261210000115`). E-Vote dipisah ke modul `evote`. UI web generik tersedia. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Pembinaan kesiswaan: pencatatan poin, surat peringatan, ekstrakurikuler, dan organisasi siswa.

**Termasuk.** Poin (kategori, nilai), SP1–SP3, ekskul + pembina, organisasi per periode.

**Tidak termasuk.** Pemilihan/E-Vote (`evote`), konseling (`counseling`), presensi (`attendance`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Poin pelanggaran/prestasi | Dipindah ke [`discipline`](./discipline.md). | Dipindah | FR-EDU-10 |
| F-02 | Surat peringatan | Dipindah ke [`discipline`](./discipline.md). | Dipindah | FR-EDU-10 |
| F-03 | Ekstrakurikuler | Nama unik, pembina (pegawai), catatan jadwal. | Ada | FR-EDU-10 |
| F-05 | Peserta ekskul | Pembina memilih siswa per semester; hanya peserta yang bisa dinilai (K-107). | Ada | FR-EDU-10 |
| F-04 | Organisasi siswa | OSIS/OPPM/BEM per periode (unik). | Ada | FR-EDU-10 |
| F-05 | Anggota ekskul & organisasi | Keanggotaan siswa, jabatan, presensi ekskul. Nilai ekskul diisi lewat tombol **Isi nilai** di layar ini dan masuk ke rapor (`report_cards` F-06). | Sebagian (nilai ekskul Ada; keanggotaan Belum) | — |
| F-06 | Ambang poin → SP | Total poin melewati ambang memicu SP/panggilan BK. | Belum | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Poin | `saf_discipline_points` | — | — |
| Surat peringatan | `saf_warning_letters` | — | `level` `SP1`/`SP2`/`SP3` |
| Ekstrakurikuler | `saf_extracurriculars` | unik `(scope_id, name)` | — |
| Peserta ekskul | `saf_extracurricular_members` | unik `(extracurricular_id, period_id, student_id)` | per semester; ditulis pembina, hanya baca di jalur `/rows` |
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
| FM-01 Poin (dipindah ke `discipline`: `POST /discipline/points`) | ~~`POST /student_affairs/discipline-points`~~ | Siswa (picker; ya), Poin (1–100; ya), Kategori (ya, ≤60), Catatan, Tanggal | `SAF_POINTS_INVALID`, `SAF_CATEGORY_INVALID`, `SAF_DATE_INVALID`, `SAF_STUDENT_NOT_FOUND` | Ada (API) |
| FM-02 Surat peringatan (dipindah ke `discipline`: `POST /discipline/warning-letters`) | ~~`POST /student_affairs/warning-letters`~~ | Siswa (ya), Tingkat (SP1–SP3; ya), Alasan (ya, ≤2000), Dokumen | `SAF_REASON_INVALID` | Ada (API) |
| FM-03 Ekskul | `POST /student_affairs/extracurriculars` | Nama (ya, ≤80), Pembina (picker pegawai), Catatan jadwal | `SAF_NAME_INVALID`, `SAF_COACH_NOT_FOUND`, `SAF_EXTRACURRICULAR_DUPLICATE` | Ada (API) |
| FM-04 Organisasi | `POST /student_affairs/orgs` | Nama (ya), Jenis (OSIS/OPPM/BEM; ya), Periode (ya, ≤40) | `SAF_PERIOD_INVALID`, `SAF_ORG_DUPLICATE` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Poin: lihat/catat | login / `AcademicWrite` | `GET`/`POST /discipline/points` | Dipindah ke `discipline` |
| A-02 | SP: lihat/terbitkan | login / `AcademicWrite` | `GET`/`POST /discipline/warning-letters` | Dipindah ke `discipline` |
| A-03 | Ekskul: lihat/tambah | login / `AcademicWrite` | `GET /student_affairs/extracurriculars`, `POST /student_affairs/extracurriculars` | Ada (API) |
| A-05 | Ekskul yang saya bina | `TeachingRead` | `GET /student_affairs/extracurriculars/mine` | Ada |
| A-06 | **Peserta**: lihat, pilih, keluarkan | `TeachingRead` / `TeachingWrite` dan pembina ekskul itu | `GET /student_affairs/extracurriculars/{id}/members`, `PATCH /student_affairs/extracurriculars/{id}/members` | Ada |
| A-04 | Organisasi: lihat/tambah | login / `AcademicWrite` | `GET /student_affairs/orgs`, `POST /student_affairs/orgs` | Ada (API) |
| A-12 | Portal siswa/wali: poin disiplin | `PortalSelf` | `GET /portal/discipline/points` | Dipindah ke `discipline` |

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
| R-06 | Peserta hanya ditulis pembina ekskul; admin hanya melihat. | `EXTRACURRICULAR_COACH_MISSING`, `NOT_EXTRACURRICULAR_COACH` | Ada |
| R-07 | Peserta yang sudah punya nilai semester itu tidak dapat dikeluarkan. | `EXTRACURRICULAR_MEMBER_GRADED` | Ada |
| R-05 | Validasi poin, kategori, nama, periode, tanggal. | `SAF_*` | Ada |

## 12. Hak Akses

Tulis: `AcademicWrite` (kesiswaan). Baca daftar poin/SP: login (target `AcademicRead`, wali lewat portal untuk anaknya).

## 13. Integrasi, Audit, dan Notifikasi

`students`, `employees`, `counseling` (ambang poin → panggilan BK, target), `academic` (nilai ekskul ke rapor,
target). Audit gateway. Notifikasi (target): wali — poin/SP anak.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI anggota organisasi siswa belum ada. | Pengelolaan anggota manual. | P2 | T-111 |
| G-04 | Anggota organisasi, ambang poin → SP belum ada. | — | P2 | — |
| G-05 | Poin & SP terbaca semua pengguna login. | Privasi siswa. | P1 | §10 standar |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `student_affairs` |
| Nama manifest | Kesiswaan |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-student-affairs` |
| Prefix API | `/api/v1/student_affairs` |
| Prasyarat (informasi, tidak ditegakkan) | `students`, `employees` |
| Peran terkait | — |
| UI web generik `/modules/student_affairs` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/education/screens/academic/ExtracurricularMembers.svelte`, `frontend/apps/web/src/lib/modules/education/screens/marks/ExtracurricularSheet.svelte` |
| Jumlah endpoint / tabel | 7 / 3 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/student_affairs/extracurriculars` | `list_extracurriculars` | staff | AcademicRead | KeysetQuery | halaman `ExtracurricularRow` | — | — |
| POST | `/student_affairs/extracurriculars` | `create_extracurricular` | staff | AcademicWrite | CreateExtracurricularRequest | `ExtracurricularRow` | gateway | — |
| GET | `/student_affairs/extracurriculars/mine` | `list_my_extracurriculars` | staff | AcademicRead + TeachingRead | — | daftar `CoachedActivity` | — | — |
| GET | `/student_affairs/extracurriculars/{id}/members` | `show_extracurricular_members` | staff | AcademicRead + TeachingRead | MemberQuery | `ActivityRoster` | — | — |
| PATCH | `/student_affairs/extracurriculars/{id}/members` | `save_extracurricular_members` | staff | TeachingWrite | MemberChanges | `ActivityRoster` | gateway | — |
| GET | `/student_affairs/orgs` | `list_orgs` | staff | AcademicRead | KeysetQuery | halaman `OrgRow` | — | — |
| POST | `/student_affairs/orgs` | `create_org` | staff | AcademicWrite | CreateOrgRequest | `OrgRow` | gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /student_affairs/extracurriculars`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateExtracurricularRequest`** — dipakai `POST /student_affairs/extracurriculars`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `coach_employee_id` | `Option<Uuid>` | tidak | — |
| `schedule_note` | `Option<String>` | tidak | — |

**`MemberQuery`** — dipakai `GET /student_affairs/extracurriculars/{id}/members`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

**`MemberChanges`** — dipakai `PATCH /student_affairs/extracurriculars/{id}/members`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `add` | `Vec<Uuid>` | tidak | — |
| `remove` | `Vec<Uuid>` | tidak | — |

**`CreateOrgRequest`** — dipakai `POST /student_affairs/orgs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `org_type` | `String` | ya | — |
| `period_label` | `String` | tidak | Empty: the current academic year. |

### A.4 DTO response

- **`ExtracurricularRow`**: `id`, `name`, `coach_employee_id`?, `schedule_note`?, `coached_by_me`, `created_at`
- **`CoachedActivity`**: `id`, `name`, `member_count`
- **`OrgRow`**: `period_id`?, `id`, `name`, `org_type`, `period_label`, `created_at`

### A.5 Tabel dan kolom

**`saf_extracurricular_members`** — migrasi `20261230000158_report_coordinators_and_members.sql`; RLS: ya; ------------------------------------------------------------------ peserta ekskul

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | gen_random_uuid() | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `extracurricular_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `period_id` | `UUID` | ya | — | — | `edu_academic_periods` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (extracurricular_id, period_id, student_id)`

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
| `period_id` | `UUID` | tidak | — | — | — |

Unik: `UNIQUE (scope_id, org_type, period_label)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `saf_extracurricular_members.student_id` | `mod_students` | `students` | ya |
| `saf_extracurricular_members.period_id` | `edu_academic_periods` | `academic` | ya |
| `saf_extracurriculars.coach_employee_id` | `mod_employees` | `employees` | ya |
| `saf_extracurriculars.person_id` | `core_persons` | `core` | tidak |
| `rpt_extracurricular_grades.extracurricular_id` (modul `academic`) | `saf_extracurriculars` | `student_affairs` | masuk |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `EXTRACURRICULAR_MEMBERS_INVALID` | — | Kirim 1 sampai 500 perubahan, dan sebut setiap siswa satu kali saja. | PATCH /student_affairs/extracurriculars/{id}/members |
| `EXTRACURRICULAR_MEMBER_GRADED` | FR-EDU-10 | Sudah punya nilai pada semester ini: {}. Hapus nilainya dulu, baru keluarkan dari peserta. | PATCH /student_affairs/extracurriculars/{id}/members |
| `REFERENCE_NOT_FOUND` | — | Ada siswa yang tidak ditemukan atau sudah tidak aktif di lembaga ini. | PATCH /student_affairs/extracurriculars/{id}/members |
| `SAF_COACH_NOT_FOUND` | — | Pembina tidak ditemukan pada ruang kerja ini. | POST /student_affairs/extracurriculars |
| `SAF_EXTRACURRICULAR_DUPLICATE` | FR-EDU-10 | Nama ekskul sudah ada pada ruang kerja ini. | POST /student_affairs/extracurriculars |
| `SAF_NAME_INVALID` | FR-EDU-10 | Nama ekskul wajib diisi, maksimal 80 karakter. | POST /student_affairs/extracurriculars; POST /student_affairs/orgs |
| `SAF_ORG_DUPLICATE` | FR-EDU-10 | Organisasi dengan tipe dan periode itu sudah ada. | POST /student_affairs/orgs |
| `SAF_PERIOD_INVALID` | FR-EDU-10 | Periode wajib diisi, maksimal 40 karakter. | POST /student_affairs/orgs |

### A.8 Konfigurasi UI web generik

Judul: **Kesiswaan** — layar `/student_affairs/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `ekskul` | Ekstrakurikuler | `saf_extracurriculars` | ya |
| `organisasi` | Organisasi | `saf_student_orgs` | ya |

<!-- AUTO:END -->
