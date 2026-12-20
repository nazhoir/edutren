# Hubungan Industri (DU/DI) & PKL — `industry`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `industry` |
| Nama tampil | Hubungan Industri & PKL |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/industry` |
| Crate | `mod-industry` |
| Rute web | `/modules/industry` (UI generik, ada); jurnal siswa `/student/industry` (target, belum ada di kode) |
| Menu | Plugin › Pendidikan › Hubungan Industri |
| Prasyarat (informasi) | `students` |
| Status implementasi | Backend: mitra DU/DI + MoU, penempatan PKL, jurnal harian (foto, lokasi, token validasi), validasi jurnal oleh pembimbing, lowongan BKK. UI web: **belum ada**. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Kemitraan dunia usaha/industri (SMK), penempatan Praktik Kerja Lapangan, jurnal harian
siswa yang divalidasi pembimbing industri, dan Bursa Kerja Khusus (BKK).

**Termasuk.** Mitra + MoU, penempatan PKL, jurnal harian, validasi, penilaian PKL (target), lowongan BKK,
lamaran alumni (target).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Mitra DU/DI | Nama unik, sektor, nomor & tanggal MoU, dokumen MoU. | Ada | FR-EDU-11 |
| F-02 | Penempatan PKL | Mitra, siswa, mulai–selesai, nama pembimbing industri; satu penempatan per siswa per tanggal mulai. | Ada | FR-EDU-11 |
| F-03 | Jurnal harian | Tanggal, kegiatan, foto, koordinat; satu per hari per penempatan; token validasi dibuat server. | Ada | FR-EDU-11 |
| F-04 | Validasi jurnal | Pembimbing memvalidasi dengan token; sekali. | Sebagian (rute staf; pembimbing eksternal tidak punya akun) | FR-EDU-11 |
| F-05 | Lowongan BKK | Judul, perusahaan, deskripsi, tutup; OPEN/CLOSED. | Ada | FR-EDU-11 |
| F-06 | Status penempatan | PLANNED → ACTIVE → COMPLETED. | Belum (status ada, endpoint tidak) | — |
| F-07 | Penilaian PKL | Nilai dari pembimbing industri & guru, ke rapor. | Belum | — |
| F-08 | Tautan validasi publik | Pembimbing industri membuka tautan bertoken tanpa login. | Belum | — |
| F-09 | Jurnal oleh siswa | Siswa mengisi jurnal sendiri dari portal/mobile. | Belum (kode: `AcademicWrite`) | T-112 |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Mitra | `ind_partners_dudi` | unik `(scope_id, name)` | — |
| Penempatan PKL | `ind_pkl_placements` | unik `(student_id, starts_on)` | `PLANNED`, `ACTIVE`, `COMPLETED` |
| Jurnal harian | `ind_pkl_daily_journals` | unik `(placement_id, journal_date)` | divalidasi (`validated_at`) |
| Lowongan BKK | `ind_bkk_jobs` | — | `OPEN`, `CLOSED` |

Relasi: penempatan → mitra, `mod_students`; jurnal → penempatan.

```mermaid
erDiagram
    ind_partners_dudi ||--o{ ind_pkl_placements : mitra
    mod_students ||--o{ ind_pkl_placements : siswa
    ind_pkl_placements ||--o{ ind_pkl_daily_journals : jurnal
```

## 5. Halaman dan UI

Semua **Belum**.

| ID | Rute web | Jenis | Izin lihat |
|---|---|---|---|
| H-01 | `/modules/industry/partners` | list + form (MoU kedaluwarsa ditandai) | `AcademicRead` |
| H-02 | `/modules/industry/internships` | list penempatan (filter mitra, status, rombel) | `AcademicRead` |
| H-03 | `/modules/industry/internships/{id}` | detail (jurnal harian + status validasi + peta lokasi) | `AcademicRead` |
| H-04 | `/modules/industry/job-board` | list + form lowongan | `AcademicRead` |
| H-05 | `/validasi-pkl/{token}` (target, belum ada di kode) | custom publik (pembimbing industri memvalidasi) | token |
| H-06 | `/student/industry` (target, belum ada di kode) | jurnal saya (isi harian dengan foto & lokasi) | `SelfService` |

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Mitra | `POST /industry/partners` | Nama (ya), Sektor, No. MoU, Tanggal MoU, Dokumen MoU | `IND_PARTNER_DUPLICATE`, `IND_INVALID` (FR-EDU-11) | Ada (API) |
| FM-02 Penempatan | `POST /industry/placements` | Mitra (picker; ya), Siswa (picker; ya), Mulai/Selesai (ya), Pembimbing industri (ya) | `IND_PLACEMENT_DUPLICATE`, `IND_INVALID` | Ada (API) |
| FM-03 Jurnal | `POST /industry/placements/{id}/journals` | Tanggal (ya), Kegiatan (ya), Foto, Lat/Long | `IND_PLACEMENT_NOT_FOUND`, `IND_JOURNAL_DUPLICATE`, `IND_INVALID` | Ada (API) |
| FM-04 Validasi | `POST /industry/journals/{id}/validate` | Token validasi (ya) | `IND_JOURNAL_VALIDATION_REJECTED` | Ada (API) |
| FM-05 Lowongan | `POST /industry/bkk-jobs` | Judul (ya), Perusahaan (ya), Deskripsi, Tanggal tutup | `IND_INVALID` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Mitra: lihat/tambah | login / `AcademicWrite` | `GET /industry/partners`, `POST /industry/partners` | Ada (API) |
| A-02 | Penempatan: lihat/tambah | login / `AcademicWrite` | `GET /industry/placements`, `POST /industry/placements` | Ada (API) |
| A-03 | Jurnal: lihat/isi | login / `AcademicWrite` | `GET /industry/placements/{id}/journals`, `POST /industry/placements/{id}/journals` | Ada (API) |
| A-04 | Validasi jurnal | `AcademicWrite` + token | `POST /industry/journals/{id}/validate` | Ada (API) |
| A-05 | BKK: lihat/tambah | login / `AcademicWrite` | `GET /industry/bkk-jobs`, `POST /industry/bkk-jobs` | Ada (API) |
| A-06 | Mulai/selesaikan PKL | `AcademicWrite` | target `POST /industry/placements/{id}/status` | Belum |
| A-07 | Tutup lowongan | `AcademicWrite` | target, belum ada di kode: `POST /industry/bkk-jobs/{id}/close` | Belum |
| A-08 | Portal siswa: penempatan PKL saya | `PortalSelf` | `GET /portal/industry/placements` | API Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Penempatan massal | Daftar siswa → satu mitra dan periode. | Belum |
| B-02 | Kirim tautan validasi mingguan | Ke pembimbing industri (e-mail/WhatsApp). | Belum |
| B-03 | Ekspor rekap jurnal | Per siswa/mitra. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Mitra | Ada | Ada | Belum | Belum | arsip Belum |
| Penempatan | Ada | Ada | Belum | status Belum | Belum (hanya PLANNED) |
| Jurnal | Ada | Ada | — | validasi Ada; isi Tidak boleh setelah divalidasi | Tidak boleh |
| Lowongan | Ada | Ada | Belum | Belum | tutup Belum |

## 10. Alur Status

Penempatan `PLANNED → ACTIVE → COMPLETED` (Belum). Jurnal: belum divalidasi → divalidasi (`validated_at`).
Lowongan `OPEN → CLOSED` (Belum).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Mitra unik per nama. | `IND_PARTNER_DUPLICATE` | Ada |
| R-02 | Satu penempatan per siswa per tanggal mulai; satu jurnal per hari. | `IND_PLACEMENT_DUPLICATE`, `IND_JOURNAL_DUPLICATE` | Ada |
| R-03 | Validasi hanya dengan token benar, sekali. | `IND_JOURNAL_VALIDATION_REJECTED` | Ada |
| R-04 | Jurnal hanya dalam periode penempatan. | target | Belum |

## 12. Hak Akses

Guru pembimbing/hubin: `AcademicWrite`. Siswa: `SelfService` lewat portal (target). Pembimbing industri:
tautan bertoken publik (target). Baca: kode hanya login.

## 13. Integrasi, Audit, dan Notifikasi

`students`, `academic` (nilai PKL ke rapor, target), `letters` (surat pengantar PKL, target). Audit gateway.
Notifikasi (target): pembimbing — jurnal menunggu validasi; siswa — jurnal ditolak/diterima.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI belum ada. | Modul tidak dapat dipakai. | P2 | T-111 |
| G-02 | Pembimbing industri tidak punya jalur validasi tanpa akun; siswa mengisi jurnal lewat izin staf. | Alur PKL tidak sesuai praktik. | P1 | — |
| G-03 | Status penempatan & lowongan tanpa endpoint; penilaian PKL belum ada. | — | P2 | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `industry` |
| Nama manifest | Industri / DU-DI |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-industry` |
| Prefix API | `/api/v1/industry`, `/api/v1/portal/industry` |
| Prasyarat (informasi, tidak ditegakkan) | `students` |
| Peran terkait | — |
| UI web generik `/modules/industry` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 10 / 4 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/industry/partners` | `list_partners` | staff | AcademicRead | KeysetQuery | halaman `PartnerRow` | — | — |
| POST | `/industry/partners` | `create_partner` | staff | AcademicWrite | CreatePartnerRequest | `PartnerRow` | gateway | — |
| GET | `/industry/placements` | `list_placements` | staff | AcademicRead | KeysetQuery | halaman `PlacementRow` | — | — |
| POST | `/industry/placements` | `create_placement` | staff | AcademicWrite | CreatePlacementRequest | `PlacementRow` | gateway | — |
| GET | `/industry/placements/{id}/journals` | `list_journals` | staff | AcademicRead | KeysetQuery | halaman `JournalRow` | — | — |
| POST | `/industry/placements/{id}/journals` | `create_journal` | staff | AcademicWrite | CreateJournalRequest | `JournalRow` | gateway | — |
| POST | `/industry/journals/{id}/validate` | `validate_journal` | staff | AcademicWrite | ValidateJournalRequest | `JournalRow` | gateway | — |
| GET | `/industry/bkk-jobs` | `list_jobs` | staff | AcademicRead | KeysetQuery | halaman `JobRow` | — | — |
| POST | `/industry/bkk-jobs` | `create_job` | staff | AcademicWrite | CreateJobRequest | `JobRow` | gateway | — |
| GET | `/portal/industry/placements` | `portal_placements` | portal | terautentikasi (tanpa izin khusus) | — | Response | — | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /industry/partners`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreatePartnerRequest`** — dipakai `POST /industry/partners`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `sector` | `Option<String>` | tidak | — |
| `mou_number` | `Option<String>` | tidak | — |
| `mou_signed_on` | `Option<String>` | tidak | — |
| `mou_document_key` | `Option<String>` | tidak | — |

**`CreatePlacementRequest`** — dipakai `POST /industry/placements`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `partner_id` | `Uuid` | ya | — |
| `student_id` | `Uuid` | ya | — |
| `starts_on` | `String` | ya | — |
| `ends_on` | `String` | ya | — |
| `mentor_name` | `String` | ya | — |

**`CreateJournalRequest`** — dipakai `POST /industry/placements/{id}/journals`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `journal_date` | `String` | ya | — |
| `activity` | `String` | ya | — |
| `photo_key` | `Option<String>` | tidak | — |
| `latitude` | `Option<f64>` | tidak | — |
| `longitude` | `Option<f64>` | tidak | — |

**`ValidateJournalRequest`** — dipakai `POST /industry/journals/{id}/validate`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `validation_token` | `String` | ya | — |

**`CreateJobRequest`** — dipakai `POST /industry/bkk-jobs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `company` | `String` | ya | — |
| `description` | `Option<String>` | tidak | — |
| `closes_on` | `Option<String>` | tidak | — |

### A.4 DTO response

- **`PartnerRow`**: `id`, `name`, `sector`?, `mou_number`?, `mou_signed_on`?, `mou_document_key`?, `created_at`
- **`PlacementRow`**: `id`, `partner_id`, `student_id`, `starts_on`, `ends_on`, `mentor_name`, `status`, `created_at`
- **`JournalRow`**: `id`, `placement_id`, `journal_date`, `activity`, `photo_key`?, `latitude`?, `longitude`?, `validated_at`?, `created_at`
- **`JobRow`**: `id`, `title`, `company`, `description`?, `closes_on`?, `status`, `created_at`

### A.5 Tabel dan kolom

**`ind_bkk_jobs`** — migrasi `20261209000090_fase4_industry.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `title` | `VARCHAR(120)` | ya | — | — | — |
| `company` | `VARCHAR(120)` | ya | — | — | — |
| `description` | `TEXT` | tidak | — | — | — |
| `closes_on` | `DATE` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'OPEN' | `OPEN`, `CLOSED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`ind_partners_dudi`** — migrasi `20261209000090_fase4_industry.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `sector` | `VARCHAR(60)` | tidak | — | — | — |
| `mou_number` | `VARCHAR(80)` | tidak | — | — | — |
| `mou_signed_on` | `DATE` | tidak | — | — | — |
| `mou_document_key` | `VARCHAR(200)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, name)`

**`ind_pkl_daily_journals`** — migrasi `20261209000090_fase4_industry.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `placement_id` | `UUID` | ya | — | — | `ind_pkl_placements` |
| `journal_date` | `DATE` | ya | — | — | — |
| `activity` | `TEXT` | ya | — | — | — |
| `photo_key` | `VARCHAR(200)` | tidak | — | — | — |
| `latitude` | `NUMERIC(9, 6)` | tidak | — | — | — |
| `longitude` | `NUMERIC(9, 6)` | tidak | — | — | — |
| `validation_token` | `VARCHAR(16)` | ya | — | — | — |
| `validated_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `status` | `VARCHAR(16)` | ya | 'PENDING' | — | — |

Unik: `UNIQUE (placement_id, journal_date)`

**`ind_pkl_placements`** — migrasi `20261209000090_fase4_industry.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `partner_id` | `UUID` | ya | — | — | `ind_partners_dudi` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `starts_on` | `DATE` | ya | — | — | — |
| `ends_on` | `DATE` | ya | — | — | — |
| `mentor_name` | `VARCHAR(120)` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'PLANNED' | `PLANNED`, `ACTIVE`, `COMPLETED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (student_id, starts_on)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `ind_pkl_daily_journals.placement_id` | `ind_pkl_placements` | `industry` | tidak |
| `ind_pkl_placements.partner_id` | `ind_partners_dudi` | `industry` | tidak |
| `ind_pkl_placements.student_id` | `mod_students` | `students` | ya |
| `ind_pkl_placements.person_id` | `core_persons` | `core` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `IND_INVALID` | FR-EDU-11 | Nama mitra wajib diisi, maksimal 120 karakter. | POST /industry/bkk-jobs; POST /industry/journals/{id}/validate; POST /industry/partners; POST /industry/placements; POST /industry/placements/{id}/journals |
| `IND_JOURNAL_DUPLICATE` | FR-EDU-11 | Jurnal untuk tanggal itu sudah ada. | POST /industry/placements/{id}/journals |
| `IND_JOURNAL_VALIDATION_REJECTED` | FR-EDU-11 | Token salah, jurnal tidak ditemukan, atau sudah divalidasi. | POST /industry/journals/{id}/validate |
| `IND_PARTNER_DUPLICATE` | FR-EDU-11 | Nama mitra DU/DI sudah ada pada ruang kerja ini. | POST /industry/partners |
| `IND_PARTNER_NOT_FOUND` | — | Data tidak ditemukan pada ruang kerja ini. | POST /industry/placements |
| `IND_PLACEMENT_DUPLICATE` | FR-EDU-11 | Siswa sudah punya penempatan PKL pada tanggal mulai itu. | POST /industry/placements |
| `IND_PLACEMENT_NOT_FOUND` | — | Penempatan PKL tidak ditemukan pada ruang kerja ini. | POST /industry/placements/{id}/journals |
| `IND_STUDENT_NOT_FOUND` | — | Siswa tidak ditemukan pada ruang kerja ini. | POST /industry/placements |

### A.8 Konfigurasi UI web generik

Judul: **Hubungan Industri & PKL** — layar `/industry/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `mitra` | Mitra DU/DI | `ind_partners_dudi` | ya |
| `pkl` | Penempatan PKL | `ind_pkl_placements` | ya |
| `jurnal-pkl` | Jurnal PKL | `ind_pkl_daily_journals` | ya |
| `bkk` | Bursa kerja (BKK) | `ind_bkk_jobs` | ya |

<!-- AUTO:END -->
