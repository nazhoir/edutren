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
| F-02 | Halaqah | Kelompok halaqah, pembimbing, dan anggotanya (**Atur anggota**). | Ada |
| F-03 | Portal | Santri/wali melihat setoran. | Ada |
| F-04 | Target juz | Target per santri per semester. | Belum |
| F-05 | Ujian tahfidz | Juz, penguji, nilai kelancaran, tajwid, fashahah; total dihitung server; nomor syahadah. | Ada |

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
| FM-03 ujian tahfidz | `POST /boarding/tahfidz-exams`, `PATCH /boarding/tahfidz-exams/{id}` | `student_id` (wajib), `juz` (wajib, 1–30), `examined_on` (wajib), `examiner_employee_id`, `fluency_score`, `tajwid_score`, `fashahah_score`, `result` (`PENDING`, `PASSED`, `RETRY`), `certificate_number` | `BOARDING_JUZ_INVALID`, `BOARDING_SCORE_INVALID`, `BOARDING_EXAM_SCORES_MISSING`, `BOARDING_CERTIFICATE_NOT_PASSED`, `DUPLICATE_VALUE` | Ada |
| FM-04 anggota halaqah | `POST /boarding/halaqah-members`, `PATCH /boarding/halaqah-members/{id}` | `halaqah_id` (wajib), `student_id` (wajib), `joined_on` | `BOARDING_HALAQAH_NOT_FOUND`, `BOARDING_STUDENT_NOT_FOUND`, `DUPLICATE_VALUE` | Ada |
| FM-05 atur anggota | `PATCH /boarding/halaqahs/{id}/members` | `add[]`, `remove[]` (id santri) | `BOARDING_MEMBERS_INVALID`, `BOARDING_HALAQAH_NOT_FOUND` | Ada |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list tahfidz | `AcademicRead` | `GET /boarding/tahfidz` | Ada (API) |
| A-02 | create tahfidz | `AcademicWrite` | `POST /boarding/tahfidz` | Ada (API) |
| A-03 | list halaqahs | `AcademicRead` | `GET /boarding/halaqahs` | Ada (API) |
| A-04 | create halaqah | `AcademicWrite` | `POST /boarding/halaqahs` | Ada (API) |
| A-05 | portal tahfidz | terautentikasi (portal, data milik sendiri) | `GET /portal/boarding/tahfidz` | Ada (API) |
| A-06 | Ujian: daftar, detail | `AcademicRead` | `GET /boarding/tahfidz-exams`, `GET /boarding/tahfidz-exams/{id}` | Ada |
| A-07 | Ujian: tambah, ubah, hapus | `AcademicWrite` | `POST /boarding/tahfidz-exams`, `PATCH /boarding/tahfidz-exams/{id}`, `DELETE /boarding/tahfidz-exams/{id}` | Ada |
| A-08 | Anggota halaqah: daftar, detail | `AcademicRead` | `GET /boarding/halaqah-members`, `GET /boarding/halaqah-members/{id}` | Ada |
| A-09 | Anggota halaqah: tambah, ubah, hapus | `AcademicWrite` | `POST /boarding/halaqah-members`, `PATCH /boarding/halaqah-members/{id}`, `DELETE /boarding/halaqah-members/{id}` | Ada |
| A-10 | **Atur anggota** satu halaqah | `AcademicRead` / `AcademicWrite` | `GET /boarding/halaqahs/{id}/roster`, `PATCH /boarding/halaqahs/{id}/members` | Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Atur anggota halaqah | Centang santri dari satu dialog; hanya perubahan yang dikirim. Santri yang sudah ikut halaqah lain ditandai. | Ada |

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `edu_tahfidz_logs` | Ada | Ada | — | Belum (arsip lewat status) |
| `pst_tahfidz_exams` | Ada | Ada | Ada | hapus Ada |
| `pst_halaqahs` | — | Ada | — | Belum (arsip lewat status) |
| `pst_halaqah_members` | Ada | Ada | Ada | hapus Ada |

## 10. Alur Status

Setoran tidak memiliki siklus status.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Setoran dicatat oleh pembimbing. | izin `AcademicWrite` | Ada |
| R-02 | Total nilai ujian = kelancaran 50%, tajwid 30%, fashahah 20%. | dihitung server | Ada |
| R-03 | Hasil lulus atau mengulang membutuhkan ketiga nilai; nomor syahadah hanya untuk yang lulus dan unik. | `BOARDING_EXAM_SCORES_MISSING`, `BOARDING_CERTIFICATE_NOT_PASSED`, `DUPLICATE_VALUE` | Ada |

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

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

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
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/education/screens/boarding/HalaqahMembers.svelte` |
| Jumlah endpoint / tabel | 17 / 0 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/boarding/tahfidz` | `list_tahfidz` | staff | AcademicRead | KeysetQuery | halaman `TahfidzRow` | — | — |
| POST | `/boarding/tahfidz` | `create_tahfidz` | staff | AcademicWrite | CreateTahfidzRequest | `TahfidzRow` | gateway | — |
| GET | `/boarding/halaqahs` | `list_halaqahs` | staff | AcademicRead | — | daftar `HalaqahRow` | — | — |
| POST | `/boarding/halaqahs` | `create_halaqah` | staff | AcademicWrite | CreateHalaqahRequest | `HalaqahRow` | gateway | — |
| GET | `/boarding/tahfidz-exams` | `list_tahfidz_exams` | staff | AcademicRead | ListQuery | halaman `Value` | — | — |
| POST | `/boarding/tahfidz-exams` | `create_tahfidz_exam` | staff | AcademicWrite | TahfidzExamRequest | `Value` | gateway | — |
| GET | `/boarding/tahfidz-exams/{id}` | `show_tahfidz_exam` | staff | AcademicRead | path:Uuid | `Value` | — | — |
| PATCH | `/boarding/tahfidz-exams/{id}` | `update_tahfidz_exam` | staff | AcademicWrite | TahfidzExamRequest | `Value` | gateway | — |
| DELETE | `/boarding/tahfidz-exams/{id}` | `delete_tahfidz_exam` | staff | AcademicWrite | path:Uuid | `Value` | gateway | — |
| GET | `/boarding/halaqah-members` | `list_halaqah_members` | staff | AcademicRead | ListQuery | halaman `Value` | — | — |
| POST | `/boarding/halaqah-members` | `create_halaqah_member` | staff | AcademicWrite | HalaqahMemberRequest | `Value` | gateway | — |
| GET | `/boarding/halaqah-members/{id}` | `show_halaqah_member` | staff | AcademicRead | path:Uuid | `Value` | — | — |
| PATCH | `/boarding/halaqah-members/{id}` | `update_halaqah_member` | staff | AcademicWrite | HalaqahMemberRequest | `Value` | gateway | — |
| DELETE | `/boarding/halaqah-members/{id}` | `delete_halaqah_member` | staff | AcademicWrite | path:Uuid | `Value` | gateway | — |
| GET | `/boarding/halaqahs/{id}/roster` | `show_halaqah_roster` | staff | AcademicRead | path:Uuid | `HalaqahRoster` | — | — |
| PATCH | `/boarding/halaqahs/{id}/members` | `save_halaqah_members` | staff | AcademicWrite | HalaqahMemberChanges | `HalaqahRoster` | gateway | — |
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
| `kind` | `Option<String>` | tidak | — |
| `juz` | `Option<i16>` | tidak | — |
| `halaqah_id` | `Option<Uuid>` | tidak | — |

**`CreateHalaqahRequest`** — dipakai `POST /boarding/halaqahs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `teacher_employee_id` | `Option<Uuid>` | tidak | — |
| `schedule_label` | `Option<String>` | tidak | — |

**`ListQuery`** — dipakai `GET /boarding/tahfidz-exams`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `q` | `Option<String>` | tidak | — |
| `sort` | `Option<String>` | tidak | — |
| `dir` | `Option<String>` | tidak | — |
| `archived` | `Option<bool>` | tidak | — |
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`TahfidzExamRequest`** — dipakai `POST /boarding/tahfidz-exams`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `juz` | `i16` | ya | — |
| `examined_on` | `NaiveDate` | ya | — |
| `examiner_employee_id` | `Option<Uuid>` | tidak | — |
| `fluency_score` | `Option<f64>` | tidak | — |
| `tajwid_score` | `Option<f64>` | tidak | — |
| `fashahah_score` | `Option<f64>` | tidak | — |
| `result` | `Option<String>` | tidak | — |
| `certificate_number` | `Option<String>` | tidak | — |

**`HalaqahMemberRequest`** — dipakai `POST /boarding/halaqah-members`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `halaqah_id` | `Uuid` | ya | — |
| `student_id` | `Uuid` | ya | — |
| `joined_on` | `Option<NaiveDate>` | tidak | — |

**`HalaqahMemberChanges`** — dipakai `PATCH /boarding/halaqahs/{id}/members`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

### A.4 DTO response

- **`TahfidzRow`**: `id`, `student_id`, `surah`, `ayah_from`, `ayah_to`, `grade`, `note`?, `recorded_on`, `created_at`, `kind`?, `juz`?, `halaqah_id`?
- **`HalaqahRow`**: `period_id`?, `id`, `name`, `teacher_employee_id`?, `schedule_label`?, `status`

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `BOARDING_AYAH_INVALID` | FR-EDU-13 | Rentang ayat tidak valid. | POST /boarding/tahfidz |
| `BOARDING_HALAQAH_NOT_FOUND` | — | Halaqah tidak ditemukan pada ruang kerja ini. | GET /boarding/halaqahs/{id}/roster; PATCH /boarding/halaqahs/{id}/members |
| `BOARDING_MEMBERS_INVALID` | — | Kirim 1 sampai {MAX_CHANGES} perubahan dalam satu kali simpan. | PATCH /boarding/halaqahs/{id}/members |
| `BOARDING_STUDENT_NOT_FOUND` | — | Santri tidak ditemukan pada ruang kerja ini. | PATCH /boarding/halaqahs/{id}/members; POST /boarding/tahfidz |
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
