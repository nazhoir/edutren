# Tahfidz & Hafalan — `tahfidz`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `tahfidz` |
| Nama tampil | Tahfidz & Hafalan |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/boarding`, `/api/v1/portal/boarding` (portal) |
| Crate | `mod-boarding` |
| Skema data | `m_boarding` (milik modul induk `boarding`) |
| Menu | Plugin › Pendidikan › Tahfidz & Hafalan |
| Prasyarat | `boarding` |
| Status implementasi | Backend dan UI web generik tersedia. |

Modul ini adalah **facet**: tabel dan handler tetap di modul induk `boarding` (skema `m_boarding`), tetapi menu, izin pasang, dan langganan dipisah sebagai modul sendiri. Rute di bawah prefix induk ditolak `MODULE_NOT_ENABLED` bila facet ini tidak aktif, walaupun modul induk aktif (`edutren-shared/src/facets.rs`, `module_guard`, `authorize_table_module`). Migrasi `20261210000099_module_facets.sql` mengaktifkan facet otomatis untuk lembaga yang sudah memakai modul induk. Memasang modul induk ikut memasang facet-nya; menonaktifkan atau mencopot modul induk ikut menonaktifkan atau mencopot facet-nya.

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Memantau setoran hafalan, halaqah, murajaah, dan target juz santri.

**Termasuk.** Setoran hafalan, halaqah dan anggotanya, ujian tahfidz, setoran saya di portal.

**Tidak termasuk.** Perizinan dan kesehatan (`permits`, `health`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Setoran | Surah/ayat, jenis setoran, nilai. | Ada |
| F-02 | Halaqah | Kelompok halaqah dan pembimbing. | Ada |
| F-03 | Portal | Santri/wali melihat setoran. | Ada |
| F-04 | Target juz | Target per santri per semester. | Belum |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| edu_tahfidz_logs | `edu_tahfidz_logs` |  | — |
| pst_tahfidz_exams | `pst_tahfidz_exams` |  | — |
| pst_halaqahs | `pst_halaqahs` |  | `ACTIVE`, `INACTIVE` |
| pst_halaqah_members | `pst_halaqah_members` |  | — |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/tahfidz/memorization` (Rekap hafalan) | daftar + form | `edu_tahfidz_logs` |
| H-02 | `/modules/tahfidz/halaqah` (Halaqah) | daftar + form | `pst_halaqahs` |
| H-03 | `/modules/tahfidz/halaqah-members` (Anggota halaqah) | daftar + form | `pst_halaqah_members` |
| H-04 | `/modules/tahfidz/recitations` (Setoran tahfidz) | daftar + form | `edu_tahfidz_logs` |
| H-05 | `/modules/tahfidz/memorization-exams` (Ujian tahfidz & syahadah) | daftar + form | `pst_tahfidz_exams` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_tahfidz | `POST /boarding/tahfidz` | `student_id` (wajib), `surah` (wajib), `ayah_from` (wajib), `ayah_to` (wajib), `grade` (wajib), `note`, `recorded_on` | `BOARDING_SURAH_INVALID`, `BOARDING_AYAH_INVALID`, `BOARDING_STUDENT_NOT_FOUND` | Ada (API) |
| FM-02 create_halaqah | `POST /boarding/halaqahs` | `name` (wajib), `teacher_employee_id`, `schedule_label` | — | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list tahfidz | `AcademicRead` | `GET /boarding/tahfidz` | Ada (API) |
| A-02 | create tahfidz | `AcademicWrite` | `POST /boarding/tahfidz` | Ada (API) |
| A-03 | list halaqahs | `AcademicRead` | `GET /boarding/halaqahs` | Ada (API) |
| A-04 | create halaqah | `AcademicWrite` | `POST /boarding/halaqahs` | Ada (API) |
| A-05 | portal tahfidz | terautentikasi (portal, data milik sendiri) | `GET /portal/boarding/tahfidz` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `edu_tahfidz_logs` | Ada | Ada | — | Belum (arsip lewat status) |
| `pst_tahfidz_exams` | — | Ada | — | Belum (arsip lewat status) |
| `pst_halaqahs` | — | Ada | — | Belum (arsip lewat status) |
| `pst_halaqah_members` | — | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Setoran tidak memiliki siklus status.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Setoran dicatat oleh pembimbing. | izin `AcademicWrite` | Ada |

## 12. Hak Akses

Izin yang dipakai: `AcademicRead`, `AcademicWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.
 Rute portal hanya mengembalikan data milik pengguna atau anak walinya.

## 13. Integrasi, Audit, dan Notifikasi

Notifikasi (target): wali menerima ringkasan setoran pekanan. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Target juz belum ada. | Kemajuan tidak dibandingkan target. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `tahfidz` |
| Nama manifest | Tahfidz & Hafalan |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-boarding` |
| Prefix API | `/api/v1/boarding` |
| Prasyarat (informasi, tidak ditegakkan) | `boarding` |
| Peran terkait | — |
| UI web generik `/modules/tahfidz` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 5 / 0 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/boarding/tahfidz` | `list_tahfidz` | staff | AcademicRead | KeysetQuery | halaman `TahfidzRow` | — | — |
| POST | `/boarding/tahfidz` | `create_tahfidz` | staff | AcademicWrite | CreateTahfidzRequest | `TahfidzRow` | gateway | — |
| GET | `/boarding/halaqahs` | `list_halaqahs` | staff | AcademicRead | — | daftar `HalaqahRow` | — | — |
| POST | `/boarding/halaqahs` | `create_halaqah` | staff | AcademicWrite | CreateHalaqahRequest | `HalaqahRow` | gateway | — |
| GET | `/portal/boarding/tahfidz` | `portal_tahfidz` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | halaman `Value` | — | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /boarding/tahfidz`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateTahfidzRequest`** — dipakai `POST /boarding/tahfidz`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `surah` | `String` | ya | — |
| `ayah_from` | `i16` | ya | — |
| `ayah_to` | `i16` | ya | — |
| `grade` | `String` | ya | — |
| `note` | `Option<String>` | tidak | — |
| `recorded_on` | `Option<String>` | tidak | — |

**`CreateHalaqahRequest`** — dipakai `POST /boarding/halaqahs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `teacher_employee_id` | `Option<Uuid>` | tidak | — |
| `schedule_label` | `Option<String>` | tidak | — |

### A.4 DTO response

- **`TahfidzRow`**: `id`, `student_id`, `surah`, `ayah_from`, `ayah_to`, `grade`, `note`?, `recorded_on`, `created_at`
- **`HalaqahRow`**: `id`, `name`, `teacher_employee_id`?, `schedule_label`?, `status`

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `BOARDING_AYAH_INVALID` | FR-EDU-13 | Rentang ayat tidak valid. | POST /boarding/tahfidz |
| `BOARDING_STUDENT_NOT_FOUND` | — | Santri tidak ditemukan pada ruang kerja ini. | POST /boarding/tahfidz |
| `BOARDING_SURAH_INVALID` | FR-EDU-13 | Surah wajib diisi, maksimal 60 karakter. | POST /boarding/tahfidz |

### A.8 Konfigurasi UI web generik

Judul: **Tahfidz & Hafalan** — layar `/tahfidz/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `tahfidz` |  | `edu_tahfidz_logs` | ya |
| `halaqah` |  | `pst_halaqahs` | ya |
| `anggota-halaqah` |  | `pst_halaqah_members` | ya |
| `setoran` |  | `edu_tahfidz_logs` | ya |
| `ujian-tahfidz` |  | `pst_tahfidz_exams` | ya |

<!-- AUTO:END -->
