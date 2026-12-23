# Penjaminan Mutu (SPMI & SPME) — `quality_assurance`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `quality_assurance` |
| Nama tampil | SPMI & SPME |
| Tier / kategori | Plugin / Perguruan Tinggi |
| Prefix API | `/api/v1/qa` |
| Crate | `mod-qa` (router utama; `lppm_activities` berbagi crate) |
| Rute web | `/modules/quality_assurance` (target) |
| Menu | Plugin › Perguruan Tinggi › Penjaminan Mutu |
| Prasyarat (informasi) | `academic` |
| Status implementasi | Backend: dokumen SPMI (kebijakan/manual/standar), siklus AMI, temuan KTS/OB, tindakan koreksi (PTK) + verifikasi, notulen RTM, akreditasi (BAN-PT/LAM) + status, snapshot LKPS (hitungan baris per sumber). UI web generik tersedia (daftar, form, detail). |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Menjalankan siklus PPEPP SPMI (Penetapan, Pelaksanaan, Evaluasi lewat AMI, Pengendalian lewat
PTK dan RTM, Peningkatan) dan menyiapkan SPME (akreditasi BAN-PT/LAM) dengan data LKPS yang diambil dari modul
lain, bukan diketik ulang.

**Termasuk.** Dokumen mutu berversi, siklus audit, temuan, tindakan koreksi, rapat tinjauan manajemen,
akreditasi, tabel LKPS, bukti kegiatan (dari `lppm_activities`).

**Tidak termasuk.** Penilaian kinerja pegawai (`appraisals`), data akademik itu sendiri (`academic`), pelaporan
PDDikti (`pddikti_connector`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Dokumen SPMI | Jenis (KEBIJAKAN/MANUAL/STANDAR), judul, versi, berkas, tanggal pengesahan; unik per jenis+judul+versi. | Ada | FR-PT-04 |
| F-02 | Siklus AMI | Nama, periode; PLANNED → RUNNING → CLOSED. | Ada (tanpa aturan transisi) | FR-PT-04 |
| F-03 | Temuan AMI | Jenis KTS (ketidaksesuaian) / OB (observasi), standar acuan, deskripsi, akar masalah; OPEN → IN_PROGRESS → CLOSED. | Ada | FR-PT-04 |
| F-04 | Tindakan koreksi (PTK) | Tindakan + bukti per temuan; diverifikasi sekali oleh auditor. | Ada | FR-PT-04 |
| F-05 | Penutupan temuan | Temuan KTS hanya dapat CLOSED bila semua PTK-nya terverifikasi. | Belum (status bebas) | FR-PT-04 |
| F-06 | Rapat Tinjauan Manajemen (RTM) | Tanggal, notulen, peserta, siklus terkait. | Ada | FR-PT-04 |
| F-07 | Akreditasi | Instrumen BAN_PT/LAMDIK/LAMEMBA/LAM_INFOKOM; DRAFT → SUBMITTED → ASSESSED. | Ada | FR-PT-04 |
| F-08 | Snapshot LKPS | Hasilkan tabel LKPS dari modul sumber (STUDENTS, EMPLOYEES, GRANTS, THESES, PUBLICATIONS, COURSES); upsert per tabel. | Sebagian (isi hanya `count`) | FR-PT-04 |
| F-09 | Isi LKPS rinci | Tabel LKPS sesuai format instrumen (mis. dosen tetap per prodi, rasio, IPK lulusan). | Belum | — |
| F-10 | Baca snapshot LKPS | Daftar/detail snapshot per akreditasi. | Belum (hanya hasil `generate`) | — |
| F-11 | Ledger & skor | Isi ledger penilaian dan simulasi skor. | Belum (kolom `ledger`, `score`, `score_simulation` tanpa endpoint tulis) | — |
| F-12 | Bukti kegiatan | Kegiatan kampus bertaut ke standar SPMI. | Ada (dari `lppm_activities`) | FR-PT-04 |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Dokumen SPMI | `qa_spmi_standards` | unik `(scope_id, doc_type, title, version)` | versi baru = baris baru |
| Siklus AMI | `qa_ami_cycles` | — | `PLANNED`, `RUNNING`, `CLOSED` |
| Temuan AMI | `qa_ami_findings` | — | `OPEN`, `IN_PROGRESS`, `CLOSED` |
| Tindakan koreksi | `qa_ptk_actions` | — | terverifikasi (`verified_at`, `verified_by`) |
| Notulen RTM | `qa_rtm_minutes` | — | — |
| Akreditasi | `qa_spme_accreditations` | — | `DRAFT`, `SUBMITTED`, `ASSESSED` |
| Snapshot LKPS | `qa_lkps_snapshots` | unik `(accreditation_id, table_code)` | dibangkitkan ulang (upsert) |

Relasi: temuan → siklus, standar (opsional); PTK → temuan; RTM → siklus (opsional); snapshot → akreditasi.
Masuk: `lppm_campus_activities.evidence_standard_id` → `qa_spmi_standards`. Sumber LKPS (baca lintas modul):
`mod_students`, `mod_employees`, `lppm_grants`, `pt_theses`, `lppm_outputs_hki`, `lms_courses`.

```mermaid
erDiagram
    qa_ami_cycles ||--o{ qa_ami_findings : temuan
    qa_spmi_standards ||--o{ qa_ami_findings : acuan
    qa_ami_findings ||--o{ qa_ptk_actions : ptk
    qa_ami_cycles ||--o{ qa_rtm_minutes : rtm
    qa_spme_accreditations ||--o{ qa_lkps_snapshots : lkps
    qa_spmi_standards ||--o{ lppm_campus_activities : bukti
```

## 5. Halaman dan UI

Semua **Belum**.

| ID | Rute web | Jenis | Isi utama | Izin lihat |
|---|---|---|---|---|
| H-01 | `/modules/quality_assurance` | dashboard | Siklus berjalan, temuan terbuka per jenis, PTK belum terverifikasi, status akreditasi | `AcademicRead` |
| H-02 | `/modules/quality_assurance/documents` | list + form | Dokumen SPMI dikelompokkan per jenis; riwayat versi; unduh berkas | `AcademicRead` |
| H-03 | `/modules/quality_assurance/internal-audits` | list | Siklus AMI + jumlah temuan | `AcademicRead` |
| H-04 | `/modules/quality_assurance/internal-audits/{id}` | detail | Tab Temuan (filter jenis/status), tab RTM; tombol status siklus | `AcademicRead` |
| H-05 | `/modules/quality_assurance/findings/{id}` | detail | Deskripsi, akar masalah, standar acuan, daftar PTK + verifikasi | `AcademicRead` |
| H-06 | `/modules/quality_assurance/accreditations` | list + detail | Instrumen, status, tabel LKPS (kode, sumber, waktu bangkit, isi), tombol bangkitkan | `AcademicRead` |

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Dokumen SPMI | `POST /qa/standards` | Jenis (select; ya), Judul (ya, ≤200), Versi (ya, ≤20), Berkas (`FileUpload`), Tanggal pengesahan (`DateInput`) | `QA_TITLE_INVALID`, `QA_VERSION_INVALID`, `QA_STANDARD_DUPLICATE` (FR-PT-04) | Ada (API) |
| FM-02 Siklus AMI | `POST /qa/cycles` | Nama (ya, ≤160), Mulai (ya), Selesai (ya) | `QA_NAME_INVALID`, `QA_RANGE_INVALID` | Ada (API) |
| FM-03 Status siklus | `POST /qa/cycles/{id}/status` | Status (ya) | `QA_CYCLE_NOT_FOUND` | Ada (API) |
| FM-04 Temuan | `POST /qa/findings` | Siklus (ya), Standar acuan (picker), Jenis KTS/OB (ya), Deskripsi (ya, ≤4000), Akar masalah | `QA_DESCRIPTION_INVALID`, `QA_STANDARD_NOT_FOUND`, `QA_CYCLE_NOT_FOUND` | Ada (API) |
| FM-05 Status temuan | `POST /qa/findings/{id}/status` | Status (ya) | `QA_FINDING_NOT_FOUND` | Ada (API) |
| FM-06 PTK | `POST /qa/findings/{id}/ptk` | Tindakan (ya), Bukti (`FileUpload`) | `QA_ACTION_INVALID`, `QA_FINDING_NOT_FOUND` | Ada (API) |
| FM-07 Verifikasi PTK | `POST /qa/ptk/{id}/verify` | Nama auditor (ya, ≤160) — target: diambil dari token | `QA_VERIFIER_INVALID`, `QA_PTK_NOT_PENDING` (FR-PT-04) | Ada (API) |
| FM-08 RTM | `POST /qa/rtm` | Siklus, Tanggal (ya), Notulen (ya; editor teks), Peserta (daftar; target picker pegawai) | `QA_MINUTES_INVALID`, `QA_CYCLE_NOT_FOUND` | Ada (API) |
| FM-09 Akreditasi | `POST /qa/accreditations` | Instrumen (select; ya) | nilai di luar daftar ditolak | Ada (API) |
| FM-10 Status akreditasi | `POST /qa/accreditations/{id}/status` | Status (ya) | `QA_ACCREDITATION_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Lokasi | Izin | Endpoint | Status |
|---|---|---|---|---|---|
| A-01 | Dokumen: lihat / tambah | H-02 | login / `AcademicWrite` | `GET /qa/standards`, `POST /qa/standards` | Ada (API) |
| A-02 | Siklus: lihat / tambah | H-03 | login / `AcademicWrite` | `GET /qa/cycles`, `POST /qa/cycles` | Ada (API) |
| A-03 | Mulai / Tutup siklus | H-04 | `AcademicWrite` | `POST /qa/cycles/{id}/status` | Ada (API) |
| A-04 | Temuan: lihat / catat | H-04 | login / `AcademicWrite` | `GET /qa/findings`, `POST /qa/findings` | Ada (API) |
| A-05 | Ubah status temuan | H-05 | `AcademicWrite` | `POST /qa/findings/{id}/status` | Ada (API) |
| A-06 | PTK: lihat / tambah | H-05 | login / `AcademicWrite` | `GET /qa/findings/{id}/ptk`, `POST /qa/findings/{id}/ptk` | Ada (API) |
| A-07 | Verifikasi PTK | H-05 | `AcademicWrite` (auditor) | `POST /qa/ptk/{id}/verify` | Ada (API) |
| A-08 | RTM: lihat / tambah | H-04 | login / `AcademicWrite` | `GET /qa/rtm`, `POST /qa/rtm` | Ada (API) |
| A-09 | Akreditasi: lihat / buat | H-06 | login / `AcademicWrite` | `GET /qa/accreditations`, `POST /qa/accreditations` | Ada (API) |
| A-10 | Ubah status akreditasi | H-06 | `AcademicWrite` | `POST /qa/accreditations/{id}/status` | Ada (API) |
| A-11 | Bangkitkan tabel LKPS | H-06 | `AcademicWrite` | `POST /qa/accreditations/{id}/lkps/{table_code}/generate` | Ada (API) |
| A-12 | Lihat snapshot LKPS | H-06 | `AcademicRead` | target, belum ada di kode: `GET /qa/accreditations/{id}/lkps` | Belum |
| A-13 | Ubah / arsipkan dokumen SPMI | H-02 | `AcademicWrite` | target, belum ada di kode: `POST /qa/standards/{id}/archive` | Belum |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Bangkitkan semua tabel LKPS | Satu tombol menjalankan semua `table_code` untuk satu akreditasi. | Belum (per tabel) |
| B-02 | Impor temuan AMI | CSV dari formulir auditor (siklus, standar, jenis, deskripsi). | Belum |
| B-03 | Ekspor laporan AMI | PDF/XLSX temuan + PTK + status per siklus. | Belum |
| B-04 | Ekspor LKPS | XLSX format instrumen. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Dokumen SPMI | Ada | Ada (≤200) | — | Tidak boleh (versi baru) | Belum (arsip) |
| Siklus AMI | Ada | Ada (≤100) | — | status Ada | Tidak boleh bila ada temuan |
| Temuan AMI | Ada | Ada (filter siklus; ≤300) | — | status Ada; isi Belum | Tidak boleh |
| PTK | Ada | Ada per temuan | — | verifikasi Ada | Tidak boleh setelah verifikasi |
| RTM | Ada | Ada (≤100) | — | Belum | Belum |
| Akreditasi | Ada | Ada (≤50) | — | status Ada; ledger/skor Belum | Belum |
| Snapshot LKPS | Ada (upsert) | Belum | Belum | bangkit ulang | Tidak boleh |

Daftar memakai `LIMIT` tetap, belum keyset (standar §4).

## 10. Alur Status

```mermaid
stateDiagram-v2
    state "Siklus AMI" as C {
        [*] --> PLANNED
        PLANNED --> RUNNING
        RUNNING --> CLOSED
    }
    state "Temuan" as F {
        [*] --> OPEN
        OPEN --> IN_PROGRESS: PTK dibuat
        IN_PROGRESS --> CLOSED: semua PTK terverifikasi
    }
    state "Akreditasi" as A {
        [*] --> DRAFT
        DRAFT --> SUBMITTED
        SUBMITTED --> ASSESSED
    }
```

**Kondisi kode:** ketiga endpoint status hanya memeriksa nilai berada dalam daftar; status asal dan syarat
PTK tidak diperiksa (G-02).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Dokumen unik per jenis+judul+versi; perubahan isi = versi baru. | `QA_STANDARD_DUPLICATE` | Ada |
| R-02 | Periode siklus valid (selesai setelah mulai). | `QA_RANGE_INVALID` | Ada |
| R-03 | Temuan wajib siklus; standar acuan harus ada di ruang kerja. | `QA_CYCLE_NOT_FOUND`, `QA_STANDARD_NOT_FOUND` | Ada |
| R-04 | PTK diverifikasi tepat sekali. | `QA_PTK_NOT_PENDING` (update bersyarat `verified_at IS NULL`) | Ada |
| R-05 | Temuan CLOSED hanya bila semua PTK terverifikasi. | target | Belum |
| R-06 | Transisi status berurutan; siklus CLOSED tidak dibuka lagi. | target | Belum |
| R-07 | Identitas verifikator dari token, bukan teks bebas. | target | Belum |
| R-08 | `table_code` LKPS dari daftar tertutup; nama tabel sumber konstanta internal. | `allowed()` | Ada |

## 12. Hak Akses

Tulis `AcademicWrite` (LPM/auditor). Baca: kode hanya login. Target: peran Auditor terpisah dari pemilik unit
(auditee) — auditee mengisi PTK, auditor memverifikasi; auditor tidak boleh memverifikasi PTK unitnya sendiri.

## 13. Integrasi, Audit, dan Notifikasi

| Arah | Modul | Bentuk | Status |
|---|---|---|---|
| Baca | `students`, `employees`, `academic`, `lppm_activities`, `elearning` | Hitungan untuk LKPS | Ada |
| Masuk | `lppm_activities` | Kegiatan sebagai bukti standar | Ada |
| Keluar | `pddikti_connector` | Rekonsiliasi angka LKPS ↔ PDDikti | Belum |

Audit gateway pada semua tulis. Notifikasi (target): auditee — temuan baru & tenggat PTK; LPM — PTK menunggu verifikasi.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI masih generik; halaman khusus di bagian 5 belum dibuat. | Pemakaian lebih banyak langkah. | P2 | T-111 |
| G-02 | Status siklus/temuan/akreditasi tanpa aturan transisi; temuan dapat ditutup tanpa PTK terverifikasi. | Siklus PPEPP dapat dilompati; laporan mutu tidak andal. | P2 | — |
| G-03 | `verified_by` teks bebas dari body. | Verifikator tidak dapat dibuktikan. | P2 | GUIDELINE §5 |
| G-04 | LKPS hanya `count`; snapshot tidak dapat dibaca ulang; ledger/skor tanpa endpoint. | Belum siap untuk pengisian akreditasi. | P3 | — |
| G-05 | Baca hanya butuh login; daftar tanpa keyset. | Data mutu terbaca semua staf. | P3 | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `quality_assurance` |
| Nama manifest | SPMI & Akreditasi |
| Tier | Plugin |
| Kategori | Perguruan Tinggi (`HigherEducation`) |
| Crate | `mod-qa` |
| Prefix API | `/api/v1/qa` |
| Prasyarat (informasi, tidak ditegakkan) | `academic` |
| Peran terkait | — |
| UI web generik `/modules/quality_assurance` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 17 / 7 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/qa/standards` | `list_standards` | staff | AcademicRead | KeysetQuery | halaman `StandardRow` | — | — |
| POST | `/qa/standards` | `create_standard` | staff | AcademicWrite | CreateStandardRequest | `StandardRow` | gateway | — |
| GET | `/qa/cycles` | `list_cycles` | staff | AcademicRead | KeysetQuery | halaman `CycleRow` | — | — |
| POST | `/qa/cycles` | `create_cycle` | staff | AcademicWrite | CreateCycleRequest | `CycleRow` | gateway | — |
| POST | `/qa/cycles/{id}/status` | `set_cycle_status` | staff | AcademicWrite | StatusRequest | `CycleRow` | gateway | — |
| GET | `/qa/findings` | `list_findings` | staff | AcademicRead | CycleQuery | halaman `FindingRow` | — | — |
| POST | `/qa/findings` | `create_finding` | staff | AcademicWrite | CreateFindingRequest | `FindingRow` | gateway | — |
| POST | `/qa/findings/{id}/status` | `set_finding_status` | staff | AcademicWrite | StatusRequest | `FindingRow` | gateway | — |
| GET | `/qa/findings/{id}/ptk` | `list_ptk` | staff | AcademicRead | KeysetQuery | halaman `PtkRow` | — | — |
| POST | `/qa/findings/{id}/ptk` | `create_ptk` | staff | AcademicWrite | CreatePtkRequest | `PtkRow` | gateway | — |
| POST | `/qa/ptk/{id}/verify` | `verify_ptk` | staff | AcademicWrite | VerifyPtkRequest | `PtkRow` | gateway | — |
| GET | `/qa/rtm` | `list_rtm` | staff | AcademicRead | KeysetQuery | halaman `RtmRow` | — | — |
| POST | `/qa/rtm` | `create_rtm` | staff | AcademicWrite | CreateRtmRequest | `RtmRow` | gateway | — |
| GET | `/qa/accreditations` | `list_accreditations` | staff | AcademicRead | KeysetQuery | halaman `AccreditationRow` | — | — |
| POST | `/qa/accreditations` | `create_accreditation` | staff | AcademicWrite | CreateAccreditationRequest | `AccreditationRow` | gateway | — |
| POST | `/qa/accreditations/{id}/status` | `set_accreditation_status` | staff | AcademicWrite | StatusRequest | `AccreditationRow` | gateway | — |
| POST | `/qa/accreditations/{id}/lkps/{table_code}/generate` | `generate_lkps` | staff | AcademicWrite | — | `LkpsRow` | gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /qa/standards`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateStandardRequest`** — dipakai `POST /qa/standards`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `doc_type` | `String` | ya | — |
| `title` | `String` | ya | — |
| `version` | `String` | ya | — |
| `file_key` | `Option<String>` | tidak | — |
| `approved_on` | `Option<String>` | tidak | — |

**`CreateCycleRequest`** — dipakai `POST /qa/cycles`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `starts_on` | `String` | ya | — |
| `ends_on` | `String` | ya | — |

**`StatusRequest`** — dipakai `POST /qa/cycles/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`CycleQuery`** — dipakai `GET /qa/findings`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cycle_id` | `Option<Uuid>` | tidak | — |

**`CreateFindingRequest`** — dipakai `POST /qa/findings`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cycle_id` | `Uuid` | ya | — |
| `standard_id` | `Option<Uuid>` | tidak | — |
| `finding_type` | `String` | ya | — |
| `description` | `String` | ya | — |
| `root_cause` | `Option<String>` | tidak | — |

**`CreatePtkRequest`** — dipakai `POST /qa/findings/{id}/ptk`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `action` | `String` | ya | — |
| `evidence_key` | `Option<String>` | tidak | — |

**`VerifyPtkRequest`** — dipakai `POST /qa/ptk/{id}/verify`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `verified_by` | `String` | ya | — |

**`CreateRtmRequest`** — dipakai `POST /qa/rtm`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cycle_id` | `Option<Uuid>` | tidak | — |
| `held_on` | `String` | ya | — |
| `minutes` | `String` | ya | — |
| `attendees` | `Option<Vec<String>>` | tidak | — |

**`CreateAccreditationRequest`** — dipakai `POST /qa/accreditations`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `instrument` | `String` | ya | — |
| `score` | `Option<f64>` | tidak | — |

### A.4 DTO response

- **`StandardRow`**: `id`, `doc_type`, `title`, `version`, `file_key`?, `approved_on`?, `created_at`
- **`CycleRow`**: `id`, `name`, `starts_on`, `ends_on`, `status`, `created_at`
- **`FindingRow`**: `id`, `cycle_id`, `standard_id`?, `finding_type`, `description`, `root_cause`?, `status`, `created_at`
- **`PtkRow`**: `id`, `finding_id`, `action`, `evidence_key`?, `verified_at`?, `verified_by`?, `created_at`
- **`RtmRow`**: `id`, `cycle_id`?, `held_on`, `minutes`, `attendees`, `created_at`
- **`AccreditationRow`**: `id`, `instrument`, `status`, `ledger`, `score`?, `created_at`
- **`LkpsRow`**: `id`, `accreditation_id`, `table_code`, `payload`, `source_modules`, `score_simulation`?, `generated_at`

### A.5 Tabel dan kolom

**`qa_ami_cycles`** — migrasi `20261209000160_fase5_quality_assurance.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `starts_on` | `DATE` | ya | — | — | — |
| `ends_on` | `DATE` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'PLANNED' | `PLANNED`, `RUNNING`, `CLOSED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`qa_ami_findings`** — migrasi `20261209000160_fase5_quality_assurance.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `cycle_id` | `UUID` | ya | — | — | `qa_ami_cycles` |
| `standard_id` | `UUID` | tidak | — | — | `qa_spmi_standards` |
| `finding_type` | `VARCHAR(10)` | ya | — | `KTS`, `OB` | — |
| `description` | `TEXT` | ya | — | — | — |
| `root_cause` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'OPEN' | `OPEN`, `IN_PROGRESS`, `CLOSED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`qa_lkps_snapshots`** — migrasi `20261209000160_fase5_quality_assurance.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `accreditation_id` | `UUID` | ya | — | — | `qa_spme_accreditations` |
| `table_code` | `VARCHAR(20)` | ya | — | — | — |
| `payload` | `JSONB` | ya | '{}' | — | — |
| `source_modules` | `JSONB` | ya | '[]' | — | — |
| `score_simulation` | `NUMERIC(5, 2)` | tidak | — | — | — |
| `generated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (accreditation_id, table_code)`

**`qa_ptk_actions`** — migrasi `20261209000160_fase5_quality_assurance.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `finding_id` | `UUID` | ya | — | — | `qa_ami_findings` |
| `action` | `TEXT` | ya | — | — | — |
| `evidence_key` | `VARCHAR(300)` | tidak | — | — | — |
| `verified_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `verified_by` | `VARCHAR(160)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`qa_rtm_minutes`** — migrasi `20261209000160_fase5_quality_assurance.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `cycle_id` | `UUID` | tidak | — | — | `qa_ami_cycles` |
| `held_on` | `DATE` | ya | — | — | — |
| `minutes` | `TEXT` | ya | — | — | — |
| `attendees` | `JSONB` | ya | '[]' | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`qa_spme_accreditations`** — migrasi `20261209000160_fase5_quality_assurance.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `instrument` | `VARCHAR(20)` | ya | — | `BAN_PT`, `LAMDIK`, `LAMEMBA`, `LAM_INFOKOM` | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | `DRAFT`, `SUBMITTED`, `ASSESSED` | — |
| `ledger` | `JSONB` | ya | '{}' | — | — |
| `score` | `NUMERIC(5, 2)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`qa_spmi_standards`** — migrasi `20261209000160_fase5_quality_assurance.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `doc_type` | `VARCHAR(20)` | ya | — | `KEBIJAKAN`, `MANUAL`, `STANDAR` | — |
| `title` | `VARCHAR(200)` | ya | — | — | — |
| `version` | `VARCHAR(20)` | ya | — | — | — |
| `file_key` | `VARCHAR(300)` | tidak | — | — | — |
| `approved_on` | `DATE` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, doc_type, title, version)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `qa_ami_findings.cycle_id` | `qa_ami_cycles` | `quality_assurance` | tidak |
| `qa_ami_findings.standard_id` | `qa_spmi_standards` | `quality_assurance` | tidak |
| `qa_lkps_snapshots.accreditation_id` | `qa_spme_accreditations` | `quality_assurance` | tidak |
| `qa_ptk_actions.finding_id` | `qa_ami_findings` | `quality_assurance` | tidak |
| `qa_rtm_minutes.cycle_id` | `qa_ami_cycles` | `quality_assurance` | tidak |
| `lppm_campus_activities.evidence_standard_id` (modul `lppm_activities`) | `qa_spmi_standards` | `quality_assurance` | masuk |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `QA_ACCREDITATION_NOT_FOUND` | — | Akreditasi tidak ditemukan pada ruang kerja ini. | POST /qa/accreditations/{id}/lkps/{table_code}/generate; POST /qa/accreditations/{id}/status |
| `QA_ACTION_INVALID` | FR-PT-04 | Tindakan koreksi wajib diisi. | POST /qa/findings/{id}/ptk |
| `QA_CYCLE_NOT_FOUND` | — | Siklus AMI tidak ditemukan pada ruang kerja ini. | POST /qa/cycles/{id}/status; POST /qa/findings; POST /qa/rtm |
| `QA_DESCRIPTION_INVALID` | FR-PT-04 | Deskripsi temuan wajib diisi. | POST /qa/findings |
| `QA_FINDING_NOT_FOUND` | — | Temuan AMI tidak ditemukan pada ruang kerja ini. | POST /qa/findings/{id}/ptk; POST /qa/findings/{id}/status |
| `QA_MINUTES_INVALID` | FR-PT-04 | Notulen wajib diisi. | POST /qa/rtm |
| `QA_NAME_INVALID` | FR-PT-04 | Nama siklus wajib diisi, maksimal 160 karakter. | POST /qa/cycles |
| `QA_PTK_NOT_PENDING` | FR-PT-04 | Tindakan tidak ditemukan atau sudah diverifikasi. | POST /qa/ptk/{id}/verify |
| `QA_RANGE_INVALID` | FR-PT-04 | ends_on harus setelah starts_on. | POST /qa/cycles |
| `QA_STANDARD_DUPLICATE` | FR-PT-04 | Dokumen dengan tipe, judul, dan versi itu sudah ada. | POST /qa/standards |
| `QA_STANDARD_NOT_FOUND` | — | Dokumen SPMI tidak ditemukan pada ruang kerja ini. | POST /qa/findings |
| `QA_TITLE_INVALID` | FR-PT-04 | Judul dokumen wajib diisi, maksimal 200 karakter. | POST /qa/standards |
| `QA_VERIFIER_INVALID` | FR-PT-04 | Nama auditor wajib diisi. | POST /qa/ptk/{id}/verify |
| `QA_VERSION_INVALID` | FR-PT-04 | Versi wajib diisi, maksimal 20 karakter. | POST /qa/standards |

### A.8 Konfigurasi UI web generik

Judul: **SPMI & Akreditasi** — layar `/quality_assurance/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `dokumen` | Dokumen SPMI | `qa_spmi_standards` | ya |
| `ami` | Siklus AMI | `qa_ami_cycles` | ya |
| `temuan` | Temuan | `qa_ami_findings` | ya |
| `ptk` | Tindakan koreksi | `qa_ptk_actions` | tidak (tab anak/tautan) |
| `rtm` | RTM | `qa_rtm_minutes` | ya |
| `akreditasi` | Akreditasi | `qa_spme_accreditations` | ya |
| `lkps` | LKPS | `qa_lkps_snapshots` | tidak (tab anak/tautan) |

<!-- AUTO:END -->
