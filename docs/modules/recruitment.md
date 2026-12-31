# Rekrutmen — `recruitment`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `recruitment` |
| Nama tampil | Rekrutmen |
| Tier / kategori | Plugin / SDM |
| Prefix API | `/api/v1/recruitment` |
| Crate | `mod-recruitment` |
| Rute web | `/modules/recruitment` (kanban/daftar), `/modules/recruitment/{id}` (target), lowongan publik (target) |
| Menu | Plugin › SDM › Rekrutmen |
| Prasyarat (informasi) | `employees` |
| Status implementasi | Backend: pelamar (biodata lengkap opsional), pindah tahap, konversi 1 klik ke pegawai. UI web: generik (form + Ubah Tahap + Jadikan Pegawai). Mobile: — |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Pipeline rekrutmen GTK (kanban) dari lamaran sampai diterima, lalu konversi 1 klik
menjadi pegawai tanpa mengetik ulang biodata dan ijazah.

**Termasuk.** Lowongan, pelamar, tahapan, catatan wawancara, berkas CV/ijazah, konversi ke `employees`.

**Tidak termasuk.** SK & penugasan (`employees`), gaji (`payroll`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Data pelamar | Nama & posisi wajib; NIK, TTL, jenis kelamin, status kawin, pendidikan, ijazah opsional saat melamar. | Ada | FR-HR-02 |
| F-02 | Kanban tahap | APPLIED → SCREENING → INTERVIEW → OFFER → HIRED / REJECTED. | Ada | FR-HR-02 |
| F-03 | Konversi ke pegawai | Membuat pegawai lewat `mod_employees::issue_employee` dengan validasi BR-HR-01/BR-REC-01, menandai `HIRED` dan `converted_employee_id`. | Ada | BR-REC-01 |
| F-04 | Lowongan | Posisi, unit, kuota, periode buka, deskripsi; halaman publik. | Belum | — |
| F-05 | Formulir lamaran publik | Pelamar mengisi sendiri + unggah CV/ijazah. | Belum | — |
| F-06 | Catatan & penilaian wawancara | Skor dan catatan per tahap, pewawancara. | Belum | — |
| F-07 | Detail pelamar | Biodata, berkas, riwayat tahap. | Belum | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Pelamar | `mod_applicants` | — (target: unik NIK per lowongan) | `stage`: `APPLIED`, `SCREENING`, `INTERVIEW`, `OFFER`, `HIRED`, `REJECTED` |
| Lowongan (target) | `mod_job_openings` | — | `DRAFT → OPEN → CLOSED` |

Relasi: `mod_applicants.converted_employee_id` → `mod_employees`; `person_id` → `core_persons`.

```mermaid
erDiagram
    mod_applicants }o--o| mod_employees : converted_employee_id
    core_persons ||--o{ mod_applicants : person_id
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/recruitment` | custom (kanban per tahap) + tampilan daftar | `HrRead` | Sebagian (tabel generik) |
| H-02 | `/modules/recruitment/{id}` | detail | `HrRead` | Belum |
| H-03 | `/modules/recruitment/lowongan` (target, view belum ada di konfigurasi) | list + form | `HrRead` | Belum |
| H-04 | `/karier/<slug-lembaga>` (target, belum ada di kode) | form publik | publik | Belum |

**H-01:** kolom kanban = tahap; kartu: nama, posisi, sumber, tanggal; seret kartu = pindah tahap
(dengan konfirmasi untuk HIRED/REJECTED); filter lowongan/posisi; tombol **Jadikan Pegawai** pada kartu
OFFER/HIRED. Kondisi kode: tabel (nama, posisi, tahap, ID pegawai hasil konversi).

## 6. Form dan Input

### FM-01 Tambah Pelamar — `POST /recruitment`
| Label | Field | Input | Wajib | Validasi | Status |
|---|---|---|---|---|---|
| Nama lengkap | `full_name` | teks | ya | `APPLICANT_INCOMPLETE` | Ada |
| Posisi | `position` | pilihan lowongan (target) / teks | ya | `APPLICANT_INCOMPLETE` | Ada (teks) |
| E-mail, HP | `email`, `phone` | teks | tidak | format | Ada |
| NIK | `nik` | teks 16 digit | wajib saat konversi | `CONVERSION_NIK_REQUIRED` (BR-REC-01) | Ada |
| Tanggal & tempat lahir | `birth_date`, `birth_place` | tanggal, teks | wajib saat konversi | `CONVERSION_BIRTH_DATE_REQUIRED`, `CONVERSION_BIRTH_PLACE_REQUIRED` | Ada (API) / Sebagian (UI tanpa tempat lahir) |
| Jenis kelamin, status kawin, pasangan | `gender`, `marital_status`, `spouse_name` | pilihan, teks | wajib saat konversi (jenis kelamin) | `CONVERSION_GENDER_REQUIRED` | Ada (API) / Belum (UI) |
| Pendidikan terakhir, nomor & berkas ijazah, ijazah SD | `highest_education`, `diploma_number`, `diploma_key`, `sd_diploma_key` | teks, `FileUploader` | wajib saat konversi | `CONVERSION_EDUCATION_REQUIRED` + BR-HR-01 | Ada (API) / Belum (UI) |
| Sumber | `source` | pilihan (situs, rujukan, iklan) | tidak | — | Ada |

### FM-02 Pindah Tahap — `POST /recruitment/{id}/stage`: Tahap (`stage`, pilihan 6 nilai; `INVALID_STAGE`), Catatan (target).

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Konfirmasi | Endpoint | Status |
|---|---|---|---|---|---|
| A-01 | Lihat pelamar | `HrRead` | — | `GET /recruitment` | Ada (tanpa izin baca khusus) |
| A-02 | Tambah pelamar | `HrWrite` | — | `POST /recruitment` | Ada |
| A-03 | Ubah tahap | `HrWrite` | ya untuk HIRED/REJECTED | `POST /recruitment/{id}/stage` | Ada |
| A-04 | Jadikan pegawai | `HrWrite` | ya: tampilkan ringkasan biodata yang akan disalin | `POST /recruitment/{id}/convert` | Ada |
| A-05 | Ubah biodata pelamar | `HrWrite` | — | target `PATCH /recruitment/{id}` | Belum |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Tolak massal | Pelamar terpilih → REJECTED + notifikasi. | Belum |
| B-02 | Ekspor pelamar | Per lowongan/tahap. | Belum |
| B-03 | Impor pelamar | CSV dari formulir eksternal. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Pelamar | Ada | Ada | Belum | tahap Ada; biodata Belum | arsip Belum (hapus Tidak boleh setelah HIRED) |

## 10. Alur Status

```mermaid
stateDiagram-v2
    [*] --> APPLIED
    APPLIED --> SCREENING
    SCREENING --> INTERVIEW
    INTERVIEW --> OFFER
    OFFER --> HIRED: konversi ke pegawai
    APPLIED --> REJECTED
    SCREENING --> REJECTED
    INTERVIEW --> REJECTED
    OFFER --> REJECTED
```

Kondisi kode: tahap boleh berpindah ke nilai mana pun (tanpa aturan urutan); konversi dari tahap
apa pun menetapkan `HIRED` (G-02).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Nama dan posisi wajib. | `APPLICANT_INCOMPLETE` | Ada |
| R-02 | Tahap valid. | `INVALID_STAGE` | Ada |
| R-03 | Konversi wajib NIK 16 digit, tanggal & tempat lahir, jenis kelamin, pendidikan. | `CONVERSION_*` (BR-REC-01, BR-HR-01) | Ada |
| R-04 | Pelamar hanya dikonversi sekali. | `ALREADY_CONVERTED` | Ada |
| R-05 | Konversi hanya dari tahap OFFER/HIRED. | target | Belum |

## 12. Hak Akses

Lihat `HrRead` (target; kode hanya login). Tulis `HrWrite` (ADMIN, HR/SDM). Target: pewawancara
melihat pelamar yang ditugaskan.

## 13. Integrasi, Audit, dan Notifikasi

`employees` (konversi; status pegawai mengikuti mode lembaga, `PENDING_SK` di MANAGED). Audit gateway.
Notifikasi (target): pelamar — perubahan tahap; HR — lamaran baru.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI tidak memuat field wajib konversi (tempat lahir, jenis kelamin, ijazah). | Konversi dari web gagal validasi. | P1 | T-111 |
| G-02 | Tahap tanpa aturan urutan; konversi dari tahap mana pun. | Pipeline tidak terkendali. | P2 | — |
| G-03 | Lowongan, formulir publik, detail, wawancara belum ada. | Rekrutmen di luar sistem. | P2 | — |
| G-04 | Data pelamar (NIK, kontak) terbaca semua pengguna login. | Privasi pelamar. | P1 | §10 standar |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `recruitment` |
| Nama manifest | Rekrutmen |
| Tier | Plugin |
| Kategori | SDM (`HumanResources`) |
| Crate | `mod-recruitment` |
| Prefix API | `/api/v1/recruitment` |
| Prasyarat (informasi, tidak ditegakkan) | `employees` |
| Peran terkait | — |
| UI web generik `/modules/recruitment` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 4 / 1 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/recruitment` | `list` | staff | HrRead + HrWrite | KeysetQuery | halaman `ApplicantRow` | — | — |
| POST | `/recruitment` | `create` | staff | HrWrite | ApplicantRequest | `ApplicantRow` | gateway | — |
| POST | `/recruitment/{id}/stage` | `move_stage` | staff | HrWrite | StageRequest | `ApplicantRow` | gateway | — |
| POST | `/recruitment/{id}/convert` | `convert` | staff | HrWrite | path:Uuid | `Value` | gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /recruitment`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`ApplicantRequest`** — dipakai `POST /recruitment`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `full_name` | `String` | ya | — |
| `email` | `Option<String>` | tidak | — |
| `phone` | `Option<String>` | tidak | — |
| `position` | `String` | ya | — |
| `nik` | `Option<String>` | tidak | — |
| `birth_date` | `Option<String>` | tidak | — |
| `birth_place` | `Option<String>` | tidak | — |
| `gender` | `Option<String>` | tidak | — |
| `marital_status` | `Option<String>` | tidak | — |
| `spouse_name` | `Option<String>` | tidak | — |
| `highest_education` | `Option<String>` | tidak | — |
| `last_school_name` | `Option<String>` | tidak | School or university of `highest_education`. |
| `diploma_number` | `Option<String>` | tidak | — |
| `diploma_key` | `Option<String>` | tidak | — |
| `sd_diploma_key` | `Option<String>` | tidak | — |
| `source` | `Option<String>` | tidak | — |

**`StageRequest`** — dipakai `POST /recruitment/{id}/stage`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `stage` | `String` | ya | — |

### A.4 DTO response

- **`ApplicantRow`**: `id`, `full_name`, `email`?, `phone`?, `position`, `stage`, `source`?, `converted_employee_id`?, `created_at`

### A.5 Tabel dan kolom

**`mod_applicants`** — migrasi `20261205000001_fase3_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `full_name` | `VARCHAR(200)` | ya | — | — | — |
| `email` | `VARCHAR(200)` | tidak | — | — | — |
| `phone` | `VARCHAR(25)` | tidak | — | — | — |
| `position` | `VARCHAR(120)` | ya | — | — | — |
| `nik` | `VARCHAR(20)` | tidak | — | — | — |
| `birth_date` | `DATE` | tidak | — | — | — |
| `stage` | `VARCHAR(30)` | ya | 'APPLIED' | `APPLIED`, `SCREENING`, `INTERVIEW`, `OFFER`, `HIRED`, `REJECTED` | — |
| `source` | `VARCHAR(60)` | tidak | — | — | — |
| `converted_employee_id` | `UUID` | tidak | — | — | `mod_employees` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `birth_place` | `VARCHAR(100)` | tidak | — | — | — |
| `gender` | `CHAR(1)` | tidak | — | — | — |
| `marital_status` | `VARCHAR(20)` | tidak | — | — | — |
| `spouse_name` | `VARCHAR(200)` | tidak | — | — | — |
| `highest_education` | `VARCHAR(40)` | tidak | — | — | — |
| `diploma_number` | `TEXT` | tidak | — | — | — |
| `diploma_key` | `TEXT` | tidak | — | — | — |
| `sd_diploma_key` | `TEXT` | tidak | — | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |
| `last_school_name` | `VARCHAR(200)` | tidak | — | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_applicants.converted_employee_id` | `mod_employees` | `employees` | ya |
| `mod_applicants.person_id` | `core_persons` | `core` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ALREADY_CONVERTED` | — | Pelamar sudah menjadi pegawai. | POST /recruitment/{id}/convert |
| `APPLICANT_INCOMPLETE` | — | Nama dan posisi wajib diisi. | POST /recruitment |
| `APPLICANT_NOT_FOUND` | — | Pelamar tidak ditemukan. | POST /recruitment; POST /recruitment/{id}/convert; POST /recruitment/{id}/stage |
| `CONVERSION_BIRTH_DATE_REQUIRED` | BR-REC-01 | Tanggal lahir pelamar wajib diisi sebelum dikonversi. | POST /recruitment/{id}/convert |
| `CONVERSION_BIRTH_PLACE_REQUIRED` | BR-HR-01 | Tempat lahir pelamar wajib diisi sebelum konversi. | POST /recruitment/{id}/convert |
| `CONVERSION_EDUCATION_REQUIRED` | BR-HR-01 | Pendidikan terakhir pelamar wajib diisi sebelum konversi. | POST /recruitment/{id}/convert |
| `CONVERSION_GENDER_REQUIRED` | BR-HR-01 | Jenis kelamin pelamar wajib diisi sebelum konversi. | POST /recruitment/{id}/convert |
| `CONVERSION_NIK_REQUIRED` | BR-REC-01 | NIK pelamar wajib diisi dan berupa 16 digit angka sebelum dikonversi. | POST /recruitment/{id}/convert |
| `INVALID_STAGE` | — | Tahap kanban tidak dikenali. | POST /recruitment/{id}/stage |

### A.8 Konfigurasi UI web generik

Judul: **Rekrutmen** — layar `/recruitment/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `pipeline` | Papan pelamar | `mod_applicants` | ya |
| `pelamar` | Daftar pelamar | `mod_applicants` | ya |

<!-- AUTO:END -->
