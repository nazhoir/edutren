# LPPM & Kegiatan Kampus — `lppm_activities`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `lppm_activities` |
| Nama tampil | LPPM & Kegiatan |
| Tier / kategori | Plugin / Perguruan Tinggi |
| Prefix API | `/api/v1/lppm` |
| Crate | `mod-qa` (`lppm_router`, berbagi crate dengan `quality_assurance`) |
| Rute web | `/modules/lppm_activities` (target) |
| Menu | Plugin › Perguruan Tinggi › LPPM |
| Prasyarat (informasi) | `employees` |
| Status implementasi | Backend: hibah penelitian/PKM + status, luaran/HKI, ringkasan BKD dosen (upsert), kegiatan kampus (bukti, standar SPMI). UI web: **belum ada**. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Pengelolaan penelitian & pengabdian (hibah, kontrak, monev, luaran), Beban Kerja Dosen (BKD),
dan pelaporan kegiatan kampus yang dapat dijadikan bukti SPMI.

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Hibah | Judul, skema (PENELITIAN/PKM), ketua (pegawai), anggota, anggaran, periode. | Ada | FR-PT-05 |
| F-02 | Siklus hibah | PROPOSED → REVIEWED → APPROVED → CONTRACTED → MONEV → CLOSED / REJECTED, catatan review. | Ada (tanpa aturan transisi) | FR-PT-05 |
| F-03 | Luaran/HKI | Publikasi/buku/paten/HKI, identifier (DOI/no. HKI), bukti. | Ada | FR-PT-05 |
| F-04 | BKD | SKS pendidikan, penelitian, pengabdian, penunjang per dosen per periode (upsert). | Ada | FR-PT-05 |
| F-05 | Kegiatan kampus | Judul, tanggal, anggaran, foto, standar SPMI sebagai bukti; PROPOSED → APPROVED → DONE. | Ada | FR-PT-04 |
| F-06 | Anggaran dalam sen | Anggaran sebagai `BIGINT *_minor`, bukan `f64`. | Belum (`budget: f64` ↔ `NUMERIC(14,2)`) | GUIDELINE §5 (uang), K-20 |
| F-07 | Kontrak & laporan | Unggah kontrak, laporan kemajuan/akhir. | Belum (kolom ada, endpoint tidak) | — |
| F-08 | Sinkron SISTER | Payload BKD ke SISTER. | Belum (kolom `sister_payload`) | — |
| F-09 | Persetujuan kegiatan | Kegiatan lewat `approvals`. | Belum (kolom `approval_id`, tanpa alur) | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Hibah | `lppm_grants` | — | 7 status (lihat 10) |
| Luaran/HKI | `lppm_outputs_hki` | — | `output_type` 4 nilai |
| Ringkasan BKD | `lppm_bkd_summaries` | unik `(scope_id, employee_id, period_label)` | — |
| Kegiatan kampus | `lppm_campus_activities` | — | `PROPOSED`, `APPROVED`, `DONE` |

Relasi: luaran → hibah (opsional); kegiatan → `qa_spmi_standards` (`evidence_standard_id`, lintas modul
`quality_assurance`); ketua hibah & BKD → pegawai (`leader_employee_id`, `employee_id` tanpa FK).

```mermaid
erDiagram
    lppm_grants ||--o{ lppm_outputs_hki : luaran
    qa_spmi_standards ||--o{ lppm_campus_activities : bukti
```

## 5. Halaman dan UI

Semua **Belum**.

| ID | Rute web | Jenis | Izin lihat |
|---|---|---|---|
| H-01 | `/modules/lppm_activities` | dashboard (hibah per status, luaran tahun ini) | `AcademicRead` |
| H-02 | `/modules/lppm_activities/research-grants` | list + detail (anggota, status, luaran, kontrak) | `AcademicRead` |
| H-03 | `/modules/lppm_activities/outputs` | list + form | `AcademicRead` |
| H-04 | `/modules/lppm_activities/lecturer-workload` (custom `lppm/bkd`) | custom (tabel dosen × kategori SKS per periode) | `AcademicRead` |
| H-05 | `/modules/lppm_activities/activities` | list + form + bukti | `AcademicRead` |

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Hibah | `POST /lppm/grants` | Judul (ya, ≤300), Skema (ya), Ketua (picker dosen; ya), Anggota, Anggaran (`MoneyInput`), Mulai/Selesai | `LPPM_TITLE_INVALID`, `LPPM_BUDGET_INVALID`, `LPPM_LEADER_NOT_FOUND`, `LPPM_RANGE_INVALID` | Ada (API) |
| FM-02 Status hibah | `POST /lppm/grants/{id}/status` | Status (ya), Catatan review | `LPPM_GRANT_NOT_FOUND` | Ada (API) |
| FM-03 Luaran | `POST /lppm/outputs` | Hibah, Jenis (ya), Judul (ya), Identifier, Tanggal terbit, Bukti | `LPPM_TITLE_INVALID`, `LPPM_GRANT_NOT_FOUND` | Ada (API) |
| FM-04 BKD | `POST /lppm/bkd` | Dosen (ya), Periode (ya, ≤40), SKS pendidikan/penelitian/pengabdian/penunjang | `LPPM_PERIOD_INVALID`, `LPPM_EMPLOYEE_NOT_FOUND` | Ada (API) |
| FM-05 Kegiatan | `POST /lppm/activities` | Judul (ya), Tanggal (ya), Anggaran, Foto, Standar SPMI | `LPPM_TITLE_INVALID`, `LPPM_BUDGET_INVALID`, `QA_STANDARD_NOT_FOUND` | Ada (API) |
| FM-06 Status kegiatan | `POST /lppm/activities/{id}/status` | Status | `LPPM_ACTIVITY_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Hibah: lihat/usulkan | login / `AcademicWrite` | `GET /lppm/grants`, `POST /lppm/grants` | Ada (API) |
| A-02 | Ubah status hibah | `AcademicWrite` | `POST /lppm/grants/{id}/status` | Ada (API) |
| A-03 | Luaran: lihat/tambah | login / `AcademicWrite` | `GET /lppm/outputs`, `POST /lppm/outputs` | Ada (API) |
| A-04 | BKD: lihat/simpan | login / `AcademicWrite` | `GET /lppm/bkd`, `POST /lppm/bkd` | Ada (API) |
| A-05 | Kegiatan: lihat/tambah | login / `AcademicWrite` | `GET /lppm/activities`, `POST /lppm/activities` | Ada (API) |
| A-06 | Ubah status kegiatan | `AcademicWrite` | `POST /lppm/activities/{id}/status` | Ada (API) |
| A-07 | Unggah kontrak/laporan | `AcademicWrite` | target, belum ada di kode: `POST /lppm/grants/{id}/documents` | Belum |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Impor BKD | CSV dosen (NIDN/NIK) × SKS per periode. | Belum |
| B-02 | Ekspor rekap luaran | Untuk akreditasi/LKPS. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Hibah | Ada | Ada | Belum | status Ada; isi Belum | Tidak boleh setelah kontrak |
| Luaran | Ada | Ada | — | Belum | Belum |
| BKD | Ada (upsert) | Ada | — | Ada (upsert) | Tidak boleh |
| Kegiatan | Ada | Ada | — | status Ada | Belum |

## 10. Alur Status

Hibah: `PROPOSED → REVIEWED → APPROVED → CONTRACTED → MONEV → CLOSED`, atau `→ REJECTED`. Kegiatan:
`PROPOSED → APPROVED → DONE`. **Kondisi kode:** status diterima tanpa memeriksa status asal (G-02).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Judul wajib; anggaran tidak negatif; periode valid. | `LPPM_TITLE_INVALID`, `LPPM_BUDGET_INVALID`, `LPPM_RANGE_INVALID` | Ada |
| R-02 | Ketua/dosen harus pegawai di ruang kerja. | `LPPM_LEADER_NOT_FOUND`, `LPPM_EMPLOYEE_NOT_FOUND` | Ada |
| R-03 | Standar SPMI bukti harus ada. | `QA_STANDARD_NOT_FOUND` | Ada |
| R-04 | BKD satu baris per dosen per periode. | UNIQUE + upsert | Ada |
| R-05 | Transisi status berurutan. | target | Belum |

## 12. Hak Akses

Tulis `AcademicWrite` (LPPM). Baca: kode hanya login. Target: dosen mengusulkan hibah & mengisi BKD sendiri (`SelfService`).

## 13. Integrasi, Audit, dan Notifikasi

`employees` (dosen), `quality_assurance` (standar SPMI, LKPS), `journal` (publikasi), `approvals` (target).
Audit gateway. Notifikasi (target): ketua — status hibah; LPPM — laporan jatuh tempo.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Anggaran memakai `f64`/`NUMERIC`, bukan `*_minor`. | Melanggar kebijakan uang; risiko pembulatan. | P2 | pola K-20 (expand–migrate–contract) |
| G-02 | Status hibah/kegiatan tanpa aturan transisi. | Siklus hibah dapat dilompati. | P2 | — |
| G-03 | UI belum ada; kontrak/laporan/SISTER belum. | — | P2 | T-111 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `lppm_activities` |
| Nama manifest | LPPM & Kegiatan |
| Tier | Plugin |
| Kategori | Perguruan Tinggi (`HigherEducation`) |
| Crate | `mod-qa` |
| Prefix API | `/api/v1/lppm` |
| Prasyarat (informasi, tidak ditegakkan) | `employees` |
| Peran terkait | — |
| UI web generik `/modules/lppm_activities` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 10 / 4 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/lppm/grants` | `list_grants` | staff | AcademicRead | KeysetQuery | halaman `GrantRow` | — | — |
| POST | `/lppm/grants` | `create_grant` | staff | AcademicWrite | CreateGrantRequest | `GrantRow` | gateway | — |
| POST | `/lppm/grants/{id}/status` | `set_grant_status` | staff | AcademicWrite | GrantStatusRequest | `GrantRow` | gateway | — |
| GET | `/lppm/outputs` | `list_outputs` | staff | AcademicRead | KeysetQuery | halaman `OutputRow` | — | — |
| POST | `/lppm/outputs` | `create_output` | staff | AcademicWrite | CreateOutputRequest | `OutputRow` | gateway | — |
| GET | `/lppm/bkd` | `list_bkd` | staff | AcademicRead | KeysetQuery | halaman `BkdRow` | — | — |
| POST | `/lppm/bkd` | `upsert_bkd` | staff | AcademicWrite | UpsertBkdRequest | `BkdRow` | gateway | — |
| GET | `/lppm/activities` | `list_activities` | staff | AcademicRead | KeysetQuery | halaman `ActivityRow` | — | — |
| POST | `/lppm/activities` | `create_activity` | staff | AcademicWrite | CreateActivityRequest | `ActivityRow` | gateway | — |
| POST | `/lppm/activities/{id}/status` | `set_activity_status` | staff | AcademicWrite | StatusRequest | `ActivityRow` | gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /lppm/grants`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateGrantRequest`** — dipakai `POST /lppm/grants`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `scheme` | `String` | ya | — |
| `leader_employee_id` | `Uuid` | ya | — |
| `members` | `Option<String>` | tidak | — |
| `budget` | `Option<f64>` | tidak | — |
| `starts_on` | `Option<String>` | tidak | — |
| `ends_on` | `Option<String>` | tidak | — |

**`GrantStatusRequest`** — dipakai `POST /lppm/grants/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |
| `review_note` | `Option<String>` | tidak | — |

**`CreateOutputRequest`** — dipakai `POST /lppm/outputs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `grant_id` | `Option<Uuid>` | tidak | — |
| `output_type` | `String` | ya | — |
| `title` | `String` | ya | — |
| `identifier` | `Option<String>` | tidak | — |
| `published_on` | `Option<String>` | tidak | — |
| `evidence_key` | `Option<String>` | tidak | — |

**`UpsertBkdRequest`** — dipakai `POST /lppm/bkd`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `employee_id` | `Uuid` | ya | — |
| `period_label` | `String` | ya | — |
| `pendidikan_sks` | `Option<f64>` | tidak | — |
| `penelitian_sks` | `Option<f64>` | tidak | — |
| `pengabdian_sks` | `Option<f64>` | tidak | — |
| `penunjang_sks` | `Option<f64>` | tidak | — |

**`CreateActivityRequest`** — dipakai `POST /lppm/activities`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `activity_date` | `String` | ya | — |
| `budget` | `Option<f64>` | tidak | — |
| `photo_key` | `Option<String>` | tidak | — |
| `evidence_standard_id` | `Option<Uuid>` | tidak | — |

**`StatusRequest`** — dipakai `POST /lppm/activities/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

### A.4 DTO response

- **`GrantRow`**: `id`, `title`, `scheme`, `leader_employee_id`, `members`?, `budget`, `status`, `review_note`?, `starts_on`?, `ends_on`?, `created_at`
- **`OutputRow`**: `id`, `grant_id`?, `output_type`, `title`, `identifier`?, `published_on`?, `evidence_key`?, `created_at`
- **`BkdRow`**: `id`, `employee_id`, `period_label`, `pendidikan_sks`, `penelitian_sks`, `pengabdian_sks`, `penunjang_sks`, `sister_payload`, `created_at`
- **`ActivityRow`**: `id`, `title`, `activity_date`, `budget`, `status`, `report_file_key`?, `photo_key`?, `evidence_standard_id`?, `created_at`

### A.5 Tabel dan kolom

**`lppm_bkd_summaries`** — migrasi `20261209000170_fase5_lppm.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `employee_id` | `UUID` | ya | — | — | — |
| `period_label` | `VARCHAR(40)` | ya | — | — | — |
| `pendidikan_sks` | `NUMERIC(8, 2)` | ya | 0 | — | — |
| `penelitian_sks` | `NUMERIC(8, 2)` | ya | 0 | — | — |
| `pengabdian_sks` | `NUMERIC(8, 2)` | ya | 0 | — | — |
| `penunjang_sks` | `NUMERIC(8, 2)` | ya | 0 | — | — |
| `sister_payload` | `JSONB` | ya | '{}' | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, employee_id, period_label)`

**`lppm_campus_activities`** — migrasi `20261209000170_fase5_lppm.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `title` | `VARCHAR(300)` | ya | — | — | — |
| `activity_date` | `DATE` | ya | — | — | — |
| `budget` | `NUMERIC(14, 2)` | ya | 0 | — | — |
| `status` | `VARCHAR(20)` | ya | 'PROPOSED' | `PROPOSED`, `APPROVED`, `DONE` | — |
| `approval_id` | `UUID` | tidak | — | — | — |
| `journal_id` | `UUID` | tidak | — | — | — |
| `report_file_key` | `VARCHAR(300)` | tidak | — | — | — |
| `photo_key` | `VARCHAR(300)` | tidak | — | — | — |
| `evidence_standard_id` | `UUID` | tidak | — | — | `qa_spmi_standards` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`lppm_grants`** — migrasi `20261209000170_fase5_lppm.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `title` | `VARCHAR(300)` | ya | — | — | — |
| `scheme` | `VARCHAR(40)` | ya | — | `PENELITIAN`, `PKM` | — |
| `leader_employee_id` | `UUID` | ya | — | — | — |
| `members` | `VARCHAR(400)` | tidak | — | — | — |
| `budget` | `NUMERIC(14, 2)` | ya | 0 | — | — |
| `status` | `VARCHAR(20)` | ya | 'PROPOSED' | `PROPOSED`, `REVIEWED`, `APPROVED`, `CONTRACTED`, `MONEV`, `CLOSED`, `REJECTED` | — |
| `review_note` | `TEXT` | tidak | — | — | — |
| `contract_file_key` | `VARCHAR(300)` | tidak | — | — | — |
| `starts_on` | `DATE` | tidak | — | — | — |
| `ends_on` | `DATE` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`lppm_outputs_hki`** — migrasi `20261209000170_fase5_lppm.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `grant_id` | `UUID` | tidak | — | — | `lppm_grants` |
| `output_type` | `VARCHAR(20)` | ya | — | `PUBLIKASI`, `BUKU`, `PATEN`, `HKI` | — |
| `title` | `VARCHAR(300)` | ya | — | — | — |
| `identifier` | `VARCHAR(120)` | tidak | — | — | — |
| `published_on` | `DATE` | tidak | — | — | — |
| `evidence_key` | `VARCHAR(300)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `lppm_campus_activities.evidence_standard_id` | `qa_spmi_standards` | `quality_assurance` | ya |
| `lppm_outputs_hki.grant_id` | `lppm_grants` | `lppm_activities` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `LPPM_ACTIVITY_NOT_FOUND` | — | Kegiatan tidak ditemukan pada ruang kerja ini. | POST /lppm/activities/{id}/status |
| `LPPM_BUDGET_INVALID` | FR-PT-04 | Budget tidak boleh negatif. | POST /lppm/activities; POST /lppm/grants |
| `LPPM_EMPLOYEE_NOT_FOUND` | — | Dosen tidak ditemukan pada ruang kerja ini. | POST /lppm/bkd |
| `LPPM_GRANT_NOT_FOUND` | — | Hibah tidak ditemukan pada ruang kerja ini. | POST /lppm/grants/{id}/status; POST /lppm/outputs |
| `LPPM_LEADER_NOT_FOUND` | — | Ketua pelaksana tidak ditemukan pada ruang kerja ini. | POST /lppm/grants |
| `LPPM_PERIOD_INVALID` | FR-PT-04 | Periode BKD wajib diisi, maksimal 40 karakter. | POST /lppm/bkd |
| `LPPM_RANGE_INVALID` | FR-PT-04 | ends_on harus setelah starts_on. | POST /lppm/grants |
| `LPPM_TITLE_INVALID` | FR-PT-04 | Judul usulan wajib diisi, maksimal 300 karakter. | POST /lppm/activities; POST /lppm/grants; POST /lppm/outputs |
| `QA_STANDARD_NOT_FOUND` | — | Dokumen SPMI tidak ditemukan pada ruang kerja ini. | POST /lppm/activities |

### A.8 Konfigurasi UI web generik

Judul: **LPPM & Kegiatan** — layar `/lppm_activities/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `hibah` | Hibah | `lppm_grants` | ya |
| `luaran` | Luaran & HKI | `lppm_outputs_hki` | ya |
| `bkd` | BKD dosen | `lppm_bkd_summaries` | ya |
| `bkd-data` | Data BKD | `lppm_bkd_summaries` | tidak (tab anak/tautan) |
| `kegiatan` | Kegiatan kampus | `lppm_campus_activities` | ya |

<!-- AUTO:END -->
