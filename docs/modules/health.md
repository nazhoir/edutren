# Kesehatan Santri — `health`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `health` |
| Nama tampil | Kesehatan Santri |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/boarding` |
| Crate | `mod-boarding` |
| Skema data | `m_boarding` (milik modul induk `boarding`) |
| Menu | Plugin › Pendidikan › Kesehatan Santri |
| Prasyarat | `boarding` |
| Status implementasi | Backend dan UI web generik tersedia. |

Modul ini adalah **facet**: tabel dan handler tetap di modul induk `boarding` (skema `m_boarding`), tetapi menu, izin pasang, dan langganan dipisah sebagai modul sendiri. Rute di bawah prefix induk ditolak `MODULE_NOT_ENABLED` bila facet ini tidak aktif, walaupun modul induk aktif (`edutren-shared/src/facets.rs`, `module_guard`, `authorize_table_module`). Migrasi `20261210000099_module_facets.sql` mengaktifkan facet otomatis untuk lembaga yang sudah memakai modul induk. Memasang modul induk ikut memasang facet-nya; menonaktifkan atau mencopot modul induk ikut menonaktifkan atau mencopot facet-nya.

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Mencatat kunjungan poskestren/UKS dan riwayat kesehatan santri agar wali dan pengasuh tahu kondisi santri.

**Termasuk.** Kunjungan kesehatan (keluhan, tindakan, rujukan).

**Tidak termasuk.** Perizinan pulang (`permits`) dan pengasuhan asrama lain (`boarding`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Kunjungan poskestren | Siswa, tanggal, keluhan, tindakan. | Ada |
| F-02 | Kabar sakit ke wali | Wali menerima kabar ketika santri berobat. | Belum |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| edu_health_visits | `edu_health_visits` |  | — |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/health/health-visits` (Poskestren) | daftar + form | `edu_health_visits` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_health | `POST /boarding/health-visits` | `student_id` (wajib), `complaint` (wajib), `treatment`, `referred` | `BOARDING_COMPLAINT_INVALID`, `BOARDING_STUDENT_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list health | `AcademicRead` | `GET /boarding/health-visits` | Ada (API) |
| A-02 | create health | `AcademicWrite` | `POST /boarding/health-visits` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `edu_health_visits` | Ada | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Kunjungan dicatat sekali; tidak ada siklus status.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Data kesehatan hanya terlihat oleh petugas yang berwenang. | izin `AcademicRead` + cakupan lembaga (RLS) | Ada |

## 12. Hak Akses

Izin yang dipakai: `AcademicRead`, `AcademicWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Data kesehatan termasuk data sensitif dan hanya dibaca petugas berizin. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Notifikasi ke wali belum ada. | Wali tidak tahu santri sakit. | P1 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `health` |
| Nama manifest | Kesehatan Santri |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-boarding` |
| Prefix API | `/api/v1/boarding` |
| Prasyarat (informasi, tidak ditegakkan) | `boarding` |
| Peran terkait | — |
| UI web generik `/modules/health` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/education/screens/boarding/HalaqahMembers.svelte` |
| Jumlah endpoint / tabel | 2 / 0 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/boarding/health-visits` | `list_health` | staff | AcademicRead | KeysetQuery | halaman `HealthRow` | — | — |
| POST | `/boarding/health-visits` | `create_health` | staff | AcademicWrite | CreateHealthVisitRequest | `HealthRow` | gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /boarding/health-visits`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateHealthVisitRequest`** — dipakai `POST /boarding/health-visits`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `complaint` | `String` | ya | — |
| `treatment` | `Option<String>` | tidak | — |
| `referred` | `bool` | tidak | — |
| `visited_at` | `Option<String>` | tidak | — |

### A.4 DTO response

- **`HealthRow`**: `id`, `student_id`, `complaint`, `treatment`?, `referred`, `visited_at`

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `BOARDING_COMPLAINT_INVALID` | FR-EDU-13 | Keluhan wajib diisi, maksimal 200 karakter. | POST /boarding/health-visits |
| `BOARDING_STUDENT_NOT_FOUND` | — | Santri tidak ditemukan pada ruang kerja ini. | POST /boarding/health-visits |

### A.8 Konfigurasi UI web generik

Judul: **Kesehatan Santri** — layar `/health/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `kesehatan` |  | `edu_health_visits` | ya |

<!-- AUTO:END -->
