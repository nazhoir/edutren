# Pegawai / GTK — `employees`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `employees` |
| Nama tampil | Pegawai (GTK: guru, dosen, ustadz, instruktur, tenaga kependidikan) |
| Tier / kategori | Inti / SDM |
| Prefix API | `/api/v1/employees` |
| Crate | `mod-employees` |
| Rute web | `/modules/employees` (daftar), `/modules/employees/{id}` (detail, target) |
| Menu | Modul Inti › SDM › Pegawai |
| Prasyarat | — (modul data pokok). Penerbitan SK memakai `letters`/`sign`; mode MANAGED memakai `approvals`. |
| Dirujuk oleh | 12 tabel di 8 modul (lihat 4.2) |
| Peran terkait | `HR` (SDM), `STAFF` (staf) |
| Status implementasi | Backend: buat (dengan validasi profil lengkap), daftar keyset, riwayat pendidikan, SK. UI web: halaman generik (form **tidak memenuhi** kontrak API, lihat G-01). Mobile: — |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Direktori induk SDM/GTK per ruang kerja berbasis NIK, lengkap dengan biodata, riwayat
pendidikan bertervalidasi ijazah, penugasan, dan SK. Menjadi sumber `employee_id` bagi cuti,
gaji, penilaian, klaim biaya, jadwal mengajar, wali kelas, BK, dan ekstrakurikuler.

**Pengguna.** Admin SDM/TU yayasan atau lembaga, kepala lembaga (persetujuan), pegawai (portal
swalayan: data sendiri).

**Termasuk.** Biodata, alamat, keluarga, riwayat pendidikan + ijazah, penugasan (fungsi, jabatan,
status kepegawaian, tempat tugas, tugas utama), SK pengangkatan/tugas, status kepegawaian,
alur persetujuan yayasan untuk lembaga MANAGED.

**Tidak termasuk.** Rekrutmen (`recruitment`), cuti (`time_off`), gaji (`payroll`), penilaian
(`appraisals`), presensi (`attendance`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Profil induk NIK | Satu baris per pegawai per ruang kerja, unik `(scope_id, nik)`, tertaut `core_persons`. | Ada | BR-IDN-01, BR-EMP-01 |
| F-02 | Validasi profil lengkap | Tempat lahir, jenis kelamin L/P, status kawin (+nama pasangan bila Kawin), ≥ 2 riwayat pendidikan: SD/MI dan SLTA ke atas; jenjang SLTA ke atas wajib nomor + scan ijazah; PT wajib tahun masuk. | Ada | BR-HR-01 |
| F-03 | Nama dari akun NIK | `full_name` boleh kosong bila NIK sudah terdaftar sebagai pengguna. | Ada | migrasi `20261210000023` |
| F-04 | Riwayat pendidikan | Daftar jenjang, tahun masuk/lulus, nomor & berkas ijazah. | Ada (baca); ubah Belum | — |
| F-05 | Penerbitan SK | Lembaga MANAGED: ajukan approval `SK_REVIEW` → setelah disetujui terbit SK (`letters`) dan pegawai `ACTIVE`; lainnya: terbit langsung. | Ada | BR-HR-02, T-031 |
| F-06 | Penugasan | Fungsi (pendidik/tendik), jabatan, status kepegawaian (GTY/PTY/GTT/PTT/DPK), TMT, tempat tugas, tugas utama, nomor/tanggal/jenis/berkas SK. | Belum (hanya `position` teks) | 00 REFERENCE/01 §3 |
| F-07 | Alamat & keluarga | Alamat lengkap, data pasangan/anak. | Sebagian (`spouse_name` saja) | 00 REFERENCE/01 §2 |
| F-08 | Detail & ubah pegawai | Detail dengan tab dari modul lain; ubah biodata/penugasan. | Belum | T-110 |
| F-09 | Status kepegawaian | Aktif, cuti panjang, nonaktif, pensiun, berhenti, meninggal. | Belum | — |
| F-10 | Pencarian & filter | Cari nama/NIK/NIP; filter status, jabatan, unit. | Belum | — |
| F-11 | Impor/ekspor | Impor biodata + pendidikan; ekspor direktori. | Belum | §9 standar |
| F-12 | Swalayan pegawai | Pegawai melihat profil sendiri dan mengajukan perubahan data. | Belum | T-112 |
| F-13 | Undang akun | Undang pegawai sebagai pengguna dengan peran sesuai modul aktif. | Sebagian (lewat halaman pengguna inti, tidak dari detail pegawai) | `GET /roles` |

## 4. Entitas dan Relasi

### 4.1 Entitas

| Entitas | Tabel | Deskripsi | Kunci/unik | Siklus |
|---|---|---|---|---|
| Pegawai | `mod_employees` | Keanggotaan seseorang sebagai GTK di satu ruang kerja. | PK `id`; unik `(scope_id, nik)` | `status`: `ACTIVE`, `PENDING_SK`, `REJECTED_SK` (tanpa CHECK) |
| Riwayat pendidikan | `mod_employee_educations` | Satu baris per jenjang per pegawai. | unik `(employee_id, level)` | — |
| Penugasan (target) | `mod_employee_assignments` | Fungsi, jabatan, status kepegawaian, TMT, tempat tugas, SK. | — | `PROPOSED → ACTIVE → ENDED` |
| Data orang (inti) | `core_persons` | Identitas lintas modul. | `nik` | — |

### 4.2 Relasi

| Relasi | Kardinalitas | Ketentuan |
|---|---|---|
| `mod_employees.person_id` → `core_persons` | banyak : satu | diisi saat buat. |
| `mod_employees.sk_letter_id` → `mod_letters` | satu : satu | diisi saat SK terbit lewat approval. |
| `mod_employee_educations.employee_id` → `mod_employees` | satu pegawai : banyak | dibuat bersama pegawai. |
| Masuk dari modul lain | satu pegawai : banyak | `expenses` (`mod_expense_claims`), `time_off` (`mod_time_off_balances`, `mod_leave_requests`, `mod_substitute_triggers`), `payroll` (`mod_payslips`), `recruitment` (`mod_applicants.converted_employee_id`), `appraisals` (`mod_appraisals`), `academic` (`edu_study_groups.homeroom_employee_id`, `edu_schedules`, `edu_schedule_substitutions`), `counseling` (`bk_sessions.counselor_employee_id`), `student_affairs` (`saf_extracurriculars.coach_employee_id`). |

Pegawai tidak dihapus fisik (dirujuk 12 tabel); gunakan status.

```mermaid
erDiagram
    core_persons ||--o{ mod_employees : person_id
    mod_employees ||--o{ mod_employee_educations : riwayat
    mod_letters ||--o| mod_employees : sk_letter_id
    mod_employees ||--o{ mod_leave_requests : cuti
    mod_employees ||--o{ mod_payslips : gaji
    mod_employees ||--o{ edu_schedules : mengajar
```

### 4.3 Jabatan & mutasi (migrasi 20261210000033)

| Entitas | Tabel | Siklus/opsi | Rujukan |
|---|---|---|---|
| Jabatan | `hr_positions` | `kind`: STRUKTURAL, FUNGSIONAL, TUGAS_TAMBAHAN; `level`: YAYASAN/LEMBAGA; ACTIVE/INACTIVE | — |
| Penugasan jabatan | `hr_position_assignments` | `PLANNED → ACTIVE → ENDED`; SK, mulai, selesai | `mod_employees`, `hr_positions` |
| Mutasi pegawai | `hr_transfers` | `DRAFT → SUBMITTED → APPROVED → DONE` (`REJECTED`); `kind`: MUTASI, TUGAS_TAMBAHAN | `mod_employees`, `core_institutions` |

Semua ditulis lewat `/api/v1/rows/employees/<tabel>`; pegawai tetap tidak dihapus fisik.

## 5. Halaman dan UI

| ID | Rute web | Jenis | Entitas | Izin lihat | Status |
|---|---|---|---|---|---|
| H-01 | `/modules/employees` | list | pegawai | `HrRead` | Sebagian |
| H-02 | `/modules/employees/{id}` | detail | pegawai | `HrRead` | Belum |
| H-03 | `/modules/employees/baru` | form (bertahap) | pegawai + pendidikan + penugasan | `HrWrite` | Belum (form generik tidak lengkap) |
| H-04 | `/modules/employees/{id}/ubah` | form | pegawai | `HrWrite` | Belum |
| H-05 | `/modules/employees/sk` | list | pegawai `PENDING_SK` + approval | `HrWrite`/`Approve` | Belum |
| H-06 | `/portal/employees/saya` | detail | profil sendiri | `SelfService` | Belum |

### 5.1 H-01 Daftar Pegawai
- Kartu: jumlah aktif, menunggu SK, per fungsi (pendidik/tendik).
- Cari: nama, NIK (termasker), NIP/NUPTK (target). Filter: status, fungsi, jabatan, unit (yayasan).
- Kolom: NIK, Nama, Jabatan, Status kepegawaian, Status (teks), TMT.
- Paginasi keyset (`GET /employees?cursor=&limit=`), 50 per halaman.
- Aksi baris: **Lihat**, **Ubah**; Lainnya: **Ajukan/Terbitkan SK**, **Undang akun**.
- Aksi massal: ekspor terpilih, undang akun massal, ubah status.
- Kondisi kode: tabel generik 4 kolom (NIK, Nama, Jabatan, Status) + aksi "Buat SK".

### 5.2 H-02 Detail Pegawai
- Header: nama, NIK termasker, jabatan, status, unit.
- Tab: **Biodata**, **Pendidikan** (`GET /employees/{id}/educations`), **Penugasan & SK**
  (riwayat SK + tautan dokumen `letters`/`sign`), **Cuti** (slot `time_off`), **Gaji** (slot `payroll`,
  izin keuangan), **Penilaian** (slot `appraisals`), **Jadwal Mengajar** (slot `academic`),
  **Klaim** (slot `expenses`), **Riwayat** (audit).
- Tombol: Ubah, Terbitkan SK, Ubah status, Undang akun.

### 5.3 H-03 Form Tambah (bertahap)
Langkah: (1) Cek NIK — bila sudah ada data orang, tarik profil; (2) Biodata; (3) Alamat & keluarga;
(4) Riwayat pendidikan (tabel baris, unggah ijazah); (5) Penugasan & SK; (6) Tinjau & simpan.

## 6. Form dan Input

### FM-01 Tambah Pegawai — `POST /employees`

| Label | Field API | Input | Wajib | Validasi/aturan | Sumber/default | Status |
|---|---|---|---|---|---|---|
| NIK | `nik` | `EntityPicker` data orang (cari NIK/nama) | ya | 16 digit (`INVALID_NIK`); unik (`NIK_ALREADY_USED`) | — | Sebagian (teks) |
| Nama lengkap | `full_name` | teks | ya bila NIK belum terdaftar | `NAME_REQUIRED` (BR-EMP-01) | dari akun pemilik NIK | Ada |
| Tempat lahir | `birth_place` | teks | ya | tidak kosong | dari data orang | Ada (API) / Belum (UI) |
| Tanggal lahir | `birth_date` | tanggal | ya | `YYYY-MM-DD` (`INVALID_BIRTH_DATE`) | dari data orang | Ada |
| Jenis kelamin | `gender` | pilihan L/P | ya | `L` atau `P` | dari data orang | Ada (API) / Belum (UI) |
| Status perkawinan | `marital_status` | pilihan (Belum Kawin, Kawin, Cerai Hidup, Cerai Mati) | ya | — | — | Ada (API) / Belum (UI) |
| Nama pasangan | `spouse_name` | teks | ya bila Kawin | — | — | Ada (API) / Belum (UI) |
| Pendidikan terakhir (ringkas) | `education` | teks (terisi dari riwayat) | tidak | maks 120 | jenjang tertinggi | Ada |
| Jabatan | `position` | pilihan jabatan per jenis lembaga | tidak | maks 120 | — | Sebagian (teks) |
| Riwayat pendidikan | `educations[]` | tabel baris: jenjang (pilihan), tahun masuk, tahun lulus, nomor ijazah, berkas ijazah (`FileUploader`) | ya, ≥ 2 | SD/MI + SLTA ke atas; SLTA+ wajib nomor & scan; PT wajib tahun masuk; tahun lulus > 0 (`HR_PROFILE_INCOMPLETE` + `FieldError` per baris) | — | Ada (API) / Belum (UI) |
| Fungsi, status kepegawaian, TMT, tempat tugas, tugas utama, data SK | (target `assignment`) | pilihan/tanggal/berkas | ya | sesuai 00 REFERENCE/01 §3 | — | Belum |

### FM-02 Ubah Pegawai — target `PATCH /employees/{id}`
Biodata dan penugasan; NIK tidak dapat diubah. Riwayat pendidikan: tambah/ubah/hapus baris
(target `POST/PATCH/DELETE /employees/{id}/educations[/{edu_id}]`). Status: Belum.

### FM-03 Ubah Status — target `POST /employees/{id}/status`
Status baru, tanggal efektif, alasan, berkas pendukung. Status: Belum.

## 7. Tombol dan Aksi

| ID | Tombol | Lokasi | Izin | Konfirmasi | Endpoint | Efek | Status |
|---|---|---|---|---|---|---|---|
| A-01 | Tambah Pegawai | H-01 | `HrWrite` | — | `POST /employees` | pegawai + riwayat pendidikan + data orang; status `PENDING_SK` (MANAGED) atau `ACTIVE` | Ada (API); UI Sebagian |
| A-02 | Lihat daftar | H-01 | `HrRead` | — | `GET /employees` | daftar keyset | Ada (tanpa izin baca khusus) |
| A-03 | Lihat riwayat pendidikan | H-02 | `HrRead` | — | `GET /employees/{id}/educations` | daftar jenjang | Ada (tanpa izin baca khusus) |
| A-04 | Ajukan / Terbitkan SK | H-01, H-02 | `HrWrite` | ya, sebut nama & jabatan | `POST /employees/{id}/sk` | MANAGED: approval `SK_REVIEW`; selain itu surat SK terbit langsung | Ada |
| A-05 | Ubah | H-01, H-02 | `HrWrite` | — | target `PATCH /employees/{id}` | ubah biodata/penugasan | Belum |
| A-06 | Ubah status | H-02, massal | `HrWrite` | ya | target `POST /employees/{id}/status` | nonaktif/pensiun/berhenti | Belum |
| A-07 | Undang akun | H-02 | `Manage` | — | `POST /auth/users` (inti) | akun + peran | Sebagian (dari halaman Pengguna) |
| A-08 | Ekspor | H-01 | `HrRead` | — | target `GET /employees/export` | CSV/XLSX | Belum |
| A-09 | Impor | H-01 | `HrWrite` | ringkasan | target `POST /employees/import` | tambah massal | Belum |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Impor pegawai | Kunci NIK; kolom biodata + satu baris per jenjang pendidikan (atau berkas kedua untuk pendidikan); dry-run wajib karena BR-HR-01 ketat. | Belum |
| B-02 | Ekspor direktori | Kolom tabel + TMT, status kepegawaian, unit; NIK termasker. | Belum |
| B-03 | Undang akun massal | Pegawai terpilih tanpa akun → undangan dengan peran pilihan. | Belum |
| B-04 | Ajukan SK massal | Pegawai `PENDING_SK` terpilih → satu approval per pegawai. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip | Catatan |
|---|---|---|---|---|---|---|
| Pegawai | Ada `POST /employees` | Ada `GET /employees` (keyset) | Belum (target `GET /employees/{id}`) | Belum (target `PATCH /employees/{id}`) | Hapus **Tidak boleh** (dirujuk 12 tabel); nonaktif lewat status (Belum) | — |
| Riwayat pendidikan | Ada (bersama pegawai) | Ada `GET /employees/{id}/educations` | — | Belum | Belum (hanya bila tidak melanggar BR-HR-01) | — |
| SK | Ada `POST /employees/{id}/sk` | Belum (daftar SK per pegawai) | lewat `letters` | **Tidak boleh** (terbitkan ulang) | Pencabutan: Belum | — |

## 10. Alur Status

```mermaid
stateDiagram-v2
    [*] --> PENDING_SK: dibuat di lembaga MANAGED
    [*] --> ACTIVE: dibuat di yayasan/lembaga mandiri/afiliasi
    PENDING_SK --> ACTIVE: approval SK_REVIEW disetujui (SK terbit)
    PENDING_SK --> REJECTED_SK: approval ditolak
    REJECTED_SK --> PENDING_SK: perbaiki & ajukan ulang (target)
    ACTIVE --> INACTIVE: nonaktif (target)
    ACTIVE --> RETIRED: pensiun (target)
    ACTIVE --> TERMINATED: berhenti (target)
```

Transisi `PENDING_SK → ACTIVE/REJECTED_SK` dilakukan worker outbox (`apply_sk_decision`,
idempoten: hanya baris `PENDING_SK`). Status tanpa CHECK constraint (G-04).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | NIK 16 digit; unik per ruang kerja. | `INVALID_NIK` (BR-EMP-01), `NIK_ALREADY_USED` | Ada |
| R-02 | Profil lengkap sebelum disimpan (lihat F-02). | `HR_PROFILE_INCOMPLETE` (BR-HR-01) dengan `FieldError` per field/baris | Ada |
| R-03 | Nama wajib kecuali NIK terdaftar. | `NAME_REQUIRED` (BR-EMP-01) | Ada |
| R-04 | Lembaga MANAGED butuh persetujuan yayasan sebelum SK. | `requires_sk_approval` + approval `SK_REVIEW` (BR-HR-02) | Ada |
| R-05 | Efek keputusan SK idempoten. | `WHERE status = 'PENDING_SK'` | Ada |
| R-06 | Pegawai non-aktif tidak dapat dipilih untuk jadwal, cuti, gaji baru. | target | Belum |
| R-07 | SK yang terbit tidak diubah; koreksi = SK baru + pencabutan. | target | Belum |

## 12. Hak Akses

| Aksi | Izin | Peran bawaan | Catatan |
|---|---|---|---|
| Lihat daftar/detail/pendidikan | `HrRead` (target) | ADMIN, HR/SDM, PRINCIPAL/HEAD/KEPALA | Kode: hanya butuh login (G-03). |
| Tambah, ubah, SK | `HrWrite` | ADMIN, HR/SDM | — |
| Putuskan SK (approval) | `Approve` + peran langkah | PRINCIPAL/HEAD/KEPALA, ADMIN | lewat `approvals`. |
| Profil sendiri | `SelfService` | semua pegawai | target `/portal`. |

## 13. Integrasi, Audit, dan Notifikasi

- **Approvals:** `issue_request("employees", id, "SK_REVIEW")`; keputusan diterapkan worker outbox.
- **Letters/Sign:** `mod_letters::issue_letter` membuat surat SK; tanda tangan lewat `letters`/`sign`.
- **Recruitment:** konversi pelamar `HIRED` menjadi pegawai (`mod_applicants.converted_employee_id`).
- **Time Off, Payroll, Appraisals, Academic, Counseling, Student Affairs, Expenses:** merujuk `employee_id`.
- **Audit:** gateway untuk semua tulis; domain `SK_ISSUED` saat SK terbit lewat approval.
- **Notifikasi (target):** admin yayasan — SK menunggu; pegawai — SK terbit, undangan akun.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Form UI generik hanya mengirim 5 field; API mewajibkan `birth_place`, `gender`, `marital_status`, `educations` → tambah pegawai dari UI gagal. | Pegawai tidak dapat ditambah dari web. | P0 | T-111 |
| G-02 | Detail, ubah, status, penugasan belum ada. | Data tidak dapat dikoreksi; SK tanpa penugasan resmi. | P1 | T-110 |
| G-03 | `GET /employees` dan `/educations` tanpa izin baca khusus. | Data pribadi GTK terbaca semua pengguna login. | P1 | §10 standar |
| G-04 | Status tanpa CHECK; tidak ada status nonaktif/pensiun. | Pegawai keluar tetap aktif di pemilih modul lain. | P1 | — |
| G-05 | Impor/ekspor belum ada. | Input awal ratusan GTK manual. | P2 | §9 standar |
| G-06 | Unggah ijazah belum ada (field `diploma_key` dikirim sebagai teks kunci). | Validasi BR-HR-01 tidak dapat dipenuhi tanpa storage. | P1 | T-110 (`FileUploader`) |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `employees` |
| Nama manifest | Employees (GTK) |
| Tier | Inti (core) |
| Kategori | SDM (`HumanResources`) |
| Crate | `mod-employees` |
| Prefix API | `/api/v1/employees` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | `HR` (SDM), `STAFF` (Staf Tata Usaha) |
| UI web generik `/modules/employees` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 5 / 5 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/employees` | `list` | staff | HrRead | KeysetQuery | halaman `EmployeeRow` | — | — |
| POST | `/employees` | `create` | staff | HrWrite | CreateRequest | `EmployeeRow` | gateway | — |
| GET | `/employees/export` | `export_employees` | staff | HrRead | — | Response | — | — |
| GET | `/employees/{id}/educations` | `list_educations` | staff | HrRead | path:Uuid | daftar `EducationRow` | — | — |
| POST | `/employees/{id}/sk` | `create_sk` | staff | HrWrite | path:Uuid | `Value` | gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /employees`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateRequest`** — dipakai `POST /employees`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `nik` | `String` | ya | — |
| `full_name` | `String` | tidak | Boleh kosong bila NIK sudah terdaftar sebagai pengguna; nama diambil dari akun. |
| `birth_date` | `String` | ya | — |
| `education` | `Option<String>` | tidak | — |
| `position` | `Option<String>` | tidak | — |
| `birth_place` | `String` | ya | — |
| `gender` | `String` | ya | — |
| `marital_status` | `String` | ya | — |
| `spouse_name` | `Option<String>` | tidak | — |
| `educations` | `Vec<EducationInput>` | ya | — |

### A.4 DTO response

- **`EmployeeRow`**: `id`, `nik`, `full_name`, `birth_date`, `education`?, `position`?, `status`, `created_at`
- **`EducationRow`**: `id`, `employee_id`, `level`, `year_in`?, `year_out`, `diploma_number`?, `diploma_key`?, `created_at`

### A.5 Tabel dan kolom

**`hr_position_assignments`** — migrasi `20261210000033_employees_positions_transfers.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `employee_id` | `UUID` | ya | — | — | `mod_employees` |
| `position_id` | `UUID` | ya | — | — | `hr_positions` |
| `sk_number` | `VARCHAR(80)` | tidak | — | — | — |
| `starts_on` | `DATE` | ya | — | — | — |
| `ends_on` | `DATE` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `PLANNED`, `ACTIVE`, `ENDED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`hr_positions`** — migrasi `20261210000033_employees_positions_transfers.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `kind` | `VARCHAR(24)` | ya | — | `STRUKTURAL`, `FUNGSIONAL`, `TUGAS_TAMBAHAN` | — |
| `level` | `VARCHAR(16)` | ya | 'LEMBAGA' | `YAYASAN`, `LEMBAGA` | — |
| `equivalent_hours` | `INTEGER` | ya | 0 | — | — |
| `description` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`hr_transfers`** — migrasi `20261210000033_employees_positions_transfers.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `employee_id` | `UUID` | ya | — | — | `mod_employees` |
| `kind` | `VARCHAR(20)` | ya | — | `MUTASI`, `TUGAS_TAMBAHAN` | — |
| `from_unit_id` | `UUID` | tidak | — | — | `core_institutions` |
| `to_unit_id` | `UUID` | tidak | — | — | `core_institutions` |
| `position_label` | `VARCHAR(120)` | ya | — | — | — |
| `sk_number` | `VARCHAR(80)` | tidak | — | — | — |
| `effective_on` | `DATE` | ya | — | — | — |
| `reason` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | `DRAFT`, `SUBMITTED`, `APPROVED`, `DONE`, `REJECTED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`mod_employee_educations`** — migrasi `20261206000010_hr_education.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `employee_id` | `UUID` | ya | — | — | `mod_employees` |
| `level` | `VARCHAR(40)` | ya | — | — | — |
| `year_in` | `INTEGER` | tidak | — | — | — |
| `year_out` | `INTEGER` | ya | — | — | — |
| `diploma_number` | `TEXT` | tidak | — | — | — |
| `diploma_key` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (employee_id, level)`

**`mod_employees`** — migrasi `20261203000001_fase1_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `nik` | `VARCHAR(20)` | ya | — | — | — |
| `full_name` | `VARCHAR(200)` | ya | — | — | — |
| `birth_date` | `DATE` | ya | — | — | — |
| `education` | `VARCHAR(120)` | tidak | — | — | — |
| `position` | `VARCHAR(120)` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'ACTIVE' | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `birth_place` | `VARCHAR(100)` | tidak | — | — | — |
| `gender` | `CHAR(1)` | tidak | — | — | — |
| `marital_status` | `VARCHAR(20)` | tidak | — | — | — |
| `spouse_name` | `VARCHAR(200)` | tidak | — | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |
| `sk_letter_id` | `UUID` | tidak | — | — | `mod_letters` |
| `sk_issued_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `nip` | `VARCHAR(30)` | tidak | — | — | — |
| `nuptk` | `VARCHAR(30)` | tidak | — | — | — |
| `employment_type` | `VARCHAR(20)` | tidak | — | — | — |
| `phone` | `VARCHAR(30)` | tidak | — | — | — |
| `email` | `VARCHAR(160)` | tidak | — | — | — |
| `member_number` | `VARCHAR(40)` | tidak | — | — | — |
| `nidn` | `VARCHAR(30)` | tidak | — | — | — |
| `functional_position` | `VARCHAR(80)` | tidak | — | — | — |
| `base_salary_minor` | `BIGINT` | ya | 0 | — | — |
| `ter_category` | `VARCHAR(1)` | tidak | — | — | — |

Unik: `UNIQUE (scope_id, nik)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `hr_position_assignments.employee_id` | `mod_employees` | `employees` | tidak |
| `hr_position_assignments.position_id` | `hr_positions` | `employees` | tidak |
| `hr_transfers.employee_id` | `mod_employees` | `employees` | tidak |
| `hr_transfers.from_unit_id` | `core_institutions` | `core` | tidak |
| `hr_transfers.to_unit_id` | `core_institutions` | `core` | tidak |
| `mod_employee_educations.employee_id` | `mod_employees` | `employees` | tidak |
| `mod_employees.person_id` | `core_persons` | `core` | tidak |
| `mod_employees.sk_letter_id` | `mod_letters` | `letters` | ya |
| `mod_students.advisor_employee_id` (modul `students`) | `mod_employees` | `employees` | masuk |
| `mod_expense_claims.employee_id` (modul `expenses`) | `mod_employees` | `employees` | masuk |
| `mod_time_off_balances.employee_id` (modul `time_off`) | `mod_employees` | `employees` | masuk |
| `mod_leave_requests.employee_id` (modul `time_off`) | `mod_employees` | `employees` | masuk |
| `mod_substitute_triggers.employee_id` (modul `time_off`) | `mod_employees` | `employees` | masuk |
| `mod_payslips.employee_id` (modul `payroll`) | `mod_employees` | `employees` | masuk |
| `mod_applicants.converted_employee_id` (modul `recruitment`) | `mod_employees` | `employees` | masuk |
| `mod_appraisals.employee_id` (modul `appraisals`) | `mod_employees` | `employees` | masuk |
| `edu_study_groups.homeroom_employee_id` (modul `academic`) | `mod_employees` | `employees` | masuk |
| `edu_schedules.employee_id` (modul `academic`) | `mod_employees` | `employees` | masuk |
| `edu_schedule_substitutions.substitute_employee_id` (modul `academic`) | `mod_employees` | `employees` | masuk |
| `bk_sessions.counselor_employee_id` (modul `counseling`) | `mod_employees` | `employees` | masuk |
| `saf_extracurriculars.coach_employee_id` (modul `student_affairs`) | `mod_employees` | `employees` | masuk |
| `ltr_dispositions.to_employee_id` (modul `letters`) | `mod_employees` | `employees` | masuk |
| `edu_teaching_assignments.employee_id` (modul `academic`) | `mod_employees` | `employees` | masuk |
| `pst_halaqahs.teacher_employee_id` (modul `boarding`) | `mod_employees` | `employees` | masuk |
| `pst_tahfidz_exams.examiner_employee_id` (modul `boarding`) | `mod_employees` | `employees` | masuk |
| `bk_classical_services.counselor_employee_id` (modul `counseling`) | `mod_employees` | `employees` | masuk |
| `bk_anecdotal_notes.observer_employee_id` (modul `counseling`) | `mod_employees` | `employees` | masuk |
| `pt_class_offerings.lecturer_employee_id` (modul `academic`) | `mod_employees` | `employees` | masuk |
| `crs_batches.instructor_employee_id` (modul `courses`) | `mod_employees` | `employees` | masuk |
| `pos_outlets.manager_employee_id` (modul `pos`) | `mod_employees` | `employees` | masuk |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `EMPLOYEE_NOT_FOUND` | — | Pegawai tidak ditemukan. | POST /employees/{id}/sk |
| `HR_PROFILE_INCOMPLETE` | BR-HR-01 | Lengkapi biodata dan riwayat pendidikan GTK. | POST /employees |
| `INVALID_BIRTH_DATE` | — | Tanggal lahir harus YYYY-MM-DD. | POST /employees |
| `INVALID_NIK` | BR-EMP-01 | NIK harus 16 digit angka. | POST /employees |
| `NAME_REQUIRED` | BR-EMP-01 | Nama wajib diisi bila NIK belum terdaftar sebagai pengguna. | POST /employees |
| `NIK_ALREADY_USED` | — | NIK sudah terdaftar pada ruang kerja ini. | POST /employees |

### A.8 Konfigurasi UI web generik

Judul: **Pegawai (GTK)** — layar `/employees/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `pegawai` | Pegawai | `mod_employees` | ya |
| `lintas-lembaga` | Penugasan lintas lembaga | `mod_employees` | ya |
| `jabatan` | Jabatan & tugas tambahan | `hr_positions` | ya |
| `penugasan-jabatan` | Pemangku jabatan | `hr_position_assignments` | ya |
| `mutasi` | Mutasi & tugas tambahan antar lembaga | `hr_transfers` | ya |
| `pendidikan` | Riwayat pendidikan | `mod_employee_educations` | tidak (tab anak/tautan) |

<!-- AUTO:END -->
