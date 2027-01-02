# PPDB & PMB Online — `admissions`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `admissions` |
| Nama tampil | PPDB & PMB Online |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/students` |
| Crate | `mod-students` |
| Skema data | `m_students` (milik modul induk `students`) |
| Menu | Plugin › Pendidikan › PPDB & PMB Online |
| Prasyarat | `students` |
| Status implementasi | Backend dan UI web generik tersedia. |

Modul ini adalah **facet**: tabel dan handler tetap di modul induk `students` (skema `m_students`), tetapi menu, izin pasang, dan langganan dipisah sebagai modul sendiri. Rute di bawah prefix induk ditolak `MODULE_NOT_ENABLED` bila facet ini tidak aktif, walaupun modul induk aktif (`edutren-shared/src/facets.rs`, `module_guard`, `authorize_table_module`). Migrasi `20261210000099_module_facets.sql` mengaktifkan facet otomatis untuk lembaga yang sudah memakai modul induk. Memasang modul induk ikut memasang facet-nya; menonaktifkan atau mencopot modul induk ikut menonaktifkan atau mencopot facet-nya.

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Menerima siswa, santri, dan mahasiswa baru dari pembukaan gelombang sampai pendaftar diterima.

**Termasuk.** Gelombang pendaftaran, data pendaftar, dan status seleksi.

**Tidak termasuk.** Data induk siswa setelah diterima (`students`); tagihan pendaftaran (`invoicing`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Gelombang | Nama, tahun ajaran masuk, tanggal buka/tutup, kuota. Tahun ajaran kosong diisi tahun pertama yang mulai setelah gelombang dibuka; gelombang tanpa tahun ajaran tidak dapat dibuka untuk umum (K-109). | Ada |
| F-02 | Pendaftar | Data calon dan status seleksi. | Ada |
| F-04 | Halaman pendaftaran | Layar Gelombang SPMB menampilkan alamat formulir publik (salin, buka), gelombang yang sedang terbuka, dan jumlah pendaftar. Di alamat Yayasan, calon memilih lembaga dulu. | Ada |
| F-09 | Biaya formulir | Pendaftar mentransfer ke rekening sekolah dan mengunggah buktinya di `/admission/status`; panitia menerima atau menolak dengan alasan. Pembayaran di sekolah dicatat panitia. Belum ada rekening: pendaftar diminta membayar di sekolah (K-126). | Ada |
| F-03 | Formulir publik | Calon membuat akun pendaftar di `/admission/register` pada domain lembaga dan memantau statusnya di `/admission/status`. Berkas dan data calon tetap dilengkapi petugas. | Sebagian |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| ppdb_applications | `ppdb_applications` |  | `SUBMITTED`, `VERIFIED`, `TESTED`, `ACCEPTED`, `REJECTED`, `ENROLLED` |
| ppdb_waves | `ppdb_waves` |  | `DRAFT`, `OPEN`, `CLOSED` |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/admissions/admission-applicants` (Pendaftar SPMB) | daftar + form | `ppdb_applications` |
| H-02 | `/modules/admissions/admission-waves` (Gelombang SPMB) | daftar + form | `ppdb_waves` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_wave | `POST /students/ppdb-waves` | `name` (wajib), `track` (wajib), `opens_on` (wajib), `closes_on` (wajib), `quota` (wajib), `form_fee_minor`, `academic_year_id` | `INVALID_DATE_RANGE` | Ada (API) |
| FM-02 create_app | `POST /students/ppdb-applications` | `wave_id` (wajib), `registration_number` (wajib), `nik` (wajib), `full_name` (wajib), `birth_date` (wajib), `gender`, `origin_school`, `guardian_name`, `guardian_phone` | — | Ada (API) |
| FM-03 update_app_status | `PATCH /students/ppdb-applications/{id}` | `status` (wajib) | `NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list waves | `AcademicRead` | `GET /students/ppdb-waves` | Ada (API) |
| A-02 | create wave | `AcademicWrite` | `POST /students/ppdb-waves` | Ada (API) |
| A-03 | list apps | `AcademicRead` | `GET /students/ppdb-applications` | Ada (API) |
| A-04 | create app | `AcademicWrite` | `POST /students/ppdb-applications` | Ada (API) |
| A-05 | update app status | `AcademicWrite` | `PATCH /students/ppdb-applications/{id}` | Ada; pendaftar yang punya akun dikabari setiap status berubah |
| A-06 | Buka atau tutup gelombang | `AcademicWrite` | `POST /students/ppdb-waves/{id}/status` | Ada; pendaftar hanya melihat gelombang `OPEN` dalam rentang tanggalnya |
| A-10 | Lihat halaman pendaftaran | `AcademicRead` | `GET /students/ppdb-waves/public-page` | Ada |
| A-11 | Pilih lembaga di alamat Yayasan | publik | `GET /public/ppdb/institutions` | Ada |
| A-10 | Catat atau periksa biaya formulir | `AcademicWrite` | `POST /students/ppdb-applications/{id}/fee`, `GET /students/ppdb-applications/{id}/fee-proof` | Ada |
| A-11 | Kirim bukti biaya formulir | akun pendaftar | `POST /public/ppdb/application/fee-proof`, `POST /public/ppdb/application/fee` | Ada |
| A-07 | Jadikan peserta didik | `AcademicWrite` | `POST /students/ppdb-applications/{id}/enroll` | Ada; hanya dari status diterima, akun pendaftar menjadi akun siswa |
| A-08 | Lihat gelombang yang dibuka | publik | `GET /public/ppdb/waves` | Ada |
| A-09 | Isi, perbaiki, dan pantau formulir sendiri | akun pendaftar | `GET /public/ppdb/application`, `PUT /public/ppdb/application` | Ada; dapat diperbaiki selama belum diperiksa |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Terima massal | Terima semua pendaftar yang lolos seleksi. | Belum |

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `ppdb_applications` | — | Ada | — | Belum (arsip lewat status) |
| `ppdb_waves` | — | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Pendaftar: `SUBMITTED → VERIFIED → TESTED → ACCEPTED/REJECTED`, lalu `ACCEPTED → ENROLLED` saat daftar ulang.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Status pendaftar hanya nilai yang dikenal. | `CHECK` kolom `status` | Ada |
| R-03 | Gelombang dibuka hanya bila tahun ajarannya terisi. | `WAVE_YEAR_REQUIRED` | Ada |
| R-02 | Perpindahan status mengikuti urutan seleksi. | target | Belum |

## 12. Hak Akses

Izin yang dipakai: `AcademicRead`, `AcademicWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Pendaftar yang diterima menjadi siswa di `students`. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Pendaftar baru bisa membuat akun, belum mengisi data dan mengunggah berkas sendiri. | Data calon dilengkapi petugas. | P1 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `admissions` |
| Nama manifest | PPDB & PMB Online |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-students` |
| Prefix API | `/api/v1/students` |
| Prasyarat (informasi, tidak ditegakkan) | `students` |
| Peran terkait | — |
| UI web generik `/modules/admissions` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/education/screens/AdmissionPage.svelte`, `frontend/apps/web/src/lib/modules/education/screens/AdvisorsScreen.svelte` |
| Jumlah endpoint / tabel | 10 / 0 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/students/ppdb-waves` | `list_waves` | staff | AcademicRead | — | daftar `PpdbWaveRow` | — | — |
| POST | `/students/ppdb-waves` | `create_wave` | staff | AcademicWrite | CreateWaveRequest | `PpdbWaveRow` | gateway | — |
| GET | `/students/ppdb-waves/public-page` | `show_public_page` | staff | AcademicRead | — | `AdmissionPage` | — | — |
| POST | `/students/ppdb-waves/{id}/status` | `set_wave_status` | staff | AcademicWrite | WaveStatusRequest | `Value` | domain + gateway | — |
| GET | `/students/ppdb-applications` | `list_apps` | staff | AcademicRead | KeysetQuery | halaman `PpdbApplicationRow` | — | — |
| POST | `/students/ppdb-applications` | `create_app` | staff | AcademicWrite | CreateApplicationRequest | `PpdbApplicationRow` | gateway | — |
| PATCH | `/students/ppdb-applications/{id}` | `update_app` | staff | AcademicWrite | UpdateApplicationRequest | `PpdbApplicationRow` | gateway | — |
| POST | `/students/ppdb-applications/{id}/enroll` | `enroll_app` | staff | AcademicWrite | EnrollRequest | `PpdbApplicationRow` | domain + gateway | — |
| POST | `/students/ppdb-applications/{id}/fee` | `settle` | staff | AcademicWrite | SettleRequest | `PpdbApplicationRow` | domain + gateway | — |
| GET | `/students/ppdb-applications/{id}/fee-proof` | `proof` | staff | AcademicWrite + FinanceRead | path:Uuid | `MediaLinkDto` | — | — |

### A.3 DTO request

**`CreateWaveRequest`** — dipakai `POST /students/ppdb-waves`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `track` | `String` | ya | — |
| `academic_year_id` | `Option<Uuid>` | tidak | Empty: the first academic year that starts after the wave opens. |
| `opens_on` | `NaiveDate` | ya | — |
| `closes_on` | `NaiveDate` | ya | — |
| `quota` | `i32` | ya | — |
| `form_fee_minor` | `Option<i64>` | tidak | — |

**`WaveStatusRequest`** — dipakai `POST /students/ppdb-waves/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`KeysetQuery`** — dipakai `GET /students/ppdb-applications`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateApplicationRequest`** — dipakai `POST /students/ppdb-applications`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `wave_id` | `Uuid` | ya | — |
| `registration_number` | `Option<String>` | tidak | Numbered automatically when empty. |
| `nik` | `String` | ya | — |
| `full_name` | `String` | ya | — |
| `birth_date` | `NaiveDate` | ya | — |
| `gender` | `Option<String>` | tidak | — |
| `origin_school` | `Option<String>` | tidak | — |
| `study_program_id` | `Option<Uuid>` | tidak | — |
| `guardian_name` | `Option<String>` | tidak | — |
| `guardian_phone` | `Option<String>` | tidak | — |
| `test_score` | `Option<f64>` | tidak | — |
| `note` | `Option<String>` | tidak | — |

**`UpdateApplicationRequest`** — dipakai `PATCH /students/ppdb-applications/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `wave_id` | `Option<Uuid>` | tidak | — |
| `nik` | `Option<String>` | tidak | — |
| `full_name` | `Option<String>` | tidak | — |
| `birth_date` | `Option<NaiveDate>` | tidak | — |
| `gender` | `Option<Option<String>>` | tidak | — |
| `origin_school` | `Option<Option<String>>` | tidak | — |
| `guardian_name` | `Option<Option<String>>` | tidak | — |
| `guardian_phone` | `Option<Option<String>>` | tidak | — |
| `study_program_id` | `Option<Option<Uuid>>` | tidak | — |
| `test_score` | `Option<Option<f64>>` | tidak | — |
| `note` | `Option<Option<String>>` | tidak | — |
| `status` | `Option<String>` | tidak | — |

**`EnrollRequest`** — dipakai `POST /students/ppdb-applications/{id}/enroll`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `grade` | `Option<String>` | tidak | — |
| `study_group_id` | `Option<Uuid>` | tidak | — |
| `nis` | `Option<String>` | tidak | — |
| `nisn` | `Option<String>` | tidak | — |

**`SettleRequest`** — dipakai `POST /students/ppdb-applications/{id}/fee`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `decision` | `String` | ya | `PAID` or `REJECTED`. |
| `channel` | `Option<String>` | tidak | For money taken in at the school: `CASH` or `TRANSFER`. |
| `proof_file_key` | `Option<String>` | tidak | Required for a transfer the committee writes down itself. |
| `reason` | `Option<String>` | tidak | Told to the applicant; required for a rejection. |

### A.4 DTO response

- **`PpdbWaveRow`**: `id`, `name`, `track`, `academic_year_id`?, `opens_on`, `closes_on`, `quota`, `form_fee_minor`, `status`
- **`PpdbApplicationRow`**: `id`, `wave_id`, `registration_number`, `nik`, `full_name`, `birth_date`, `gender`?, `origin_school`?, `guardian_name`?, `guardian_phone`?, `study_program_id`?, `test_score`?, `note`?, `status`, `enrolled_student_id`?, `fee_status`, `form_fee_minor`, `fee_channel`?, `fee_paid_on`?, `fee_account_label`?, `fee_sender_name`?, `fee_reason`?

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `APPLICATION_INVALID` | — | — | PATCH /students/ppdb-applications/{id}; POST /students/ppdb-applications |
| `APPLICATION_NOT_ACCEPTED` | — | Pendaftar ini sudah menjadi peserta didik. | POST /students/ppdb-applications/{id}/enroll |
| `FILE_NOT_FOUND` | — | Belum ada bukti transfer yang dikirim. | GET /students/ppdb-applications/{id}/fee-proof |
| `FORM_FEE_SETTLED` | — | — | POST /students/ppdb-applications/{id}/fee |
| `GRADE_UNKNOWN` | — | Kelas '{name}' bukan tingkat kelas terdaftar; isi teks bebas ditolak. | POST /students/ppdb-applications/{id}/enroll |
| `INVALID_BIRTH_DATE` | — | Tanggal lahir harus YYYY-MM-DD. | POST /students/ppdb-applications/{id}/enroll |
| `INVALID_DATE_RANGE` | — | Tanggal tutup harus setelah atau sama dengan tanggal buka. | POST /students/ppdb-waves |
| `INVALID_ENROLLED_ON` | — | Tanggal terdaftar harus YYYY-MM-DD. | POST /students/ppdb-applications/{id}/enroll |
| `INVALID_GENDER` | — | Jenis kelamin harus L atau P. | POST /students/ppdb-applications/{id}/enroll |
| `INVALID_NIK` | BR-STU-01 | NIK harus 16 digit angka. | POST /students/ppdb-applications/{id}/enroll |
| `NOT_FOUND` | — | Gelombang tidak ditemukan. | GET /students/ppdb-applications/{id}/fee-proof; PATCH /students/ppdb-applications/{id}; POST /students/ppdb-applications/{id}/enroll; POST /students/ppdb-waves/{id}/status |
| `REASON_REQUIRED` | — | Tulis alasannya agar pendaftar tahu apa yang harus diperbaiki. | POST /students/ppdb-applications/{id}/fee |
| `STUDENT_REFERENCE_UNKNOWN` | — | Data rujukan tidak ditemukan pada ruang kerja ini. | POST /students/ppdb-applications; POST /students/ppdb-applications/{id}/enroll |
| `TRANSFER_NOT_FOUND` | — | Tidak ada bukti transfer yang menunggu diperiksa. | POST /students/ppdb-applications/{id}/fee |
| `WAVE_ENDED` | — | Tanggal tutup gelombang ini sudah lewat. Ubah tanggalnya dulu, lalu buka lagi. | POST /students/ppdb-waves/{id}/status |
| `WAVE_YEAR_REQUIRED` | — | Pilih tahun ajaran masuk di gelombang ini dulu, supaya pendaftar tahu untuk tahun ajaran mana mereka mendaftar. | POST /students/ppdb-waves/{id}/status |

### A.8 Konfigurasi UI web generik

Judul: **PPDB & PMB Online** — layar `/admissions/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `ppdb-pendaftar` |  | `ppdb_applications` | ya |
| `ppdb-gelombang` |  | `ppdb_waves` | ya |

<!-- AUTO:END -->
