# BKD Dosen — `lecturer_workload`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `lecturer_workload` |
| Nama tampil | BKD Dosen |
| Tier / kategori | Plugin / Perguruan Tinggi |
| Prefix API | `/api/v1/lppm` |
| Crate | `mod-qa` |
| Skema data | `m_lppm_activities` (milik modul induk `lppm_activities`) |
| Menu | Plugin › Perguruan Tinggi › BKD Dosen |
| Prasyarat | `lppm_activities` |
| Status implementasi | Backend dan UI web generik tersedia. |

Modul ini adalah **facet**: tabel dan handler tetap di modul induk `lppm_activities` (skema `m_lppm_activities`), tetapi menu, izin pasang, dan langganan dipisah sebagai modul sendiri. Rute di bawah prefix induk ditolak `MODULE_NOT_ENABLED` bila facet ini tidak aktif, walaupun modul induk aktif (`edutren-shared/src/facets.rs`, `module_guard`, `authorize_table_module`). Migrasi `20261210000099_module_facets.sql` mengaktifkan facet otomatis untuk lembaga yang sudah memakai modul induk. Memasang modul induk ikut memasang facet-nya; menonaktifkan atau mencopot modul induk ikut menonaktifkan atau mencopot facet-nya.

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Menyusun laporan beban kerja dosen (BKD) dari data mengajar, penelitian, dan publikasi.

**Termasuk.** Ringkasan BKD per dosen per semester.

**Tidak termasuk.** Data penelitian dan pengabdian rinci (`lppm_activities`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Ringkasan BKD | Simpan atau perbarui SKS per bidang tridharma. | Ada |
| F-02 | Hitung otomatis | SKS dari jadwal mengajar dan kegiatan LPPM. | Belum |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| lppm_bkd_summaries | `lppm_bkd_summaries` |  | — |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/lecturer_workload/lecturer-workload` (BKD dosen) | daftar + form | `lppm_bkd_summaries` |
| H-02 | `/modules/lecturer_workload/lecturer-workload-data` (Data BKD) | daftar + form | `lppm_bkd_summaries` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 upsert_bkd | `POST /lppm/bkd` | `employee_id` (wajib), `period_label` (wajib), `pendidikan_sks`, `penelitian_sks`, `pengabdian_sks`, `penunjang_sks` | `LPPM_PERIOD_INVALID`, `LPPM_EMPLOYEE_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list bkd | `AcademicRead` | `GET /lppm/bkd` | Ada (API) |
| A-02 | upsert bkd | `AcademicWrite` | `POST /lppm/bkd` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `lppm_bkd_summaries` | Ada | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Tidak ada siklus status.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Satu ringkasan per dosen per semester. | upsert `upsert_bkd` | Ada |

## 12. Hak Akses

Izin yang dipakai: `AcademicRead`, `AcademicWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Bersumber dari `lppm_activities`; pelaporan ke SISTER lewat konektor (belum ada). Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Perhitungan otomatis belum ada. | SKS diisi manual. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `lecturer_workload` |
| Nama manifest | BKD Dosen |
| Tier | Plugin |
| Kategori | Perguruan Tinggi (`HigherEducation`) |
| Crate | `mod-qa` |
| Prefix API | `/api/v1/lppm` |
| Prasyarat (informasi, tidak ditegakkan) | `lppm_activities` |
| Peran terkait | — |
| UI web generik `/modules/lecturer_workload` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 2 / 0 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/lppm/bkd` | `list_bkd` | staff | AcademicRead | KeysetQuery | halaman `BkdRow` | — | — |
| POST | `/lppm/bkd` | `upsert_bkd` | staff | AcademicWrite | UpsertBkdRequest | `BkdRow` | gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /lppm/bkd`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`UpsertBkdRequest`** — dipakai `POST /lppm/bkd`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `employee_id` | `Uuid` | ya | — |
| `period_label` | `String` | ya | — |
| `pendidikan_sks` | `Option<f64>` | tidak | — |
| `penelitian_sks` | `Option<f64>` | tidak | — |
| `pengabdian_sks` | `Option<f64>` | tidak | — |
| `penunjang_sks` | `Option<f64>` | tidak | — |

### A.4 DTO response

- **`BkdRow`**: `id`, `employee_id`, `period_label`, `pendidikan_sks`, `penelitian_sks`, `pengabdian_sks`, `penunjang_sks`, `sister_payload`, `created_at`

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `LPPM_EMPLOYEE_NOT_FOUND` | — | Dosen tidak ditemukan pada ruang kerja ini. | POST /lppm/bkd |
| `LPPM_PERIOD_INVALID` | FR-PT-04 | Periode BKD wajib diisi, maksimal 40 karakter. | POST /lppm/bkd |

### A.8 Konfigurasi UI web generik

Judul: **BKD Dosen** — layar `/lecturer_workload/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `bkd` |  | `lppm_bkd_summaries` | ya |
| `bkd-data` |  | `lppm_bkd_summaries` | ya |

<!-- AUTO:END -->
