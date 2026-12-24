# Presensi — `attendance`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `attendance` |
| Nama tampil | Presensi |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/attendance` |
| Crate | `mod-attendance` |
| Rute web | `/modules/attendance` (harian), `/modules/attendance/rekap` (target); mobile `absen.tsx` |
| Menu | Plugin › Pendidikan › Presensi |
| Terkait | `time_off` (presensi `LEAVE`), `services/face-recognition` (wajah, target), `pos-hardware-bridge` (sidik jari/RFID) |
| Status implementasi | Backend: presensi harian GTK/siswa (manual, QR, RFID, GPS dengan geofence, sidik jari lewat perangkat), satu presensi per orang per hari. UI web: generik. Mobile: `absen.tsx`. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Mencatat kehadiran harian GTK dan siswa dari berbagai metode, menegakkan geofence
lokasi, dan menyediakan rekap untuk wali kelas, SDM, dan payroll.

**Termasuk.** Presensi masuk (dan pulang, target), metode, lokasi, status (hadir, terlambat, izin,
sakit, alpa, cuti), rekap harian/bulanan, presensi per rombel/jadwal, koreksi oleh admin.

**Tidak termasuk.** Permohonan cuti (`time_off`), BAP kuliah (`academic`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Presensi harian | Satu catatan per orang per tanggal; jenis GTK/STUDENT. | Ada | FR-EDU-04 |
| F-02 | Multi metode | MANUAL, QR, RFID, GPS, FINGERPRINT; `LEAVE` hanya dari `time_off`. | Ada | — |
| F-03 | Geofence GPS | GPS wajib lat/long dan berada dalam radius lembaga (`core_institutions.geofence_radius_m`). | Ada | BR-ATT-01 |
| F-04 | Sidik jari perangkat | Presensi dari perangkat (wajib `device_id`). | Ada | — |
| F-05 | Status kehadiran | Hadir, terlambat, izin, sakit, alpa, cuti; jam batas terlambat per lembaga. | Sebagian (kolom `status` default `PRESENT`, tanpa aturan) | — |
| F-06 | Presensi pulang | Jam pulang lewat presensi mandiri dari HP; durasi belum dihitung. | Sebagian | — |
| F-12 | Presensi mandiri dari HP | Pegawai mencatat jam masuk dan pulang sendiri. Pegawai, tanggal, dan jam diambil dari server; HP hanya mengirim posisi. Ditolak bila lokasi lembaga belum diatur (Pengaturan > Lokasi presensi), posisi palsu, atau di luar radius. Siswa dan wali hanya melihat riwayat. | Ada | BR-ATT-01 |
| F-07 | Presensi per rombel/mapel | Wali kelas/guru mencentang siswa per sesi. | Belum | — |
| F-08 | Rekap | Rekap harian/bulanan per orang, rombel, unit; ekspor. | Belum | — |
| F-09 | Koreksi presensi | Admin mengoreksi dengan alasan (diaudit). | Belum | — |
| F-10 | Absensi wajah (foto kelompok) | Pengenalan wajah via layanan `face-recognition`. | Belum | 00 REFERENCE/03 |
| F-11 | Pemilih orang | Orang dipilih lewat NIK/nama atau kartu, bukan UUID. | Belum | §11 standar |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Presensi | `mod_attendance` | unik `(scope_id, person_id, attendance_date)` | `status` (default `PRESENT`, tanpa CHECK) |

Kolom penting: `person_id` (tanpa FK; id siswa untuk `STUDENT`, id pegawai untuk `GTK`, K-78), `person_type`,
`method`, `check_in`, `latitude`, `longitude`. Ditulis juga oleh `time_off` (metode `LEAVE`).

```mermaid
erDiagram
    mod_attendance }o..|| core_persons : "person_id (target FK)"
    mod_leave_requests ||..o{ mod_attendance : "cuti -> LEAVE"
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/attendance` | list harian (filter tanggal) | `AcademicRead`/`HrRead` | Sebagian |
| H-02 | `/modules/attendance/kelas` | custom (lembar centang per rombel) | `AcademicWrite` | Belum |
| H-03 | `/modules/attendance/rekap` | report | `AcademicRead`/`HrRead` | Belum |
| H-04 | mobile `absen.tsx` | custom (QR/GPS) | `SelfService` | Ada |
| H-05 | `/modules/attendance/kiosk` | custom (kios RFID/sidik jari/QR) | perangkat | Belum |

**H-01:** filter tanggal (`GET /attendance?date=`), jenis, metode, status, rombel/unit; kolom Nama, Jenis,
Metode, Jam masuk, Status, Lokasi (jarak dari lembaga); aksi Koreksi (target). Kondisi kode: kolom ID
orang (UUID), jenis, tanggal, metode, check-in.

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Presensi | `POST /attendance` | Orang (`person_id`, picker NIK/nama/kartu; ya), Jenis (`person_type`; ya), Tanggal (`attendance_date`; ya), Metode (`method`; ya), Latitude/Longitude (wajib untuk GPS) | `INVALID_METHOD`, `INVALID_PERSON_TYPE`, `INVALID_DATE`, `GPS_REQUIRED`, `OUTSIDE_GEOFENCE` (BR-ATT-01), `ALREADY_RECORDED` | Ada (UI: UUID) |
| FM-02 Sidik jari | `POST /attendance/fingerprint` | Orang, jenis, tanggal (ya), Perangkat (`device_id`; ya) | `DEVICE_REQUIRED` + aturan FM-01 | Ada (API) |
| FM-03 Koreksi (target, belum ada di kode) | `PATCH /attendance/{id}` | Status, jam, alasan (ya) | alasan wajib | Belum |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Lihat presensi harian | `AcademicRead`/`HrRead` | `GET /attendance` | Ada (tanpa izin baca khusus) |
| A-02 | Catat presensi | `AcademicWrite` | `POST /attendance` | Ada |
| A-03 | Presensi sidik jari (perangkat) | `AcademicWrite` | `POST /attendance/fingerprint` | Ada (API) |
| A-04 | Koreksi | `Manage` | target, belum ada di kode: `PATCH /attendance/{id}` | Belum |
| A-05 | Simpan lembar kelas | `AcademicWrite` | target, belum ada di kode: `POST /attendance/bulk` | Belum |
| A-06 | Ekspor rekap | `AcademicRead` | target, belum ada di kode: `GET /attendance/export` | Belum |
| A-07 | Portal siswa/pegawai: presensi sendiri | `PortalSelf` / `SelfService` | `GET /portal/attendance` | Ada |
| A-08 | Keadaan presensi hari ini | `PortalSelf` / `SelfService` | `GET /portal/attendance/today` | Ada |
| A-09 | Catat jam masuk sendiri | akun yang terhubung ke data pegawai | `POST /portal/attendance/check-in` | Ada |
| A-10 | Catat jam pulang sendiri | akun yang terhubung ke data pegawai | `POST /portal/attendance/check-out` | Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Presensi kelas massal | Satu kiriman berisi status semua siswa rombel per tanggal; idempoten. | Belum |
| B-02 | Impor log mesin | CSV/ekspor mesin sidik jari (NIK/ID perangkat, waktu). | Belum |
| B-03 | Ekspor rekap | Per bulan × orang. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Presensi | Ada `POST /attendance`, `POST /attendance/fingerprint` | Ada `GET /attendance` | — | koreksi Belum | **Tidak boleh** (koreksi dengan alasan) |

## 10. Alur Status

Tidak ada alur. Target nilai `status`: `PRESENT`, `LATE`, `PERMIT`, `SICK`, `ABSENT`, `LEAVE` dengan CHECK.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Satu presensi per orang per hari. | UNIQUE → `ALREADY_RECORDED` | Ada |
| R-02 | Metode & jenis valid. | `INVALID_METHOD`, `INVALID_PERSON_TYPE` | Ada |
| R-03 | GPS wajib koordinat dan dalam radius lembaga. | `GPS_REQUIRED`, `OUTSIDE_GEOFENCE` (BR-ATT-01) | Ada |
| R-04 | Sidik jari wajib ID perangkat. | `DEVICE_REQUIRED` | Ada |
| R-05 | Presensi idempoten. | `Idempotency-Key` wajib pada `POST /attendance` | Ada |
| R-06 | Terlambat dihitung dari jam batas lembaga. | target | Belum |

## 12. Hak Akses

Lihat: `AcademicRead`/`HrRead` (target; kode hanya login). Catat: `AcademicWrite` (kode). Target: presensi
mandiri GTK/siswa via mobile memakai `SelfService` dengan identitas dari token (saat ini mobile memakai
endpoint ber-`AcademicWrite`).

## 13. Integrasi, Audit, dan Notifikasi

`time_off` (presensi `LEAVE`), `payroll` (jam kerja, target), `academic` (presensi per jadwal, target),
`face-recognition` (target). Audit gateway (koordinat tercatat). Notifikasi (target): wali — anak tidak hadir.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | `person_id` tanpa FK. Artinya sudah satu: id siswa atau id pegawai, diperiksa saat dicatat (K-78). | Baris tetap ada bila orangnya dihapus. | P3 | T-102 |
| G-02 | Presensi mandiri memakai izin `AcademicWrite`, bukan `SelfService` + identitas token. | Siapa pun ber-izin tulis dapat mencatat orang lain. | P1 | T-016 |
| G-03 | Status kehadiran, pulang, koreksi, rekap belum ada. | Rekap bulanan manual. | P1 | — |
| G-04 | Lembar kelas & kios belum ada; UI meminta UUID. | — | P2 | T-110 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `attendance` |
| Nama manifest | Presensi |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-attendance` |
| Prefix API | `/api/v1/attendance`, `/api/v1/portal/attendance` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/attendance` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 7 / 1 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/attendance` | `list` | staff | AcademicRead + HrRead | DateQuery | halaman `AttendanceRow` | — | — |
| POST | `/attendance` | `create` | staff | AcademicWrite | CreateRequest | `AttendanceRow` | gateway | wajib |
| POST | `/attendance/fingerprint` | `fingerprint` | staff | AcademicWrite | FingerprintRequest | `AttendanceRow` | gateway | — |
| GET | `/portal/attendance` | `portal_attendance` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | Response | — | — |
| GET | `/portal/attendance/today` | `today` | portal | terautentikasi (tanpa izin khusus) | — | `TodayDto` | — | — |
| POST | `/portal/attendance/check-in` | `check_in` | portal | SelfService | PositionRequest | `TodayRow` | domain + gateway | — |
| POST | `/portal/attendance/check-out` | `check_out` | portal | SelfService | PositionRequest | `TodayRow` | domain + gateway | — |

### A.3 DTO request

**`DateQuery`** — dipakai `GET /attendance`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `date` | `Option<String>` | tidak | — |

**`CreateRequest`** — dipakai `POST /attendance`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `person_id` | `Uuid` | ya | — |
| `person_type` | `String` | ya | — |
| `attendance_date` | `String` | ya | — |
| `method` | `String` | ya | — |
| `latitude` | `Option<f64>` | tidak | — |
| `longitude` | `Option<f64>` | tidak | — |
| `status` | `Option<String>` | tidak | `PRESENT` when empty. |
| `check_in` | `Option<String>` | tidak | The moment of recording when empty. |
| `note` | `Option<String>` | tidak | — |

**`FingerprintRequest`** — dipakai `POST /attendance/fingerprint`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `person_id` | `Uuid` | ya | — |
| `person_type` | `String` | ya | — |
| `attendance_date` | `String` | ya | — |
| `device_id` | `String` | ya | — |

**`KeysetQuery`** — dipakai `GET /portal/attendance`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`PositionRequest`** — dipakai `POST /portal/attendance/check-in`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `latitude` | `f64` | ya | — |
| `longitude` | `f64` | ya | — |
| `mocked` | `bool` | tidak | Android reports positions that come from a mock location app. |

### A.4 DTO response

- **`AttendanceRow`**: `id`, `person_id`, `person_name`?, `person_type`, `attendance_date`, `method`, `check_in`, `check_out`?, `latitude`?, `longitude`?, `status`, `note`?
- **`TodayDto`**: `date`, `timezone`, `employee_id`?, `radius_m`?, `record`?, `can_check_in`, `can_check_out`, `message`?
- **`TodayRow`**: `id`, `attendance_date`, `status`, `method`, `check_in`, `check_out`?

### A.5 Tabel dan kolom

**`mod_attendance`** — migrasi `20261203000001_fase1_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `person_id` | `UUID` | ya | — | — | — |
| `person_type` | `VARCHAR(20)` | ya | — | `GTK`, `STUDENT` | — |
| `attendance_date` | `DATE` | ya | — | — | — |
| `method` | `VARCHAR(20)` | ya | — | `MANUAL`, `QR`, `RFID`, `GPS`, `FINGERPRINT`, `LEAVE` | — |
| `check_in` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `latitude` | `DOUBLE PRECISION` | tidak | — | — | — |
| `longitude` | `DOUBLE PRECISION` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `status` | `VARCHAR(20)` | ya | 'PRESENT' | — | — |
| `check_out` | `TIMESTAMPTZ` | tidak | — | — | — |
| `note` | `VARCHAR(300)` | tidak | — | — | — |
| `schedule_id` | `UUID` | tidak | — | — | `edu_schedules` |

Unik: `UNIQUE (scope_id, person_id, attendance_date)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_attendance.schedule_id` | `edu_schedules` | `academic` | ya |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ALREADY_RECORDED` | — | Presensi untuk orang dan tanggal ini sudah ada. | POST /attendance; POST /attendance/fingerprint; POST /portal/attendance/check-in |
| `CHECK_IN_FIRST` | — | Catat kehadiran masuk dulu sebelum mencatat jam pulang. | POST /portal/attendance/check-out |
| `CHECK_OUT_CLOSED` | — | Jam pulang hari ini sudah tercatat atau Anda sedang cuti. | POST /portal/attendance/check-out |
| `DEVICE_REQUIRED` | — | device_id wajib diisi. | POST /attendance/fingerprint |
| `GPS_INVALID` | — | Lokasi dari perangkat tidak valid. Coba lagi. | POST /portal/attendance/check-in; POST /portal/attendance/check-out |
| `GPS_REQUIRED` | — | Presensi GPS memerlukan garis lintang dan garis bujur. | POST /attendance; POST /attendance/fingerprint |
| `INSTITUTION_NOT_FOUND` | — | Lembaga tidak ditemukan. | GET /portal/attendance/today; POST /portal/attendance/check-in; POST /portal/attendance/check-out |
| `INSTITUTION_REQUIRED` | — | Presensi mandiri hanya tersedia di lembaga, bukan di yayasan. | GET /portal/attendance/today; POST /portal/attendance/check-in; POST /portal/attendance/check-out |
| `INVALID_CHECK_IN` | — | Jam masuk tidak valid. | POST /attendance; POST /attendance/fingerprint |
| `INVALID_DATE` | — | Tanggal tidak valid. | GET /attendance; POST /attendance; POST /attendance/fingerprint |
| `INVALID_METHOD` | — | Metode harus MANUAL, QR, RFID, GPS, atau FINGERPRINT. | POST /attendance; POST /attendance/fingerprint |
| `INVALID_PERSON_TYPE` | — | Jenis orang harus GTK atau STUDENT. | POST /attendance; POST /attendance/fingerprint |
| `INVALID_STATUS` | — | Status harus hadir, cuti resmi, atau alpa. | POST /attendance; POST /attendance/fingerprint |
| `LOCATION_MOCKED` | BR-ATT-01 | Lokasi berasal dari aplikasi lokasi palsu. Matikan aplikasi itu, lalu coba lagi. | POST /portal/attendance/check-in; POST /portal/attendance/check-out |
| `LOCATION_NOT_SET` | — | — | POST /portal/attendance/check-in; POST /portal/attendance/check-out |
| `OUTSIDE_GEOFENCE` | BR-ATT-01 | Lokasi Anda {:.0} m dari lembaga, batas {radius} m. | POST /attendance; POST /attendance/fingerprint; POST /portal/attendance/check-in; POST /portal/attendance/check-out |

### A.8 Konfigurasi UI web generik

Judul: **Presensi** — layar `/attendance/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `rekap` | Rekap harian | `mod_attendance` | ya |
| `catatan` | Catatan presensi | `mod_attendance` | ya |

<!-- AUTO:END -->
