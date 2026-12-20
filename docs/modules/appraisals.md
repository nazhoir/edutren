# Penilaian Kinerja — `appraisals`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `appraisals` |
| Nama tampil | Penilaian Kinerja |
| Tier / kategori | Plugin / SDM |
| Prefix API | `/api/v1/appraisals` |
| Crate | `mod-appraisals` |
| Rute web | `/modules/appraisals` (penilaian), `/modules/appraisals/cycles` (view `siklus` ada di konfigurasi; status Belum) |
| Menu | Plugin › SDM › Penilaian Kinerja |
| Prasyarat (informasi) | `employees` |
| Status implementasi | Backend: siklus, penilaian (KPI 0–100 + catatan supervisi) pada siklus terbaru. UI web: generik (form + tabel). Mobile: — |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Evaluasi kinerja berkala GTK (KPI) dan supervisi akademik pengajar per siklus.

**Termasuk.** Siklus penilaian, formulir indikator berbobot, penilaian diri, penilaian atasan,
supervisi kelas, skor akhir, tindak lanjut, rekap per siklus.

**Tidak termasuk.** Gaji/tunjangan kinerja (`payroll`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Siklus penilaian | Nama + periode, unik per ruang kerja. | Ada | FR-HR-05 |
| F-02 | Penilaian KPI | Skor 0–100 + catatan supervisi; satu penilaian per pegawai per siklus. | Ada | FR-HR-05 |
| F-03 | Pilih siklus | Penilaian memilih siklus secara eksplisit. | Belum (kode memakai siklus terbaru `MAX(id)`) | — |
| F-04 | Indikator berbobot | Templat indikator (kompetensi pedagogik, sosial, dll.) per siklus; skor = Σ bobot × nilai. | Belum | — |
| F-05 | Penilaian diri & atasan | Pegawai mengisi penilaian diri; atasan memberi nilai akhir. | Belum | — |
| F-06 | Supervisi kelas | Jadwal + lembar observasi supervisi akademik (dari jadwal `academic`). | Belum | — |
| F-07 | Rekap & ekspor | Peringkat/distribusi skor per siklus. | Belum | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Siklus | `mod_appraisal_cycles` | unik `(scope_id, name, period)` | target `OPEN → CLOSED` |
| Penilaian | `mod_appraisals` | unik `(cycle_id, employee_id)` | target `DRAFT → SUBMITTED → FINAL` |

Relasi: `mod_appraisals.cycle_id` → siklus; `employee_id` → `mod_employees` (lintas modul).

```mermaid
erDiagram
    mod_appraisal_cycles ||--o{ mod_appraisals : siklus
    mod_employees ||--o{ mod_appraisals : pegawai
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/appraisals` | list (filter siklus) | `HrRead` | Sebagian |
| H-02 | `/modules/appraisals/cycles` | list + form | `HrRead` | Belum |
| H-03 | `/modules/appraisals/{id}` | detail/form penilaian (indikator) | `HrRead` / penilai | Belum |
| H-04 | `/teacher/performance` (portal guru/staf; API `/portal/appraisals/records`) | detail (hasil sendiri, penilaian diri) | `SelfService` | Belum |

**H-01:** filter siklus (default terbaru), unit, rentang skor; kolom Pegawai (nama), Jabatan, Skor KPI,
Predikat (target), Catatan supervisi (ringkas), Status; aksi Lihat/Nilai. Kondisi kode: kolom ID pegawai
(UUID), skor, catatan.

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Siklus | `POST /appraisals/cycles` | Nama (ya), Periode (ya, mis. 2026-S1) | `CYCLE_INCOMPLETE`, `CYCLE_EXISTS` | Ada (API) |
| FM-02 Penilaian | `POST /appraisals/records` (alias `POST /appraisals`) | Siklus (target picker; kode: terbaru), Pegawai (`employee_id`, picker; ya), Skor KPI (`kpi_score`, 0–100; ya), Catatan supervisi (`supervision_note`) | `INVALID_SCORE`, `CYCLE_NOT_FOUND`, `EMPLOYEE_NOT_FOUND`, `APPRAISAL_EXISTS` | Ada (UI: UUID pegawai) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Lihat penilaian | `HrRead` | `GET /appraisals/records` (alias `GET /appraisals`) | Ada (tanpa izin baca khusus) |
| A-02 | Beri penilaian | `HrWrite` | `POST /appraisals/records` (alias `POST /appraisals`) | Ada |
| A-03 | Lihat/tambah siklus | `HrRead` / `HrWrite` | `GET /appraisals/cycles`, `POST /appraisals/cycles` | Ada (API) |
| A-04 | Ubah penilaian (sebelum final) | `HrWrite` | target `PATCH /appraisals/records/{id}` | Belum |
| A-05 | Finalkan / tutup siklus | `HrWrite` | target, belum ada di kode: `POST /appraisals/cycles/{id}/close` | Belum |
| A-06 | Portal pegawai: hasil penilaian sendiri | `PortalSelf` | `GET /portal/appraisals/records` | API Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Buat lembar penilaian untuk semua pegawai aktif dalam siklus | satu baris DRAFT per pegawai | Belum |
| B-02 | Impor skor | CSV NIK + skor + catatan | Belum |
| B-03 | Ekspor rekap | per siklus | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Siklus | Ada | Ada | Belum | Belum | arsip Belum |
| Penilaian | Ada | Ada | Belum | Belum (sebelum final) | Tidak boleh setelah final |

## 10. Alur Status

Target: siklus `OPEN → CLOSED`; penilaian `DRAFT → SUBMITTED → FINAL`. Kode: tanpa status.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Skor 0–100. | `INVALID_SCORE` | Ada |
| R-02 | Satu penilaian per pegawai per siklus; siklus unik per nama-periode. | `APPRAISAL_EXISTS`, `CYCLE_EXISTS` | Ada |
| R-03 | Harus ada siklus sebelum menilai. | `CYCLE_NOT_FOUND` | Ada |
| R-04 | Penilaian memakai siklus yang dipilih, bukan otomatis terbaru. | target | Belum |

## 12. Hak Akses

Lihat `HrRead` (target; kode hanya login) — ADMIN, HR, PRINCIPAL. Tulis `HrWrite` — ADMIN, HR.
Target: kepala/atasan langsung sebagai penilai; pegawai melihat hasil sendiri (`SelfService`).

## 13. Integrasi, Audit, dan Notifikasi

`employees` (pegawai), `academic` (jadwal untuk supervisi, target), `payroll` (tunjangan kinerja, target).
Audit gateway. Notifikasi (target): pegawai — penilaian final; penilai — tenggat siklus.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Penilaian selalu masuk siklus terbaru. | Penilaian siklus lama tidak dapat diisi. | P1 | — |
| G-02 | Indikator berbobot, penilaian diri, supervisi belum ada. | Penilaian belum sesuai praktik PKG. | P2 | — |
| G-03 | UI meminta UUID pegawai; tidak ada halaman siklus. | — | P2 | T-110 |
| G-04 | Data penilaian terbaca semua pengguna login. | Privasi kinerja. | P1 | §10 standar |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `appraisals` |
| Nama manifest | Appraisals |
| Tier | Plugin |
| Kategori | SDM (`HumanResources`) |
| Crate | `mod-appraisals` |
| Prefix API | `/api/v1/appraisals`, `/api/v1/portal/appraisals` |
| Prasyarat (informasi, tidak ditegakkan) | `employees` |
| Peran terkait | — |
| UI web generik `/modules/appraisals` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 7 / 2 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/appraisals` | `list_appraisals` | staff | HrRead | KeysetQuery | halaman `AppraisalRow` | — | — |
| POST | `/appraisals` | `create_appraisal` | staff | HrWrite | AppraisalRequest | `AppraisalRow` | gateway | — |
| GET | `/appraisals/cycles` | `list_cycles` | staff | HrRead | — | daftar `CycleRow` | — | — |
| POST | `/appraisals/cycles` | `create_cycle` | staff | HrWrite | CycleRequest | `CycleRow` | gateway | — |
| GET | `/appraisals/records` | `list_appraisals` | staff | HrRead | KeysetQuery | halaman `AppraisalRow` | — | — |
| POST | `/appraisals/records` | `create_appraisal` | staff | HrWrite | AppraisalRequest | `AppraisalRow` | gateway | — |
| GET | `/portal/appraisals/records` | `portal_records` | portal | terautentikasi (tanpa izin khusus) | — | Response | — | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /appraisals`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`AppraisalRequest`** — dipakai `POST /appraisals`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `employee_id` | `Uuid` | ya | — |
| `kpi_score` | `i32` | ya | — |
| `supervision_note` | `Option<String>` | tidak | — |

**`CycleRequest`** — dipakai `POST /appraisals/cycles`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `period` | `String` | ya | — |

### A.4 DTO response

- **`AppraisalRow`**: `id`, `cycle_id`, `employee_id`, `kpi_score`, `supervision_note`?, `created_at`
- **`CycleRow`**: `id`, `name`, `period`, `created_at`

### A.5 Tabel dan kolom

**`mod_appraisal_cycles`** — migrasi `20261205000001_fase3_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `period` | `VARCHAR(20)` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `status` | `VARCHAR(16)` | ya | 'OPEN' | — | — |

Unik: `UNIQUE (scope_id, name, period)`

**`mod_appraisals`** — migrasi `20261205000001_fase3_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `cycle_id` | `UUID` | ya | — | — | `mod_appraisal_cycles` |
| `employee_id` | `UUID` | ya | — | — | `mod_employees` |
| `kpi_score` | `INTEGER` | ya | — | — | — |
| `supervision_note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `status` | `VARCHAR(16)` | ya | 'DRAFT' | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (cycle_id, employee_id)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_appraisals.cycle_id` | `mod_appraisal_cycles` | `appraisals` | tidak |
| `mod_appraisals.employee_id` | `mod_employees` | `employees` | ya |
| `mod_appraisals.person_id` | `core_persons` | `core` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `APPRAISAL_EXISTS` | — | Penilaian untuk siklus ini sudah ada. | POST /appraisals; POST /appraisals/records |
| `CYCLE_EXISTS` | — | Siklus ini sudah ada. | POST /appraisals/cycles |
| `CYCLE_INCOMPLETE` | — | Nama dan periode wajib diisi. | POST /appraisals/cycles |
| `CYCLE_NOT_FOUND` | — | Buat siklus penilaian terlebih dahulu. | POST /appraisals; POST /appraisals/records |
| `EMPLOYEE_NOT_FOUND` | — | Pegawai tidak ditemukan. | POST /appraisals; POST /appraisals/records |
| `INVALID_SCORE` | — | Skor KPI harus antara 0 dan 100. | POST /appraisals; POST /appraisals/records |

### A.8 Konfigurasi UI web generik

Judul: **Penilaian Kinerja** — layar `/appraisals/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `siklus` | Siklus penilaian | `mod_appraisal_cycles` | ya |
| `penilaian` | Penilaian | `mod_appraisals` | ya |

<!-- AUTO:END -->
