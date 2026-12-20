# Cuti & Izin (Time Off) — `time_off`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `time_off` |
| Nama tampil | Cuti & Izin |
| Tier / kategori | Plugin / SDM |
| Prefix API | `/api/v1/time_off` |
| Crate | `mod-time-off` |
| Rute web | `/modules/time_off` (permohonan), `/modules/time_off/balances` (view `saldo`; status Belum) |
| Menu | Plugin › SDM › Cuti & Izin |
| Prasyarat (informasi) | `employees`, `attendance` |
| Status implementasi | Backend: kuota per jenis/periode, pengajuan swalayan, keputusan lewat approval `LEAVE` (outbox) + jalur langsung, pemicu guru pengganti, presensi `LEAVE` otomatis. UI web: generik (ajukan + Putuskan). Mobile: — |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Alokasi kuota cuti (PTO) dan izin pegawai, pengajuan swalayan, persetujuan, serta efek
otomatis ke presensi dan kebutuhan guru pengganti.

**Termasuk.** Jenis cuti, kuota per pegawai per periode, permohonan, keputusan, potong kuota, presensi
berstatus cuti, pemicu guru pengganti untuk jadwal mengajar.

**Tidak termasuk.** Penugasan guru pengganti di jadwal (`academic`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Kuota cuti | Kuota hari per pegawai per jenis per periode; unik. | Ada | BR-HR-03 |
| F-02 | Pengajuan swalayan | Pegawai mengajukan untuk dirinya; tanggal valid; tidak bentrok presensi; kuota cukup. | Ada | T-016, BR-HR-03 |
| F-03 | Approval berjenjang | Permohonan masuk kategori `LEAVE`; efek diterapkan worker outbox. | Ada | T-035 |
| F-04 | Keputusan langsung | SDM/atasan memutuskan lewat endpoint cuti (bukan diri sendiri). | Ada | BR-GOV-01 |
| F-05 | Potong kuota | Cuti disetujui menambah `used_days` (jenis berkuota). | Ada | BR-HR-03 |
| F-06 | Presensi cuti | Hari cuti tercatat di presensi metode `LEAVE`. | Ada | BR-HR-04 |
| F-07 | Pemicu guru pengganti | Cuti guru membuka pemicu `OPEN` untuk penugasan pengganti. | Ada | — |
| F-08 | Master jenis cuti | Jenis (tahunan, sakit, melahirkan, izin) dengan aturan berkuota/tidak, butuh lampiran. | Belum (teks bebas) | — |
| F-09 | Lampiran surat dokter | Unggah berkas untuk jenis tertentu. | Belum | — |
| F-10 | Kalender cuti tim | Tampilan kalender siapa cuti kapan. | Belum | — |
| F-11 | Batalkan permohonan | Pemohon membatalkan sebelum diputuskan. | Sebagian (lewat `POST /approvals/{id}/cancel`, status cuti tidak ikut) | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Kuota | `mod_time_off_balances` | unik `(scope_id, employee_id, leave_type, period)` | — |
| Permohonan | `mod_leave_requests` | — | `PENDING`, `APPROVED`, `REJECTED` |
| Pemicu pengganti | `mod_substitute_triggers` | — | `OPEN`, `ASSIGNED`, `CLOSED` |

Relasi: kuota, permohonan, pemicu → `mod_employees`; permohonan → `mod_approval_requests` (`approval_id`),
`decided_by` → `core_users`; pemicu → permohonan. Menulis `mod_attendance` (lintas modul, hutang SQL tercatat).

```mermaid
erDiagram
    mod_employees ||--o{ mod_time_off_balances : kuota
    mod_employees ||--o{ mod_leave_requests : cuti
    mod_leave_requests ||--o{ mod_substitute_triggers : pengganti
    mod_approval_requests ||--o| mod_leave_requests : approval_id
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/time_off` | list (tab: Permohonan saya, Perlu keputusan, Semua) | `HrRead` / pemohon | Sebagian |
| H-02 | `/modules/time_off/{id}` | detail | `HrRead` / pemohon | Belum |
| H-03 | `/modules/time_off/balances` | list + form (matriks pegawai × jenis) | `HrRead` | Belum |
| H-04 | `/modules/time_off/calendar` | custom (kalender) | `HrRead` | Belum |
| H-05 | `/modules/time_off/substitute-triggers` | list pemicu guru pengganti | `AcademicWrite` | Belum |

**H-01:** filter status, jenis, rentang tanggal, unit; kolom Pegawai (nama), Jenis, Mulai, Selesai,
Jumlah hari, Status, Approval (langkah); aksi **Setujui/Tolak** (yang berwenang), **Lihat**. Kondisi
kode: kolom ID pegawai (UUID), jenis, mulai, selesai, status; aksi Putuskan.

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Ajukan cuti | `POST /time_off/requests` (alias `POST /time_off`) | Pegawai (`employee_id`, otomatis = milik akun; ya), Jenis (`leave_type`, pilihan master; ya), Mulai/Selesai (`start_date`, `end_date`; ya), Alasan (`reason`), Lampiran (target) | `INVALID_DATE`, `INVALID_RANGE`, `NOT_YOUR_RECORD`, `ATTENDANCE_EXISTS`, `QUOTA_EXCEEDED` (BR-HR-03) | Ada (UI: UUID pegawai, jenis teks) |
| FM-02 Kuota | `POST /time_off/balances` | Pegawai (picker; ya), Jenis (ya), Periode (tahun; ya), Kuota hari (ya) | `INVALID_BALANCE`, `BALANCE_EXISTS` | Ada (API) |
| FM-03 Keputusan | `POST /time_off/requests/{id}/decide` | Keputusan (`decision` APPROVED/REJECTED; ya), Catatan (target) | `INVALID_DECISION`, `ALREADY_DECIDED`, `SELF_APPROVAL_FORBIDDEN`, `QUOTA_EXCEEDED` | Ada |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Konfirmasi | Endpoint | Status |
|---|---|---|---|---|---|
| A-01 | Lihat permohonan | `HrRead` / pemohon | — | `GET /time_off/requests` (alias `GET /time_off`) | Ada (tanpa saringan/izin baca) |
| A-02 | Ajukan cuti | `SelfService` | — | `POST /time_off/requests` (alias `POST /time_off`) | Ada |
| A-03 | Setujui / Tolak | `Approve` atau `HrWrite` (bukan pemohon) | ya | `POST /time_off/requests/{id}/decide` | Ada |
| A-04 | Lihat/atur kuota | `HrRead` / `HrWrite` | — | `GET /time_off/balances`, `POST /time_off/balances` | Ada (API) |
| A-05 | Batalkan permohonan | pemohon | ya | target `POST /time_off/requests/{id}/cancel` | Belum |
| A-06 | Ubah kuota | `HrWrite` | — | target `PATCH /time_off/balances/{id}` | Belum |
| A-07 | Portal pegawai: cuti saya | `PortalSelf` | — | `GET /portal/time_off/requests` | API Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Alokasi kuota massal | Semua pegawai aktif × jenis × periode (mis. 12 hari tahunan). | Belum |
| B-02 | Setujui massal | Permohonan terpilih (bukan milik sendiri). | Belum |
| B-03 | Ekspor rekap cuti | Per pegawai/periode. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Kuota | Ada | Ada | — | Belum | Belum (hanya bila `used_days` = 0) |
| Permohonan | Ada | Ada | Belum | keputusan Ada; ubah isi Tidak boleh setelah diajukan | batal Belum; hapus Tidak boleh |
| Pemicu pengganti | otomatis | Belum | Belum | Belum (ASSIGNED/CLOSED) | Tidak boleh |

## 10. Alur Status

Permohonan: `PENDING → APPROVED | REJECTED` (lewat approval `LEAVE` atau keputusan langsung; efek idempoten
`WHERE status = 'PENDING'`). Pemicu pengganti: `OPEN → ASSIGNED → CLOSED` (transisi Belum).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Pengajuan hanya untuk diri sendiri. | `NOT_YOUR_RECORD` | Ada |
| R-02 | Rentang tanggal valid; tidak bentrok presensi yang sudah ada. | `INVALID_DATE`, `INVALID_RANGE`, `ATTENDANCE_EXISTS` | Ada (catatan: cek bentrok membandingkan `employee_id` dengan `mod_attendance.person_id`, G-03) |
| R-03 | Kuota cukup saat mengajukan dan memutuskan. | `QUOTA_EXCEEDED` (BR-HR-03) | Ada |
| R-04 | Pemohon tidak memutuskan cutinya sendiri. | `SELF_APPROVAL_FORBIDDEN` (BR-GOV-01) | Ada |
| R-05 | Keputusan hanya sekali. | `ALREADY_DECIDED` | Ada |
| R-06 | Cuti disetujui menulis presensi `LEAVE` dan memotong kuota. | `apply_decision` | Ada |

## 12. Hak Akses

Ajukan: `SelfService`. Putuskan: `Approve` atau `HrWrite` (ADMIN, HR, PRINCIPAL). Kuota: `HrWrite`.
Lihat: target pemohon melihat miliknya, HR/atasan melihat timnya (kode: semua login, G-02).

## 13. Integrasi, Audit, dan Notifikasi

`approvals` (kategori `LEAVE`), `attendance` (presensi `LEAVE`), `academic` (pemicu → guru pengganti).
Audit domain `LEAVE_DECIDE` + gateway. Notifikasi (target): atasan — permohonan baru; pemohon — keputusan;
wakasek kurikulum — butuh pengganti.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Master jenis cuti & lampiran belum ada. | Jenis tidak seragam; aturan berkuota tidak terkendali. | P2 | — |
| G-02 | Daftar permohonan tanpa saringan pemohon/izin. | Semua pegawai melihat cuti semua orang. | P1 | §10 standar |
| G-03 | Cek bentrok presensi membandingkan `employee_id` dengan `person_id`. | Bentrok tidak terdeteksi. | P1 | catatan WP-1.3 |
| G-04 | Batalkan permohonan & proses pemicu pengganti belum ada. | — | P2 | — |
| G-05 | UI meminta UUID pegawai. | — | P2 | T-110 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `time_off` |
| Nama manifest | Time Off |
| Tier | Plugin |
| Kategori | SDM (`HumanResources`) |
| Crate | `mod-time-off` |
| Prefix API | `/api/v1/portal/time_off`, `/api/v1/time_off` |
| Prasyarat (informasi, tidak ditegakkan) | `employees`, `attendance` |
| Peran terkait | — |
| UI web generik `/modules/time_off` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 8 / 3 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/time_off` | `list_requests` | staff | HrRead | KeysetQuery | halaman `LeaveRow` | — | — |
| POST | `/time_off` | `create_request` | staff | SelfService; identitas: owns_employee | LeaveRequest | `LeaveRow` | gateway | — |
| GET | `/time_off/balances` | `list_balances` | staff | HrRead | KeysetQuery | halaman `BalanceRow` | — | — |
| POST | `/time_off/balances` | `create_balance` | staff | HrWrite | BalanceRequest | `BalanceRow` | gateway | — |
| GET | `/time_off/requests` | `list_requests` | staff | HrRead | KeysetQuery | halaman `LeaveRow` | — | — |
| POST | `/time_off/requests` | `create_request` | staff | SelfService; identitas: owns_employee | LeaveRequest | `LeaveRow` | gateway | — |
| POST | `/time_off/requests/{id}/decide` | `decide` | staff | Approve atau HrWrite; identitas: owns_employee | DecisionRequest | `LeaveRow` | domain + gateway | — |
| GET | `/portal/time_off/requests` | `portal_requests` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | Response | — | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /time_off`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`LeaveRequest`** — dipakai `POST /time_off`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `employee_id` | `Uuid` | ya | — |
| `leave_type` | `String` | ya | — |
| `start_date` | `String` | ya | — |
| `end_date` | `String` | ya | — |
| `reason` | `Option<String>` | tidak | — |

**`BalanceRequest`** — dipakai `POST /time_off/balances`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `employee_id` | `Uuid` | ya | — |
| `leave_type` | `String` | ya | — |
| `period` | `String` | ya | — |
| `quota_days` | `i32` | ya | — |

**`DecisionRequest`** — dipakai `POST /time_off/requests/{id}/decide`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `decision` | `String` | ya | — |

### A.4 DTO response

- **`LeaveRow`**: `id`, `employee_id`, `leave_type`, `start_date`, `end_date`, `reason`?, `status`, `created_at`
- **`BalanceRow`**: `id`, `employee_id`, `leave_type`, `period`, `quota_days`, `used_days`

### A.5 Tabel dan kolom

**`mod_leave_requests`** — migrasi `20261205000001_fase3_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `employee_id` | `UUID` | ya | — | — | `mod_employees` |
| `leave_type` | `VARCHAR(30)` | ya | — | — | — |
| `start_date` | `DATE` | ya | — | — | — |
| `end_date` | `DATE` | ya | — | — | — |
| `reason` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'PENDING' | `PENDING`, `APPROVED`, `REJECTED` | — |
| `decided_by` | `UUID` | tidak | — | — | `core_users` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `approval_id` | `UUID` | tidak | — | — | `mod_approval_requests` |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`mod_substitute_triggers`** — migrasi `20261205000001_fase3_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `leave_request_id` | `UUID` | ya | — | — | `mod_leave_requests` |
| `employee_id` | `UUID` | ya | — | — | `mod_employees` |
| `start_date` | `DATE` | ya | — | — | — |
| `end_date` | `DATE` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'OPEN' | `OPEN`, `ASSIGNED`, `CLOSED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`mod_time_off_balances`** — migrasi `20261205000001_fase3_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `employee_id` | `UUID` | ya | — | — | `mod_employees` |
| `leave_type` | `VARCHAR(30)` | ya | — | — | — |
| `period` | `VARCHAR(20)` | ya | — | — | — |
| `quota_days` | `INTEGER` | ya | — | — | — |
| `used_days` | `INTEGER` | ya | 0 | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (scope_id, employee_id, leave_type, period)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_leave_requests.employee_id` | `mod_employees` | `employees` | ya |
| `mod_leave_requests.decided_by` | `core_users` | `core` | tidak |
| `mod_leave_requests.approval_id` | `mod_approval_requests` | `approvals` | ya |
| `mod_leave_requests.person_id` | `core_persons` | `core` | tidak |
| `mod_substitute_triggers.leave_request_id` | `mod_leave_requests` | `time_off` | tidak |
| `mod_substitute_triggers.employee_id` | `mod_employees` | `employees` | ya |
| `mod_substitute_triggers.person_id` | `core_persons` | `core` | tidak |
| `mod_time_off_balances.employee_id` | `mod_employees` | `employees` | ya |
| `mod_time_off_balances.person_id` | `core_persons` | `core` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ALREADY_DECIDED` | — | Permohonan sudah diputuskan. | POST /time_off/requests/{id}/decide |
| `ATTENDANCE_EXISTS` | — | Sudah ada presensi pada rentang tanggal ini. | POST /time_off; POST /time_off/requests |
| `BALANCE_EXISTS` | — | Kuota periode ini sudah ada. | POST /time_off/balances |
| `INVALID_BALANCE` | — | Jenis cuti, periode, dan kuota wajib valid. | POST /time_off/balances |
| `INVALID_DATE` | — | Tanggal harus YYYY-MM-DD. | POST /time_off; POST /time_off/requests |
| `INVALID_DECISION` | — | Keputusan cuti hanya APPROVED atau REJECTED. | POST /time_off/requests/{id}/decide |
| `INVALID_RANGE` | — | Tanggal akhir harus sama atau setelah tanggal mulai. | POST /time_off; POST /time_off/requests |
| `LEAVE_NOT_FOUND` | — | Permohonan tidak ditemukan. | POST /time_off/requests/{id}/decide |
| `NOT_YOUR_RECORD` | — | Cuti hanya dapat diajukan untuk pegawai milik akun ini. | POST /time_off; POST /time_off/requests |
| `QUOTA_EXCEEDED` | BR-HR-03 | Kuota cuti tidak mencukupi. | POST /time_off; POST /time_off/requests; POST /time_off/requests/{id}/decide |
| `SELF_APPROVAL_FORBIDDEN` | BR-GOV-01 | Pegawai tidak dapat memutuskan cutinya sendiri. | POST /time_off/requests/{id}/decide |

### A.8 Konfigurasi UI web generik

Judul: **Cuti & Izin** — layar `/time_off/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `permohonan` | Permohonan cuti | `mod_leave_requests` | ya |
| `kalender` | Kalender cuti | `mod_leave_requests` | ya |
| `saldo` | Saldo cuti | `mod_time_off_balances` | ya |
| `pengganti` | Pemicu guru pengganti | `mod_substitute_triggers` | ya |

<!-- AUTO:END -->
