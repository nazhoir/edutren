# Alumni & Tracer Study — `alumni`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `alumni` |
| Nama tampil | Alumni & Tracer Study |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/alumni` |
| Crate | `mod-services` |
| Skema data | `m_alumni` |
| Menu | Plugin › Pendidikan › Alumni & Tracer Study |
| Prasyarat | `students` |
| Status implementasi | Backend dan UI web generik tersedia. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Menjaga hubungan dengan alumni: data lulusan, kabar karier, serta lowongan dan acara.

**Termasuk.** Data alumni, tracer status karier, kiriman lowongan/acara/berita, ringkasan.

**Tidak termasuk.** Data siswa aktif (`students`), wisuda (`thesis`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Data alumni | Nama, tahun lulus, status karier. | Ada |
| F-02 | Kiriman | Lowongan, acara, berita dengan status terbit. | Ada |
| F-03 | Ringkasan tracer | Jumlah alumni per status karier. | Ada |
| F-04 | Portal alumni | Alumni memperbarui data sendiri. | Belum |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Direktori alumni per ruang kerja | `alm_alumni` | Direktori alumni per ruang kerja | `ACTIVE`, `INACTIVE` |
| Lowongan, acara, dan kabar untuk alumni | `alm_posts` | Lowongan, acara, dan kabar untuk alumni | `DRAFT`, `PUBLISHED`, `CLOSED` |

Relasi: `alm_alumni.person_id` → `core_persons`. Rujukan ke modul lain memakai kolom rujukan tanpa FK lintas modul.

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/alumni/alumni` (Alumni) | daftar + form | `alm_alumni` |
| H-02 | `/modules/alumni/posts` (Lowongan & acara) | daftar + form | `alm_posts` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_alumni | `POST /alumni` | `full_name` (wajib), `graduation_year` (wajib), `person_id`, `last_level`, `phone`, `email`, `occupation`, `employer`, `city`, `career_status` | `INVALID_GRADUATION_YEAR`, `INVALID_CAREER_STATUS`, `ROW_NOT_FOUND` | Ada (API) |
| FM-02 create_alumni_post | `POST /alumni/posts` | `kind` (wajib), `title` (wajib), `body`, `location`, `starts_at`, `closes_on`, `contact` | `INVALID_POST_KIND`, `ROW_NOT_FOUND` | Ada (API) |
| FM-03 set_alumni_post_status | `POST /alumni/posts/{id}/status` | `status` (wajib) | `INVALID_STATUS`, `ROW_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list alumni | `AcademicRead` | `GET /alumni` | Ada (API) |
| A-02 | create alumni | `AcademicWrite` | `POST /alumni` | Ada (API) |
| A-03 | alumni summary | `AcademicRead` | `GET /alumni/summary` | Ada (API) |
| A-04 | list alumni posts | `AcademicRead` | `GET /alumni/posts` | Ada (API) |
| A-05 | create alumni post | `AcademicWrite` | `POST /alumni/posts` | Ada (API) |
| A-06 | set alumni post status | `AcademicWrite` | `POST /alumni/posts/{id}/status` | Ada (API) |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Impor lulusan | Impor siswa lulus menjadi alumni. | Belum |

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `alm_alumni` | Ada | Ada | — | Belum (arsip lewat status) |
| `alm_posts` | Ada | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Kiriman: DRAFT → PUBLISHED → CLOSED.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Nama wajib dan tahun lulus wajar. | validasi handler | Ada |

## 12. Hak Akses

Izin yang dipakai: `AcademicRead`, `AcademicWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Siswa dirujuk lewat `person_id` (`core_persons`). Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Portal alumni belum ada. | Data diperbarui petugas. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `alumni` |
| Nama manifest | Alumni & Tracer Study |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-services` |
| Prefix API | `/api/v1/alumni` |
| Prasyarat (informasi, tidak ditegakkan) | `students` |
| Peran terkait | — |
| UI web generik `/modules/alumni` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 6 / 2 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/alumni` | `list_alumni` | staff | AcademicRead | ListQuery | halaman `Value` | — | — |
| POST | `/alumni` | `create_alumni` | staff | AcademicWrite | AlumniRequest | `Value` | gateway | — |
| GET | `/alumni/summary` | `alumni_summary` | staff | AcademicRead | — | `Value` | — | — |
| GET | `/alumni/posts` | `list_alumni_posts` | staff | AcademicRead | ListQuery | halaman `Value` | — | — |
| POST | `/alumni/posts` | `create_alumni_post` | staff | AcademicWrite | AlumniPostRequest | `Value` | gateway | — |
| POST | `/alumni/posts/{id}/status` | `set_alumni_post_status` | staff | AcademicWrite | StatusRequest | `Value` | gateway | — |

### A.3 DTO request

**`ListQuery`** — dipakai `GET /alumni`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |
| `q` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `parent_id` | `Option<Uuid>` | tidak | — |

**`AlumniRequest`** — dipakai `POST /alumni`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `full_name` | `Option<String>` | tidak | — |
| `graduation_year` | `i32` | ya | — |
| `person_id` | `Option<Uuid>` | tidak | — |
| `last_level` | `Option<String>` | tidak | — |
| `phone` | `Option<String>` | tidak | — |
| `email` | `Option<String>` | tidak | — |
| `occupation` | `Option<String>` | tidak | — |
| `employer` | `Option<String>` | tidak | — |
| `city` | `Option<String>` | tidak | — |
| `career_status` | `Option<String>` | tidak | — |

**`AlumniPostRequest`** — dipakai `POST /alumni/posts`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `kind` | `String` | ya | — |
| `title` | `String` | ya | — |
| `body` | `Option<String>` | tidak | — |
| `location` | `Option<String>` | tidak | — |
| `starts_at` | `Option<chrono::DateTime<chrono::Utc>>` | tidak | — |
| `closes_on` | `Option<chrono::NaiveDate>` | tidak | — |
| `contact` | `Option<String>` | tidak | — |

**`StatusRequest`** — dipakai `POST /alumni/posts/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

### A.4 DTO response

_Tidak ada DTO response terstruktur._

### A.5 Tabel dan kolom

**`alm_alumni`** — migrasi `20261210000100_module_alumni.sql`; RLS: ya; Direktori alumni per ruang kerja.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |
| `full_name` | `VARCHAR(160)` | ya | — | — | — |
| `graduation_year` | `INTEGER` | ya | — | — | — |
| `last_level` | `VARCHAR(80)` | tidak | — | — | — |
| `phone` | `VARCHAR(32)` | tidak | — | — | — |
| `email` | `VARCHAR(160)` | tidak | — | — | — |
| `occupation` | `VARCHAR(120)` | tidak | — | — | — |
| `employer` | `VARCHAR(160)` | tidak | — | — | — |
| `city` | `VARCHAR(120)` | tidak | — | — | — |
| `career_status` | `VARCHAR(20)` | ya | 'UNKNOWN' | `UNKNOWN`, `STUDYING`, `WORKING`, `ENTREPRENEUR`, `NOT_WORKING` | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`alm_posts`** — migrasi `20261210000100_module_alumni.sql`; RLS: ya; Lowongan, acara, dan kabar untuk alumni.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `kind` | `VARCHAR(10)` | ya | — | `JOB`, `EVENT`, `NEWS` | — |
| `title` | `VARCHAR(200)` | ya | — | — | — |
| `body` | `TEXT` | tidak | — | — | — |
| `location` | `VARCHAR(160)` | tidak | — | — | — |
| `starts_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `closes_on` | `DATE` | tidak | — | — | — |
| `contact` | `VARCHAR(160)` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'PUBLISHED' | `DRAFT`, `PUBLISHED`, `CLOSED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `alm_alumni.person_id` | `core_persons` | `core` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `INVALID_CAREER_STATUS` | — | Status karier tidak dikenal. | POST /alumni |
| `INVALID_GRADUATION_YEAR` | — | Tahun lulus tidak valid. | POST /alumni |
| `INVALID_POST_KIND` | — | Jenis kiriman harus lowongan, acara, atau kabar. | POST /alumni/posts |
| `INVALID_STATUS` | — | Status tidak dikenal. Pilihan: {}. | POST /alumni/posts/{id}/status |
| `ROW_NOT_FOUND` | — | Data tidak ditemukan. | POST /alumni; POST /alumni/posts; POST /alumni/posts/{id}/status |

### A.8 Konfigurasi UI web generik

Judul: **Alumni & Tracer Study** — layar `/alumni/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `alumni` | Alumni | `alm_alumni` | ya |
| `kiriman` | Lowongan & acara | `alm_posts` | ya |

<!-- AUTO:END -->
