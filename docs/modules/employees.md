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
| Rute web | `/modules/employees` (daftar), `/employees/{id}` (detail bertab), `/employees/new` (form bertahap) |
| Menu | Modul Inti › SDM › Pegawai |
| Prasyarat | — (modul data pokok). Penerbitan SK memakai `letters`/`sign`; mode MANAGED memakai `approvals`; unit kerja memakai `core_org_units`. |
| Dirujuk oleh | 12 tabel di 8 modul (lihat 4.2) |
| Peran terkait | `HR` (SDM), `STAFF` (staf) |
| Status implementasi | Backend: buat/daftar/detail/ubah, klasifikasi 5 atribut, registri SK (terbit/cabut/ganti), penugasan, riwayat status, laporan, impor CSV, portal swalayan. UI web: daftar generik + halaman detail `/employees/{id}` bertab (biodata, penugasan, SK, riwayat). Mobile: — |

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
| F-05 | Penerbitan SK | Lembaga MANAGED: SK untuk keputusan kepegawaian (pengangkatan/pemberhentian/promosi) diajukan approval `SK_REVIEW` → setelah disetujui terbit; SK penugasan/mutasi terbit langsung. SK boleh sistem (`letters`) atau unggahan (≤ 2 MB). | Ada (`POST /employees/{id}/sk`, `POST /employees/{id}/sk/{sk_id}/issue`) | BR-HR-02, K-66 |
| F-06 | Penugasan | Jenis (UTAMA/TAMBAHAN/RANGKAP/SEMENTARA), jabatan, unit (`FOUNDATION`/`INSTITUTION`/`UNIT` + `core_org_units`), status kepegawaian sebagai snapshot, TMT, tanggal keputusan, SK, catatan. Riwayat tidak dihapus; akhiri dengan tanggal selesai. | Ada (`GET/POST /employees/{id}/assignments`, `PATCH /employees/{id}/assignments/{assignment_id}`) | 00 REFERENCE/01 §3, K-66 |
| F-07 | Alamat & keluarga | Alamat lengkap, data pasangan/anak. | Sebagian (`spouse_name` saja) | 00 REFERENCE/01 §2 |
| F-08 | Detail & ubah pegawai | Halaman detail bertab: biodata & klasifikasi, penugasan, SK, riwayat (status + audit). Ubah biodata lewat API modul. | Ada (`GET /employees/{id}`, `PATCH /employees/{id}`, UI `/employees/{id}`) | K-64, K-66 |
| F-09 | Status hidup | `PENDING_SK`, `ACTIVE`, `INACTIVE`, `LEAVE`, `SUSPENDED`, `RETIRED`, `TERMINATED`, `DECEASED`; setiap perubahan menulis riwayat. | Ada (`POST /employees/{id}/status`, `GET /employees/{id}/history`) | K-66 |
| F-10 | Pencarian & filter | Cari nama/NIK/NIP/NUPTK/NIDN/NIDK/NUP/nomor anggota; filter status, jenis pegawai, kategori tenaga kerja, status kepegawaian, jabatan, unit. | Ada (`GET /employees?q=&...`) | K-66 |
| F-11 | Impor/ekspor | Impor Excel/CSV biodata + klasifikasi (dry-run, atomik); ekspor direktori CSV. | Ada (`POST /employees/import`, `GET /employees/export`) | §9 standar |
| F-12 | Swalayan pegawai | Pegawai melihat profil, penugasan, dan SK sendiri; mengubah kontak sendiri → `NEEDS_REVIEW`. | Ada (`GET/PATCH /portal/employees/me`) | T-112 |
| F-13 | Undang akun | Undang pegawai sebagai pengguna dengan peran sesuai modul aktif. | Sebagian (lewat halaman pengguna inti, tidak dari detail pegawai) | `GET /roles` |
| F-14 | Klasifikasi terpisah | Jenis pegawai, kategori tenaga kerja, peran fungsional, status kepegawaian, dan status hidup adalah lima atribut berbeda; tidak boleh saling menimpa. | Ada | K-66 |
| F-15 | Registri SK | `purpose` (APPOINTMENT/ASSIGNMENT/TRANSFER/PROMOTION/TERMINATION/OTHER), `decree_kind`, penerbit internal/eksternal, status `DRAFT…SUPERSEDED`, penggantian dan pencabutan. | Ada (`GET /employees/{id}/sk`, `PATCH /employees/{id}/sk/{sk_id}`, `POST /employees/{id}/sk/{sk_id}/supersede`, `POST /employees/{id}/sk/{sk_id}/revoke`, `GET /employees/{id}/sk/{sk_id}/file`) | K-66 |
| F-16 | Ringkasan & laporan | Ringkasan jumlah pegawai per status/klasifikasi/verifikasi/gender/unit penugasan; SK hampir kedaluwarsa; data belum terverifikasi. | Ada (`GET /employees/summary`, `GET /employees/reports/expiring-sk`, `GET /employees/reports/unverified`) | K-66 |

## 4. Entitas dan Relasi

### 4.1 Entitas

| Entitas | Tabel | Deskripsi | Kunci/unik | Siklus |
|---|---|---|---|---|
| Pegawai | `mod_employees` | Keanggotaan seseorang sebagai GTK di satu ruang kerja. | PK `id`; unik `(scope_id, nik)` | `status`: `PENDING_SK`, `ACTIVE`, `INACTIVE`, `LEAVE`, `SUSPENDED`, `RETIRED`, `TERMINATED`, `DECEASED`, `REJECTED_SK` (CHECK `NOT VALID`) |
| Riwayat pendidikan | `mod_employee_educations` | Satu baris per jenjang per pegawai. | unik `(employee_id, level)` | — |
| Penugasan | `hr_position_assignments` | Fungsi, jabatan, unit, status kepegawaian (snapshot), TMT, SK. | PK `id` | `PLANNED → ACTIVE → ENDED` |
| Registri SK | `hr_sk_documents` | SK keputusan maupun penugasan, sistem atau unggahan. | PK `id` | `DRAFT → SUBMITTED → APPROVED → ISSUED → REVOKED/SUPERSEDED` |
| Riwayat status | `hr_employment_status_history` | Satu baris per perubahan status hidup. | PK `id` | — |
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

`hr_positions`, `hr_position_assignments`, dan `hr_transfers` ditulis lewat endpoint
modul (`/employees/positions`, `/employees/position-assignments`, `/employees/transfers`);
tabel K-66 (`hr_sk_documents`, `hr_employment_status_history`, master status/peran)
hanya-baca lewat jalur generik dan ditulis lewat aksi modul. Pegawai tetap tidak dihapus fisik.

**Batas kewenangan jabatan.** `hr_positions` hanya untuk jabatan struktural, fungsional, dan
tugas tambahan (mis. wakasek, kepala lab, kepala perpustakaan). Wali kelas/musyrif **bukan**
jabatan di sini: dicatat di penempatan rombel (`edu_study_groups.homeroom_employee_id`).
Jabatan mengajar (mapel/kelas) juga **bukan** jabatan di sini: dicatat di penugasan mengajar
(`edu_teaching_assignments`) dan penjadwalan mapel (`edu_schedules`). Jabatan yang bersifat
koordinasi atas wali kelas (mis. koordinator wali kelas) tetap boleh sebagai tugas tambahan.

### 4.4 Skema kepegawaian Tahap 2 (K-66)

Migrasi `20261210000091_employee_classification_sk_assignments.sql` menambah fondasi
aditif; Tahap 3–4 memakai kolom/tabel ini lewat API modul dan halaman `/employees/{id}`.
Tidak ada data lama yang diisi otomatis: kolom klasifikasi tetap `NULL` dan
`data_verification_status` baris lama bernilai `UNVERIFIED`.

| Entitas | Tabel | Isi | Status |
|---|---|---|---|
| Registri SK | `hr_sk_documents` | `purpose` (keputusan vs penugasan), `decree_kind`, penerbit (`issuer_type`/`issuer_id`/`issuer_name`), nomor/tanggal/berlaku, jalur terbit sistem (`letter_id`, `sign_document_id`) atau unggah (`file_*`), `status` (`DRAFT…REVOKED/SUPERSEDED`), `supersedes_id`, pencabutan | API + UI |
| Riwayat status | `hr_employment_status_history` | `status`, `effective_on`, `ends_on`, alasan, `sk_id` | API + UI |
| Master peran fungsional | `hr_functional_roles` | `code`, `label`, `workforce_category` per ruang kerja | Skema |
| Master status kepegawaian | `hr_employment_statuses` | `code`, `label`, `category` per ruang kerja | Skema (daftar bawaan di kode) |
| Penugasan (perluasan) | `hr_position_assignments` | `assignment_kind`, `unit_type`/`unit_id`/`unit_label`, snapshot `workforce_category`/`employment_status`, `sk_id`, `tmt`, `decided_on`, `notes` | API + UI |
| Pegawai (perluasan) | `mod_employees` | `employee_class`, `workforce_category`, `employment_status`, `functional_role`, `nidk`, `nup`, `started_on`, `appointed_on`, `satminkal_*`, `data_verification_status` | API + UI |

Ketentuan:

- `employee_class`: `YAYASAN`, `SATUAN_PENDIDIKAN`, `PERGURUAN_TINGGI`, `LAINNYA`.
- `workforce_category`: `PENDIDIK`, `TENAGA_KEPENDIDIKAN`; `gtk_type` lama (`GURU`/`TENDIK`)
  dipertahankan dan dipetakan, bukan dihapus.
- `employment_status` (GTY/PTY/GTT/PTT/DPK/…, kolom baru, daftar dari master
  `hr_employment_statuses`) terpisah dari `status` hidup (`PENDING_SK`, `ACTIVE`, `INACTIVE`,
  `LEAVE`, `SUSPENDED`, `RETIRED`, `TERMINATED`, `DECEASED`, `REJECTED_SK`; CHECK kolom lama
  ditambahkan `NOT VALID`). Kolom legacy `employment_type` tidak diubah.
- `started_on` (mulai bekerja), `appointed_on` (pengangkatan), `created_at` (input sistem),
  dan `tmt` pada penugasan adalah tanggal berbeda; jangan saling mengisi otomatis.
- SK terbit tidak diubah; koreksi = SK baru + `supersedes_id` + SK lama `SUPERSEDED`.
  `POST /employees/{id}/sk/{sk_id}/supersede` membuat draf pengganti; draf itu baru
  menggantikan SK lama saat diterbitkan.
- Pegawai yayasan boleh hanya punya baris ber-scope `FOUNDATION`; penugasan ke sekolah
  menjadi baris `hr_position_assignments` (`unit_type=INSTITUTION`).
- Tabel `hr_*` dapat dibaca lewat `/rows` tetapi **tidak** dapat ditulis lewat jalur
  generik; penulisan hanya lewat API modul agar validasi silang (SK milik pegawai yang
  sama, unit dalam scope) selalu berjalan.

Rincian audit, opsi, dan rencana tahap: `docs/1797673274_AUDIT_SISTEM_INFORMASI_KEPEGAWAIAN_DAN_RENCANA_TAHAP.md`.

## 5. Halaman dan UI

| ID | Rute web | Jenis | Entitas | Izin lihat | Status |
|---|---|---|---|---|---|
| H-01 | `/modules/employees` | list | pegawai | `HrRead` | Ada (generik) |
| H-02 | `/employees/{id}` | detail bertab | pegawai + penugasan + SK + riwayat | `HrRead` | Ada |
| H-03 | `/employees/new` | form (bertahap 5 langkah) | pegawai + pendidikan | `HrWrite` | Ada |
| H-04 | `/employees/{id}` (tab Biodata) | form | pegawai | `HrWrite` | Ada (simpan lewat `PATCH /employees/{id}`) |
| H-05 | `/modules/approvals/inbox` | list | SK `SK_REVIEW` | `Approve` | Ada (lewat modul Persetujuan); SK dicatat dari detail pegawai |
| H-06 | `/portal/employees/me` | detail | profil sendiri | `SelfService` | API ada; halaman web belum ada (tidak ada rute portal pegawai) |

### 5.1 H-01 Daftar Pegawai
- Kartu ringkasan dari `GET /employees/summary` (jumlah aktif, menunggu SK, per kategori).
- Cari: nama, NIK (termasker), NIP/NUPTK/NIDN/NIDK/NUP, nomor anggota. Filter: status,
  jenis pegawai, kategori tenaga kerja, status kepegawaian, fungsi, jabatan, unit.
- Kolom: NIK, Nama, Jabatan, Status kepegawaian, Status (teks), TMT.
- Paginasi keyset (`GET /employees?cursor=&limit=`), 50 per halaman.
- Aksi baris: **Lihat** (menuju `/employees/{id}`), **Ubah**; Lainnya: **Catat SK**, **Ubah status**.
- Aksi massal: impor CSV (`POST /employees/import`, mendukung `dry_run=true`), ekspor
  (`GET /employees/export`), laporan SK kedaluwarsa (`GET /employees/reports/expiring-sk`)
  dan data belum terverifikasi (`GET /employees/reports/unverified`).

### 5.2 H-02 Detail Pegawai
- Header: nama, NIK termasker, nomor anggota, jabatan, status hidup, unit (Satminkal).
- Tab: **Biodata & klasifikasi** (identitas, lima atribut klasifikasi, kontak, nomor
  induk), **Penugasan** (tambah/akhiri penugasan, unit `core_org_units`), **SK** (catat,
  terbitkan, ganti, cabut, unduh berkas), **Riwayat** (status + jejak audit).
- Tombol: Simpan perubahan, Ubah status, Tambah penugasan, Catat SK; tombol tulis hanya
  tampil untuk `HrWrite`.
- Data diambil dari `GET /employees/{id}`, `GET /employees/{id}/assignments`,
  `GET /employees/{id}/sk`, dan `GET /employees/{id}/history`.

### 5.3 H-03 Form Tambah (bertahap)
Lima langkah di `/employees/new` (tombol "Tambah pegawai" pada daftar mengarah ke sini):
1. **Cek NIK** — `GET /persons/lookup-nik?nik=` menarik nama/tempat/tanggal lahir/jenis kelamin
   dari profil orang; `GET /employees?q=` mendeteksi NIK yang sudah menjadi pegawai di ruang kerja
   ini dan menawarkan tautan detail (tidak boleh dobel).
2. **Biodata** — nama, tempat/tanggal lahir, jenis kelamin, status perkawinan, pasangan (wajib bila
   Kawin), telepon, e-mail; validasi klien sejajar `HR_PROFILE_INCOMPLETE`.
3. **Kepegawaian & penempatan** — jenis GTK, lima atribut klasifikasi, peran/jabatan fungsional,
   NIP/NUPTK/NIDN/NIDK/NUP, pilihan Satminkal dari `core_org_units` (jenis dan nama terisi
   otomatis), TMT mulai bekerja, tanggal penetapan.
4. **Pendidikan** — baris dinamis (minimal dua), tahun masuk/lulus, nomor ijazah, unggah scan
   ≤ 2 MB (data URL); aturan BR-HR-01 divalidasi sebelum menyimpan.
5. **Tinjau & simpan** — ringkasan lalu `POST /employees`; sukses mengalihkan ke `/employees/{id}`.
   SK dan penugasan dicatat dari tab Penugasan/SK halaman detail.

## 6. Form dan Input

### FM-01 Tambah Pegawai — `POST /employees`

| Label | Field API | Input | Wajib | Validasi/aturan | Sumber/default | Status |
|---|---|---|---|---|---|---|
| NIK | `nik` | teks 16 digit + tombol Periksa NIK (`GET /persons/lookup-nik`) | ya | 16 digit (`INVALID_NIK`); unik per ruang kerja (`NIK_ALREADY_USED`) | — | Ada |
| Nama lengkap | `full_name` | teks | ya bila NIK belum terdaftar | `NAME_REQUIRED` (BR-EMP-01) | dari akun pemilik NIK | Ada |
| Tempat lahir | `birth_place` | teks | ya | tidak kosong | dari data orang | Ada |
| Tanggal lahir | `birth_date` | tanggal | ya | `YYYY-MM-DD` (`INVALID_BIRTH_DATE`) | dari data orang | Ada |
| Jenis kelamin | `gender` | radio L/P | ya | `L` atau `P` | dari data orang | Ada |
| Status perkawinan | `marital_status` | pilihan (Belum Kawin, Kawin, Cerai Hidup, Cerai Mati) | ya | — | — | Ada |
| Nama pasangan | `spouse_name` | teks | ya bila Kawin | — | — | Ada |
| Pendidikan terakhir (ringkas) | `education` | teks (terisi dari riwayat) | tidak | maks 120 | jenjang tertinggi | Ada |
| Jabatan | `position` | pilihan jabatan per jenis lembaga | tidak | maks 120 | — | Sebagian (teks) |
| Riwayat pendidikan | `educations[]` | tabel baris: jenjang (pilihan), tahun masuk, tahun lulus, nomor ijazah, berkas ijazah (unggah ≤ 2 MB) | ya, ≥ 2 | SD/MI + SLTA ke atas; SLTA+ wajib nomor & scan; PT wajib tahun masuk; tahun lulus > 0 (`HR_PROFILE_INCOMPLETE` + `FieldError` per baris) | — | Ada |
| Fungsi, status kepegawaian, TMT, tempat tugas | `functional_role`, `employment_status`, `started_on`, `satminkal_*` | pilihan/tanggal/pemilih unit | tidak (diisi bertahap) | sesuai 00 REFERENCE/01 §3; unit dari `core_org_units` | — | Ada (langkah 3) |
| Tugas utama & data SK | target `assignment`/`hr_sk_documents` | dicatat dari detail pegawai | ya untuk SK keputusan | sesuai 00 REFERENCE/01 §3 | — | Ada (tab Penugasan/SK) |

### FM-02 Ubah Pegawai — target `PATCH /employees/{id}`
Biodata dan penugasan; NIK tidak dapat diubah. Riwayat pendidikan: tambah/ubah/hapus baris
(target `POST/PATCH/DELETE /employees/{id}/educations[/{edu_id}]`). Status: Ada (API dan UI);
riwayat pendidikan hanya divalidasi ulang bila dikirim, sehingga data lama tanpa riwayat tetap dapat dikoreksi.

### FM-03 Ubah Status — target `POST /employees/{id}/status`
Status baru, tanggal efektif, alasan, berkas pendukung. Status: Ada (API dan UI).

## 7. Tombol dan Aksi

| ID | Tombol | Lokasi | Izin | Konfirmasi | Endpoint | Efek | Status |
|---|---|---|---|---|---|---|---|
| A-01 | Tambah Pegawai | H-01 | `HrWrite` | — | `POST /employees` | pegawai + riwayat pendidikan + data orang; status `PENDING_SK` (MANAGED) atau `ACTIVE` | Ada (API); UI Sebagian |
| A-02 | Lihat daftar | H-01 | `HrRead` | — | `GET /employees` | daftar keyset | Ada (izin `HrRead` ditegakkan) |
| A-03 | Lihat riwayat pendidikan | H-02 | `HrRead` | — | `GET /employees/{id}/educations` | daftar jenjang | Ada (izin `HrRead` ditegakkan) |
| A-04 | Catat / Terbitkan SK | H-02 | `HrWrite` | ya, sebut nomor & penerbit | `POST /employees/{id}/sk`, `POST /employees/{id}/sk/{sk_id}/issue` | `purpose` keputusan di MANAGED → approval `SK_REVIEW`; penugasan terbit langsung; nomor/tanggal wajib saat terbit | Ada |
| A-05 | Ubah | H-01, H-02 | `HrWrite` | — | `PATCH /employees/{id}` | ubah biodata, klasifikasi, kontak, tanggal | Ada |
| A-06 | Ubah status | H-02, massal | `HrWrite` | ya | `POST /employees/{id}/status` | tulis baris `hr_employment_status_history` + status baru | Ada |
| A-07 | Undang akun | H-02 | `Manage` | — | `POST /auth/users` (inti) | akun + peran | Sebagian (dari halaman Pengguna) |
| A-08 | Ekspor | H-01 | `HrRead` | — | `GET /employees/export` | CSV direktori (NIK termasker untuk non-`HrWrite`) | Ada |
| A-09 | Impor | H-01 | `HrWrite` | ringkasan | `POST /employees/import` | CSV atomik; `dry_run=true` memvalidasi tanpa menulis; hasil `NEEDS_REVIEW` | Ada |
| A-10 | Ganti SK | H-02 | `HrWrite` | ya | `POST /employees/{id}/sk/{sk_id}/supersede` | draf pengganti mewarisi kolom yang tidak diisi | Ada |
| A-11 | Cabut SK | H-02 | `HrWrite` | ya, alasan wajib | `POST /employees/{id}/sk/{sk_id}/revoke` | hanya SK `ISSUED`; alasan tersimpan | Ada |
| A-12 | Unduh berkas SK | H-02 | `HrRead` | — | `GET /employees/{id}/sk/{sk_id}/file` | data URL berkas ≤ 2 MB | Ada |
| A-13 | Tambah penugasan | H-02 | `HrWrite` | — | `POST /employees/{id}/assignments` | jabatan + mulai wajib; unit divalidasi dalam scope | Ada |
| A-14 | Akhiri penugasan | H-02 | `HrWrite` | ya | `PATCH /employees/{id}/assignments/{assignment_id}` | status `ENDED` + `ends_on`; riwayat tetap | Ada |
| A-15 | Ringkasan & laporan | H-01 | `HrRead` | — | `GET /employees/summary`, `GET /employees/reports/expiring-sk`, `GET /employees/reports/unverified` | angka dan daftar tindak lanjut | Ada |
| A-16 | Swalayan pegawai | portal | `PortalSelf` atau `SelfService` | — | `GET /portal/employees/me`, `PATCH /portal/employees/me` | kontak sendiri → `NEEDS_REVIEW`; audit `EMPLOYEE_SELF_UPDATED` | Ada |

### 7.1 Endpoint dari router gabungan

Endpoint berikut dipasang lewat `.merge(...)` di router modul dan baru terdata setelah inventaris mengikuti router gabungan (PR 63 modul). Ketentuannya sama dengan aksi di atas.

| Aksi | Izin | Endpoint | Galat utama | Status |
|---|---|---|---|---|
| list positions | `HrRead` | `GET /employees/positions` | — | Ada (API) |
| create position | `HrWrite` | `POST /employees/positions` | — | Ada (API) |
| list assignments | `HrRead` | `GET /employees/position-assignments` | `EMPLOYEE_NOT_FOUND` | Ada (API) |
| create assignment | `HrWrite` | `POST /employees/position-assignments` | `ASSIGNMENT_DATE_ORDER`, `ASSIGNMENT_END_DATE_REQUIRED`, `POSITION_NOT_FOUND`, `ASSIGNMENT_OVERLAP`, `EMPLOYEE_NOT_FOUND`, `INVALID_DATE` | Ada (API) |
| list transfers | `HrRead` | `GET /employees/transfers` | — | Ada (API) |
| create transfer | `HrWrite` | `POST /employees/transfers` | — | Ada (API) |
| update transfer status | `Approve` | `POST /employees/transfers/{id}/status` | `NOT_FOUND` | Ada (API) |
| update transfer | `HrWrite` | `PATCH /employees/transfers/{id}` | hanya selama `DRAFT` | Ada (API dan UI) |
| tambah riwayat pendidikan | `HrWrite` | `POST /employees/{id}/educations` | jenjang ganda ditolak; nama sekolah wajib | Ada (API dan UI) |
| ubah riwayat pendidikan | `HrWrite` | `PATCH /employees/{id}/educations/{education_id}` | — | Ada (API dan UI) |
| hapus riwayat pendidikan | `HrWrite` | `DELETE /employees/{id}/educations/{education_id}` | — | Ada (API dan UI) |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Impor pegawai | Berkas Excel/CSV dengan biodata + klasifikasi; kunci NIK. API menerima `rows` (JSON) atau `csv`; `dry_run` bawaan `true`. Satu baris tidak sah menolak seluruh batch; baris masuk berstatus `NEEDS_REVIEW`. | Ada |
| B-02 | Ekspor direktori | Kolom: NIK termasker, nama, nomor anggota, jenis pegawai, kategori tenaga kerja, peran fungsional, status kepegawaian, pendidikan, jabatan, satminkal, verifikasi data, status. | Ada |
| B-03 | Undang akun massal | Pegawai terpilih tanpa akun → undangan dengan peran pilihan. | Belum |
| B-04 | Ajukan SK massal | Pegawai `PENDING_SK` terpilih → satu approval per pegawai. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip | Catatan |
|---|---|---|---|---|---|---|
| Pegawai | Ada `POST /employees` | Ada `GET /employees` (keyset) | Ada `GET /employees/{id}` | Ada `PATCH /employees/{id}` | Hapus **Tidak boleh** (dirujuk 12 tabel); nonaktif/pensiun/berhenti lewat status (Ada) | — |
| Riwayat pendidikan | Ada `POST /employees/{id}/educations` | Ada `GET /employees/{id}/educations` | — | Ada | Ada | — |
| SK | Ada `POST /employees/{id}/sk` | Ada `GET /employees/{id}/sk` | `GET /employees/{id}/sk/{sk_id}/file` | `PATCH /employees/{id}/sk/{sk_id}` hanya selama belum terbit | **Tidak boleh dihapus**; pencabutan `POST …/revoke`, penggantian `POST …/supersede` | Nomor unik per pegawai |
| Penugasan | Ada `POST /employees/{id}/assignments` | Ada `GET /employees/{id}/assignments` | — | Ada `PATCH /employees/{id}/assignments/{assignment_id}` | Tidak dihapus; akhiri dengan `ends_on` | Snapshot status kepegawaian |
| Riwayat status | otomatis saat buat/ubah status/SK | Ada `GET /employees/{id}/history` | — | — | Tidak dihapus | — |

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
    INACTIVE --> ACTIVE: aktif kembali (target)
    INACTIVE --> RETIRED: pensiun (target)
    INACTIVE --> TERMINATED: berhenti (target)
```

Transisi `PENDING_SK → ACTIVE/REJECTED_SK` dilakukan worker outbox (`apply_sk_decision`,
idempoten: hanya baris `PENDING_SK`). Sejak K-66 ada CHECK `NOT VALID` pada `status`
(nilai `LEAVE`, `SUSPENDED`, `DECEASED` disiapkan). Sejak Tahap 3, `POST /employees/{id}/status`
menulis status baru + satu baris `hr_employment_status_history` dengan tanggal efektif,
alasan, dan SK terkait; riwayat lama tidak diubah.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | NIK 16 digit; unik per ruang kerja. | `INVALID_NIK` (BR-EMP-01), `NIK_ALREADY_USED` | Ada |
| R-02 | Profil lengkap sebelum disimpan (lihat F-02). | `HR_PROFILE_INCOMPLETE` (BR-HR-01) dengan `FieldError` per field/baris | Ada |
| R-03 | Nama wajib kecuali NIK terdaftar. | `NAME_REQUIRED` (BR-EMP-01) | Ada |
| R-04 | Lembaga MANAGED butuh persetujuan yayasan sebelum SK. | `requires_sk_approval` + approval `SK_REVIEW` (BR-HR-02) | Ada |
| R-05 | Efek keputusan SK idempoten. | `WHERE status = 'PENDING_SK'` | Ada |
| R-06 | Pegawai non-aktif tidak dapat dipilih untuk jadwal, cuti, gaji baru. | target | Belum |
| R-07 | SK yang terbit tidak diubah; koreksi = SK baru + pencabutan. | `supersede`/`revoke`; `PATCH` menolak status terbit | Ada |
| R-08 | SK terbit wajib bernomor dan bertanggal; SK eksternal wajib menyebut penerbit. | `DECREE_NUMBER_REQUIRED`, `DECREE_ISSUED_ON_REQUIRED`, `DECREE_ISSUER_NAME_REQUIRED` | Ada |
| R-09 | SK pengganti harus milik pegawai yang sama dan belum terbit. | `validate_sk_for_employee` | Ada |
| R-10 | Penugasan harus menunjuk jabatan aktif dan unit dalam scope; unit `UNIT` wajib ada di `core_org_units`. | `validate_unit`, `ASSIGNMENT_NOT_FOUND` | Ada |
| R-11 | Import atomik: satu baris tidak sah menolak seluruh batch; data hasil impor `NEEDS_REVIEW`. | `EMPLOYEES_IMPORTED` hanya saat semua baris sah | Ada |
| R-12 | NIK/telepon/email dimasker pada daftar dan detail bagi peran tanpa `HrWrite`. | `mask_*` di `EmployeeRow`/`EmployeeDetail` | Ada |

## 12. Hak Akses

| Aksi | Izin | Peran bawaan | Catatan |
|---|---|---|---|
| Lihat daftar/detail/pendidikan/SK/penugasan/riwayat | `HrRead` | ADMIN, HR/SDM, PRINCIPAL/HEAD/KEPALA | Ditegakkan di rute modul (K-65); jalur generik `/rows` hanya baca (`hr_*` masuk daftar baca-saja). |
| Tambah, ubah, SK, penugasan, impor | `HrWrite` | ADMIN, HR/SDM | Masking NIK/kontak hanya untuk peran tanpa `HrWrite`. |
| Putuskan SK (approval) | `Approve` + peran langkah | PRINCIPAL/HEAD/KEPALA, ADMIN | lewat `approvals`; hanya `purpose` keputusan manajemen. |
| Profil sendiri | `PortalSelf` atau `SelfService` | semua pegawai (peran staf memakai `SelfService`) | `GET/PATCH /portal/employees/me`; kepemilikan baris lewat `portal_self::staff_actor`. |

## 13. Integrasi, Audit, dan Notifikasi

- **Approvals:** `issue_request("employees", id, "SK_REVIEW")` untuk SK `APPOINTMENT`/`TERMINATION`/`PROMOTION` di lembaga MANAGED; keputusan diterapkan worker outbox (`apply_sk_decision`).
- **Letters/Sign:** `mod_letters::issue_letter_kind` membuat surat SK; tanda tangan lewat `letters`/`sign`. `hr_sk_documents` tetap menyimpan nomor/tanggal dan tautan dokumen.
- **Recruitment:** konversi pelamar `HIRED` menjadi pegawai (`mod_applicants.converted_employee_id`).
- **Time Off, Payroll, Appraisals, Academic, Counseling, Student Affairs, Expenses:** merujuk `employee_id`.
- **Unit kerja:** `core_org_units` (Tahap 5) memasok pilihan unit penugasan dan Satminkal; API `/api/v1/org-units` (`HrRead`/`Manage`).
- **Audit:** gateway untuk semua tulis; domain `EMPLOYEES_IMPORTED`, `EMPLOYEE_SELF_UPDATED`, `SK_CREATED/UPDATED/ISSUED/REVOKED/REJECTED`, `ASSIGNMENT_*`.
- **Notifikasi (target):** admin yayasan — SK menunggu; pegawai — SK terbit, undangan akun.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | ~~Form UI generik hanya mengirim 5 field; API mewajibkan `birth_place`, `gender`, `marital_status`, `educations` → tambah pegawai dari UI gagal.~~ | Selesai (K-66 Tahap 4): form bertahap `/employees/new` memenuhi `CreateRequest`; dialog generik tetap untuk modul lain. | — | — |
| G-02 | ~~Detail, ubah, status, penugasan belum ada.~~ | Selesai (K-66 Tahap 3–4): halaman `/employees/{id}` + API detail/status/penugasan. | — | — |
| G-03 | ~~`GET /employees` dan `/educations` tanpa izin baca khusus.~~ | Selesai (K-65): semua rute baca memakai `HrRead`; G-03 usang. | — | — |
| G-04 | ~~Status historis belum punya alur transisi.~~ | Selesai (K-66): `POST /employees/{id}/status` + riwayat; G-04 usang. | — | — |
| G-05 | ~~Impor/ekspor belum ada.~~ | Selesai (K-66 Tahap 7): impor CSV dry-run/atomik + ekspor. | — | — |
| G-06 | ~~Unggah ijazah belum ada (field `diploma_key` dikirim sebagai teks kunci).~~ | Selesai (K-66): form bertahap mengunggah scan sebagai data URL ≤ 2 MB; object storage menyusul (G-07). | — | — |
| G-07 | Unggah berkas SK memakai data URL ≤ 2 MB, belum object storage. | SK besar/beragam format belum didukung. | P2 | K-66 |
| G-08 | Master `hr_functional_roles`/`hr_employment_statuses` belum punya UI/seed; API memakai daftar bawaan kode. | Admin belum dapat menambah kode status/peran sendiri. | P2 | K-66 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `employees` |
| Nama manifest | GTK |
| Tier | Inti (core) |
| Kategori | SDM (`HumanResources`) |
| Crate | `mod-employees` |
| Prefix API | `/api/v1/employees`, `/api/v1/portal/employees` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | `HR` (SDM), `STAFF` (Staf Tata Usaha) |
| UI web generik `/modules/employees` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/routes/employees/[id]/+page.svelte`, `frontend/apps/web/src/routes/employees/new/+page.svelte` |
| Jumlah endpoint / tabel | 33 / 9 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/employees` | `list` | staff | HrRead + HrWrite | EmployeeListQuery | halaman `EmployeeRow` | — | — |
| POST | `/employees` | `create` | staff | HrWrite | CreateRequest | `EmployeeRow` | gateway | — |
| GET | `/employees/summary` | `summary` | staff | HrRead | — | `SummaryResponse` | — | — |
| GET | `/employees/reports/expiring-sk` | `expiring_sk` | staff | HrRead | ExpiringQuery | halaman `ExpiringSkRow` | — | — |
| GET | `/employees/reports/unverified` | `unverified` | staff | HrRead | KeysetQuery | halaman `UnverifiedRow` | — | — |
| POST | `/employees/import` | `import` | staff | HrWrite | ImportRequest | `ImportResponse` | domain + gateway | — |
| GET | `/employees/export` | `export_employees` | staff | HrRead | KeysetQuery | Response | — | — |
| GET | `/employees/{id}` | `get_one` | staff | HrRead + HrWrite | path:Uuid | `EmployeeDetail` | domain + gateway | — |
| PATCH | `/employees/{id}` | `update` | staff | HrWrite | UpdateRequest | `EmployeeDetail` | domain + gateway | — |
| GET | `/employees/{id}/educations` | `list` | staff | HrRead + HrWrite | EmployeeListQuery | halaman `EmployeeRow` | — | — |
| POST | `/employees/{id}/educations` | `create` | staff | HrWrite | CreateRequest | `EmployeeRow` | gateway | — |
| PATCH | `/employees/{id}/educations/{education_id}` | `update` | staff | HrWrite | UpdateRequest | `EmployeeDetail` | domain + gateway | — |
| DELETE | `/employees/{id}/educations/{education_id}` | `remove` | staff | HrWrite | — | `Value` | domain + gateway | — |
| GET | `/employees/{id}/sk` | `list_sk` | staff | HrRead | path:Uuid | daftar `SkDocumentRow` | — | — |
| POST | `/employees/{id}/sk` | `create_sk_document` | staff | HrWrite | SkCreateRequest | Response | domain + gateway | — |
| PATCH | `/employees/{id}/sk/{sk_id}` | `update_sk_document` | staff | HrWrite | SkUpdateRequest | `SkDocumentRow` | domain + gateway | — |
| POST | `/employees/{id}/sk/{sk_id}/issue` | `issue_sk_document` | staff | HrWrite | — | Response | domain + gateway | — |
| POST | `/employees/{id}/sk/{sk_id}/revoke` | `revoke_sk_document` | staff | HrWrite | RevokeRequest | `SkDocumentRow` | domain + gateway | — |
| POST | `/employees/{id}/sk/{sk_id}/supersede` | `supersede_sk_document` | staff | HrWrite | SkCreateRequest | Response | domain + gateway | — |
| GET | `/employees/{id}/sk/{sk_id}/file` | `get_sk_file` | staff | HrRead | — | `SkFileResponse` | — | — |
| GET | `/employees/{id}/assignments` | `list_assignments` | staff | HrRead | path:Uuid | daftar `AssignmentRow` | — | — |
| POST | `/employees/{id}/assignments` | `create_assignment` | staff | HrWrite | AssignmentCreateRequest | `AssignmentRow` | domain + gateway | — |
| PATCH | `/employees/{id}/assignments/{assignment_id}` | `update_assignment` | staff | HrWrite | AssignmentUpdateRequest | `AssignmentRow` | domain + gateway | — |
| GET | `/employees/{id}/history` | `history` | staff | HrRead | KeysetQuery | `HistoryResponse` | — | — |
| POST | `/employees/{id}/status` | `change_status` | staff | HrWrite | StatusRequest | `EmployeeDetail` | domain + gateway | — |
| GET | `/employees/positions` | `list_positions` | staff | HrRead | — | daftar `PositionRow` | — | — |
| POST | `/employees/positions` | `create_position` | staff | HrWrite | CreatePositionRequest | `PositionRow` | gateway | — |
| GET | `/employees/position-assignments` | `list_assignments` | staff | HrRead | path:Uuid | daftar `AssignmentRow` | — | — |
| POST | `/employees/position-assignments` | `create_assignment` | staff | HrWrite | AssignmentCreateRequest | `AssignmentRow` | domain + gateway | — |
| GET | `/employees/transfers` | `list_transfers` | staff | HrRead | KeysetQuery | halaman `HrTransferRow` | — | — |
| POST | `/employees/transfers` | `create_transfer` | staff | HrWrite | CreateHrTransferRequest | `HrTransferRow` | domain + gateway | — |
| PATCH | `/employees/transfers/{id}` | `update_transfer` | staff | HrWrite | Value | `HrTransferRow` | domain + gateway | — |
| POST | `/employees/transfers/{id}/status` | `update_transfer_status` | staff | Approve | StatusRequest | `HrTransferRow` | domain + gateway | — |

### A.3 DTO request

**`EmployeeListQuery`** — dipakai `GET /employees`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |
| `q` | `Option<String>` | tidak | Search by name, NIK, NIP, NUPTK, NIDN, NIDK, NUP, or member number. |
| `status` | `Option<String>` | tidak | — |
| `employee_class` | `Option<String>` | tidak | — |
| `workforce_category` | `Option<String>` | tidak | — |
| `employment_status` | `Option<String>` | tidak | — |
| `unit_id` | `Option<Uuid>` | tidak | Unit id (`core_org_units`) on an active/planned assignment. |
| `institution_id` | `Option<Uuid>` | tidak | One institution of the Foundation (Foundation workspace only). |

**`CreateRequest`** — dipakai `POST /employees`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `nik` | `String` | ya | — |
| `full_name` | `String` | tidak | May be empty when the NIK is already registered as a user; the name is taken from the account. |
| `birth_date` | `String` | ya | — |
| `position` | `Option<String>` | tidak | — |
| `birth_place` | `String` | ya | — |
| `gender` | `String` | ya | — |
| `marital_status` | `String` | ya | — |
| `spouse_name` | `Option<String>` | tidak | — |
| `gtk_type` | `Option<String>` | tidak | K-62: `GURU` or `TENDIK` (education personnel). |
| `employment_type` | `Option<String>` | tidak | Placement & contact filled in on the employee form; previously accepted but not saved, so the list/detail showed "—". |
| `member_number` | `Option<String>` | tidak | Nomor induk pegawai. Empty = issued from the format in menu Nomor induk. |
| `nip` | `Option<String>` | tidak | — |
| `nuptk` | `Option<String>` | tidak | — |
| `nidn` | `Option<String>` | tidak | — |
| `nidk` | `Option<String>` | tidak | — |
| `nup` | `Option<String>` | tidak | — |
| `employee_class` | `Option<String>` | tidak | K-66: lima atribut terpisah (lihat `docs/1797673274_AUDIT_…`). |
| `workforce_category` | `Option<String>` | tidak | — |
| `employment_status` | `Option<String>` | tidak | — |
| `functional_role` | `Option<String>` | tidak | — |
| `started_on` | `Option<String>` | tidak | — |
| `appointed_on` | `Option<String>` | tidak | — |
| `satminkal_type` | `Option<String>` | tidak | — |
| `satminkal_id` | `Option<Uuid>` | tidak | — |
| `satminkal_name` | `Option<String>` | tidak | — |
| `functional_position` | `Option<String>` | tidak | — |
| `phone` | `Option<String>` | tidak | — |
| `email` | `Option<String>` | tidak | — |
| `educations` | `Vec<EducationInput>` | tidak | Education history is filled in separately through `POST /employees/{id}/educations`; the employee form does not send it, so it must be optional. |

**`ExpiringQuery`** — dipakai `GET /employees/reports/expiring-sk`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `days` | `Option<i64>` | tidak | Window of days ahead; default 90, maximum 3650. |
| `include_expired` | `bool` | tidak | Include SKs whose end date has already passed (default `true`). |

**`KeysetQuery`** — dipakai `GET /employees/reports/unverified`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`ImportRequest`** — dipakai `POST /employees/import`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `csv` | `Option<String>` | tidak | CSV text whose first line holds the column names. |
| `rows` | `Option<Vec<ImportRow>>` | tidak | Rows keyed by field name (the spreadsheet import); wins over `csv`. |

**`UpdateRequest`** — dipakai `PATCH /employees/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `nik` | `Option<String>` | tidak | — |
| `full_name` | `Option<String>` | tidak | — |
| `birth_place` | `Option<String>` | tidak | — |
| `birth_date` | `Option<String>` | tidak | — |
| `gender` | `Option<String>` | tidak | — |
| `marital_status` | `Option<String>` | tidak | — |
| `spouse_name` | `Option<Option<String>>` | tidak | — |
| `position` | `Option<Option<String>>` | tidak | — |
| `gtk_type` | `Option<Option<String>>` | tidak | — |
| `employment_type` | `Option<Option<String>>` | tidak | — |
| `member_number` | `Option<Option<String>>` | tidak | — |
| `nip` | `Option<Option<String>>` | tidak | — |
| `nuptk` | `Option<Option<String>>` | tidak | — |
| `nidn` | `Option<Option<String>>` | tidak | — |
| `nidk` | `Option<Option<String>>` | tidak | — |
| `nup` | `Option<Option<String>>` | tidak | — |
| `employee_class` | `Option<Option<String>>` | tidak | — |
| `workforce_category` | `Option<Option<String>>` | tidak | — |
| `employment_status` | `Option<Option<String>>` | tidak | — |
| `functional_role` | `Option<Option<String>>` | tidak | — |
| `started_on` | `Option<Option<String>>` | tidak | — |
| `appointed_on` | `Option<Option<String>>` | tidak | — |
| `satminkal_type` | `Option<Option<String>>` | tidak | — |
| `satminkal_id` | `Option<Option<Uuid>>` | tidak | — |
| `satminkal_name` | `Option<Option<String>>` | tidak | — |
| `data_verification_status` | `Option<String>` | tidak | Status verifikasi data (UNVERIFIED/NEEDS_REVIEW/VERIFIED). |
| `functional_position` | `Option<Option<String>>` | tidak | — |
| `phone` | `Option<Option<String>>` | tidak | — |
| `email` | `Option<Option<String>>` | tidak | — |
| `educations` | `Option<Vec<EducationInput>>` | tidak | When sent, the whole education history is replaced and validated with BR-HR-01. |

**`SkCreateRequest`** — dipakai `POST /employees/{id}/sk`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `purpose` | `String` | tidak | — |
| `decree_kind` | `String` | tidak | — |
| `issuer_type` | `String` | tidak | — |
| `issuer_id` | `Option<Uuid>` | tidak | — |
| `issuer_name` | `Option<String>` | tidak | — |
| `number` | `Option<String>` | tidak | — |
| `issued_on` | `Option<String>` | tidak | — |
| `effective_on` | `Option<String>` | tidak | — |
| `ends_on` | `Option<String>` | tidak | — |
| `title` | `String` | tidak | — |
| `notes` | `Option<String>` | tidak | — |
| `file_key` | `Option<String>` | tidak | Data URL (`data:application/pdf;base64,...`) for the upload path. |
| `file_name` | `Option<String>` | tidak | — |
| `mime_type` | `Option<String>` | tidak | — |
| `size_bytes` | `Option<i64>` | tidak | — |
| `supersedes_id` | `Option<Uuid>` | tidak | — |
| `submit_for_approval` | `bool` | tidak | Send straight to approval (MANAGED) after creation. |

**`SkUpdateRequest`** — dipakai `PATCH /employees/{id}/sk/{sk_id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `purpose` | `Option<String>` | tidak | — |
| `decree_kind` | `Option<String>` | tidak | — |
| `issuer_type` | `Option<String>` | tidak | — |
| `issuer_id` | `Option<Option<Uuid>>` | tidak | — |
| `issuer_name` | `Option<Option<String>>` | tidak | — |
| `number` | `Option<Option<String>>` | tidak | — |
| `issued_on` | `Option<Option<String>>` | tidak | — |
| `effective_on` | `Option<Option<String>>` | tidak | — |
| `ends_on` | `Option<Option<String>>` | tidak | — |
| `title` | `Option<String>` | tidak | — |
| `notes` | `Option<Option<String>>` | tidak | — |
| `file_key` | `Option<Option<String>>` | tidak | — |
| `file_name` | `Option<Option<String>>` | tidak | — |
| `mime_type` | `Option<Option<String>>` | tidak | — |
| `size_bytes` | `Option<Option<i64>>` | tidak | — |
| `supersedes_id` | `Option<Option<Uuid>>` | tidak | — |

**`RevokeRequest`** — dipakai `POST /employees/{id}/sk/{sk_id}/revoke`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `reason` | `Option<String>` | tidak | — |

**`AssignmentCreateRequest`** — dipakai `POST /employees/{id}/assignments`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `position_id` | `Uuid` | ya | — |
| `assignment_kind` | `Option<String>` | tidak | — |
| `unit_type` | `Option<String>` | tidak | — |
| `unit_id` | `Option<Uuid>` | tidak | — |
| `unit_label` | `Option<String>` | tidak | — |
| `workforce_category` | `Option<String>` | tidak | — |
| `employment_status` | `Option<String>` | tidak | — |
| `sk_id` | `Option<Uuid>` | tidak | — |
| `sk_number` | `Option<String>` | tidak | — |
| `starts_on` | `String` | ya | — |
| `ends_on` | `Option<String>` | tidak | — |
| `tmt` | `Option<String>` | tidak | — |
| `decided_on` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `notes` | `Option<String>` | tidak | — |

**`AssignmentUpdateRequest`** — dipakai `PATCH /employees/{id}/assignments/{assignment_id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `Option<String>` | tidak | — |
| `ends_on` | `Option<Option<String>>` | tidak | — |
| `assignment_kind` | `Option<String>` | tidak | — |
| `unit_type` | `Option<Option<String>>` | tidak | — |
| `unit_id` | `Option<Option<Uuid>>` | tidak | — |
| `unit_label` | `Option<Option<String>>` | tidak | — |
| `workforce_category` | `Option<Option<String>>` | tidak | — |
| `employment_status` | `Option<Option<String>>` | tidak | — |
| `sk_id` | `Option<Option<Uuid>>` | tidak | — |
| `sk_number` | `Option<Option<String>>` | tidak | — |
| `tmt` | `Option<Option<String>>` | tidak | — |
| `decided_on` | `Option<Option<String>>` | tidak | — |
| `notes` | `Option<Option<String>>` | tidak | — |

**`StatusRequest`** — dipakai `POST /employees/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |
| `reason` | `Option<String>` | tidak | — |
| `effective_on` | `Option<String>` | tidak | Effective date of the status change (YYYY-MM-DD); defaults to today. |
| `sk_id` | `Option<Uuid>` | tidak | The SK behind the status change (optional). |

**`CreatePositionRequest`** — dipakai `POST /employees/positions`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `kind` | `String` | ya | — |
| `level` | `Option<String>` | tidak | — |
| `equivalent_hours` | `Option<i32>` | tidak | — |
| `description` | `Option<String>` | tidak | — |

**`CreateHrTransferRequest`** — dipakai `POST /employees/transfers`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `employee_id` | `Uuid` | ya | — |
| `kind` | `String` | ya | `MUTASI` or `TUGAS_TAMBAHAN`. |
| `to_unit_id` | `Option<Uuid>` | tidak | — |
| `position_label` | `String` | ya | — |
| `effective_on` | `NaiveDate` | ya | — |
| `reason` | `Option<String>` | tidak | — |
| `sk_number` | `Option<String>` | tidak | — |

**`Value`** — dipakai `PATCH /employees/transfers/{id}`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

### A.4 DTO response

- **`EmployeeRow`**: `id`, `nik`, `full_name`, `birth_date`, `education`?, `position`?, `employment_type`?, `member_number`?, `gender`?, `gtk_type`?, `employee_class`?, `workforce_category`?, `employment_status`?, `functional_role`?, `data_verification_status`, `status`, `created_at`, `nidn`?, `functional_position`?, `institution_id`?, `institution_name`?
- **`SummaryResponse`**: `total`, `by_status`, `by_employee_class`, `by_workforce_category`, `by_employment_status`, `by_verification`, `by_gender`, `by_unit`
- **`ExpiringSkRow`**: `sk_id`, `employee_id`, `employee_name`, `nik_masked`, `number`?, `title`, `purpose`, `effective_on`?, `ends_on`?, `days_remaining`?
- **`UnverifiedRow`**: `id`, `nik`, `full_name`, `employee_class`?, `workforce_category`?, `employment_status`?, `data_verification_status`, `created_at`
- **`ImportResponse`**: `dry_run`, `total_rows`, `valid_rows`, `inserted_rows`, `skipped_duplicates`, `issues`, `preview`
- **`EmployeeDetail`**: `id`, `scope_type`, `scope_id`, `person_id`?, `nik`, `full_name`, `birth_date`, `birth_place`?, `gender`?, `marital_status`?, `spouse_name`?, `education`?, `position`?, `gtk_type`?, `employment_type`?, `member_number`?, `nip`?, `nuptk`?, `nidn`?, `nidk`?, `nup`?, `employee_class`?, `workforce_category`?, `employment_status`?, `functional_role`?, `started_on`?, `appointed_on`?, `satminkal_type`?, `satminkal_id`?, `satminkal_name`?, `data_verification_status`, `functional_position`?, `phone`?, `email`?, `status`, `sk_letter_id`?, `sk_issued_at`?, `base_salary_minor`, `ter_category`?, `created_at`
- **`SkDocumentRow`**: `id`, `employee_id`, `purpose`, `decree_kind`, `issuer_type`, `issuer_id`?, `issuer_name`?, `number`?, `issued_on`?, `effective_on`?, `ends_on`?, `title`, `notes`?, `letter_id`?, `sign_document_id`?, `file_name`?, `mime_type`?, `size_bytes`?, `has_file`, `status`, `approval_request_id`?, `supersedes_id`?, `revoked_at`?, `revocation_reason`?, `created_at`, `updated_at`
- **`SkFileResponse`**: `file_name`?, `mime_type`?, `data_url`?, `download_url`?, `expires_at`?
- **`AssignmentRow`**: `id`, `employee_id`, `position_id`, `position_name`, `sk_number`?, `sk_id`?, `assignment_kind`?, `unit_type`?, `unit_id`?, `unit_label`?, `workforce_category`?, `employment_status`?, `starts_on`, `ends_on`?, `tmt`?, `decided_on`?, `status`, `notes`?, `created_at`, `updated_at`
- **`HistoryResponse`**: `employee_id`, `status_history`, `sk_documents`, `assignments`, `audit`, `audit_next_cursor`?
- **`PositionRow`**: `id`, `name`, `kind`, `level`, `equivalent_hours`, `description`?, `status`
- **`HrTransferRow`**: `id`, `employee_id`, `kind`, `from_unit_id`?, `to_unit_id`?, `position_label`, `effective_on`, `reason`?, `status`, `sk_number`?, `period_id`?

### A.5 Tabel dan kolom

**`hr_employment_status_history`** — migrasi `20261210000091_employee_classification_sk_assignments.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `employee_id` | `UUID` | ya | — | — | `mod_employees` |
| `status` | `VARCHAR(20)` | ya | — | `PENDING_SK`, `ACTIVE`, `INACTIVE`, `LEAVE`, `SUSPENDED`, `RETIRED`, `TERMINATED`, `DECEASED`, `REJECTED_SK` | — |
| `effective_on` | `DATE` | ya | — | — | — |
| `ends_on` | `DATE` | tidak | — | — | — |
| `reason` | `TEXT` | tidak | — | — | — |
| `sk_id` | `UUID` | tidak | — | — | `hr_sk_documents` |
| `created_by` | `UUID` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`hr_employment_statuses`** — migrasi `20261210000091_employee_classification_sk_assignments.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `code` | `VARCHAR(24)` | ya | — | — | — |
| `label` | `VARCHAR(120)` | ya | — | — | — |
| `category` | `VARCHAR(24)` | ya | — | `TETAP`, `TIDAK_TETAP`, `PENUGASAN`, `LAINNYA` | — |
| `sort_order` | `INTEGER` | ya | 0 | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, code)`

**`hr_functional_roles`** — migrasi `20261210000091_employee_classification_sk_assignments.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `code` | `VARCHAR(40)` | ya | — | — | — |
| `label` | `VARCHAR(120)` | ya | — | — | — |
| `workforce_category` | `VARCHAR(30)` | ya | — | `PENDIDIK`, `TENAGA_KEPENDIDIKAN` | — |
| `sort_order` | `INTEGER` | ya | 0 | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, code)`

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
| `assignment_kind` | `VARCHAR(16)` | tidak | — | `UTAMA`, `TAMBAHAN`, `RANGKAP`, `SEMENTARA` | — |
| `unit_type` | `VARCHAR(16)` | tidak | — | `FOUNDATION`, `INSTITUTION`, `UNIT` | — |
| `unit_id` | `UUID` | tidak | — | — | — |
| `unit_label` | `VARCHAR(200)` | tidak | — | — | — |
| `workforce_category` | `VARCHAR(30)` | tidak | — | `PENDIDIK`, `TENAGA_KEPENDIDIKAN` | — |
| `employment_status` | `VARCHAR(24)` | tidak | — | — | — |
| `sk_id` | `UUID` | tidak | — | — | `hr_sk_documents` |
| `tmt` | `DATE` | tidak | — | — | — |
| `decided_on` | `DATE` | tidak | — | — | — |
| `notes` | `TEXT` | tidak | — | — | — |
| `period_id` | `UUID` | tidak | — | — | — |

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

**`hr_sk_documents`** — migrasi `20261210000091_employee_classification_sk_assignments.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `employee_id` | `UUID` | ya | — | — | `mod_employees` |
| `purpose` | `VARCHAR(24)` | ya | — | `APPOINTMENT`, `ASSIGNMENT`, `TRANSFER`, `PROMOTION`, `TERMINATION`, `OTHER` | — |
| `decree_kind` | `VARCHAR(32)` | ya | — | `SK_YAYASAN`, `SK_LEMBAGA`, `SK_PNS`, `SK_KEMENAG`, `SK_DINAS`, `SK_PT`, `LAINNYA` | — |
| `issuer_type` | `VARCHAR(16)` | ya | — | `FOUNDATION`, `INSTITUTION`, `EXTERNAL` | — |
| `issuer_id` | `UUID` | tidak | — | — | — |
| `issuer_name` | `VARCHAR(200)` | tidak | — | — | — |
| `number` | `VARCHAR(80)` | tidak | — | — | — |
| `issued_on` | `DATE` | tidak | — | — | — |
| `effective_on` | `DATE` | tidak | — | — | — |
| `ends_on` | `DATE` | tidak | — | — | — |
| `title` | `VARCHAR(200)` | ya | — | — | — |
| `notes` | `TEXT` | tidak | — | — | — |
| `letter_id` | `UUID` | tidak | — | — | — |
| `sign_document_id` | `UUID` | tidak | — | — | — |
| `file_key` | `TEXT` | tidak | — | — | — |
| `file_name` | `VARCHAR(255)` | tidak | — | — | — |
| `mime_type` | `VARCHAR(100)` | tidak | — | — | — |
| `size_bytes` | `BIGINT` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | `DRAFT`, `SUBMITTED`, `APPROVED`, `ISSUED`, `REVOKED`, `SUPERSEDED` | — |
| `approval_request_id` | `UUID` | tidak | — | — | — |
| `supersedes_id` | `UUID` | tidak | — | — | `hr_sk_documents` |
| `revoked_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `revocation_reason` | `TEXT` | tidak | — | — | — |
| `metadata` | `JSONB` | ya | '{}' | — | — |
| `created_by` | `UUID` | tidak | — | — | — |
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
| `period_id` | `UUID` | tidak | — | — | — |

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
| `school_name` | `VARCHAR(200)` | tidak | — | — | — |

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
| `status` | `VARCHAR(20)` | ya | 'ACTIVE' | `PENDING_SK`, `ACTIVE`, `INACTIVE`, `LEAVE`, `SUSPENDED`, `RETIRED`, `TERMINATED`, `DECEASED`, `REJECTED_SK` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `birth_place` | `VARCHAR(100)` | tidak | — | — | — |
| `gender` | `CHAR(1)` | tidak | — | `L`, `P` | — |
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
| `gtk_type` | `VARCHAR(10)` | tidak | — | `GURU`, `TENDIK` | — |
| `employee_class` | `VARCHAR(24)` | tidak | — | `YAYASAN`, `SATUAN_PENDIDIKAN`, `PERGURUAN_TINGGI`, `LAINNYA` | — |
| `workforce_category` | `VARCHAR(30)` | tidak | — | `PENDIDIK`, `TENAGA_KEPENDIDIKAN` | — |
| `employment_status` | `VARCHAR(24)` | tidak | — | — | — |
| `functional_role` | `VARCHAR(40)` | tidak | — | — | — |
| `nidk` | `VARCHAR(30)` | tidak | — | — | — |
| `nup` | `VARCHAR(30)` | tidak | — | — | — |
| `started_on` | `DATE` | tidak | — | — | — |
| `appointed_on` | `DATE` | tidak | — | — | — |
| `satminkal_type` | `VARCHAR(16)` | tidak | — | `FOUNDATION`, `INSTITUTION`, `EXTERNAL` | — |
| `satminkal_id` | `UUID` | tidak | — | — | — |
| `satminkal_name` | `VARCHAR(200)` | tidak | — | — | — |
| `data_verification_status` | `VARCHAR(16)` | ya | 'UNVERIFIED' | `UNVERIFIED`, `NEEDS_REVIEW`, `VERIFIED` | — |

Unik: `UNIQUE (scope_id, nik)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `hr_employment_status_history.employee_id` | `mod_employees` | `employees` | tidak |
| `hr_employment_status_history.sk_id` | `hr_sk_documents` | `employees` | tidak |
| `hr_position_assignments.employee_id` | `mod_employees` | `employees` | tidak |
| `hr_position_assignments.position_id` | `hr_positions` | `employees` | tidak |
| `hr_position_assignments.sk_id` | `hr_sk_documents` | `employees` | tidak |
| `hr_sk_documents.employee_id` | `mod_employees` | `employees` | tidak |
| `hr_sk_documents.supersedes_id` | `hr_sk_documents` | `employees` | tidak |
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
| `edu_study_groups.cocurricular_coordinator_id` (modul `academic`) | `mod_employees` | `employees` | masuk |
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
| `ASSIGNMENT_ALREADY_ENDED` | — | Penugasan yang sudah berakhir tidak dapat diaktifkan kembali. | PATCH /employees/{id}/assignments/{assignment_id} |
| `ASSIGNMENT_DATE_ORDER` | — | Tanggal selesai tidak boleh sebelum tanggal mulai. | PATCH /employees/{id}/assignments/{assignment_id}; POST /employees/position-assignments; POST /employees/{id}/assignments |
| `ASSIGNMENT_END_DATE_REQUIRED` | — | Penugasan yang diakhiri wajib memiliki tanggal selesai. | PATCH /employees/{id}/assignments/{assignment_id}; POST /employees/position-assignments; POST /employees/{id}/assignments |
| `ASSIGNMENT_NOT_FOUND` | — | Penugasan tidak ditemukan. | PATCH /employees/{id}/assignments/{assignment_id} |
| `ASSIGNMENT_OVERLAP` | — | Pegawai sudah memegang jabatan ini secara aktif pada rentang tersebut. | POST /employees/position-assignments; POST /employees/{id}/assignments |
| `DECREE_DATE_ORDER` | — | Tanggal berakhir tidak boleh sebelum tanggal berlaku. | PATCH /employees/{id}/sk/{sk_id}; POST /employees/{id}/sk; POST /employees/{id}/sk/{sk_id}/supersede |
| `DECREE_FILE_NOT_FOUND` | — | SK ini tidak memiliki berkas unggahan. | GET /employees/{id}/sk/{sk_id}/file |
| `DECREE_ISSUED_ON_REQUIRED` | — | SK belum dapat diterbitkan karena tanggal penetapan SK belum diisi. Klik Ubah draf untuk melengkapi tanggal penetapan SK, lalu klik Terbitkan. | POST /employees/{id}/sk/{sk_id}/issue |
| `DECREE_ISSUER_NAME_REQUIRED` | — | SK dari instansi eksternal wajib mencantumkan nama instansi penerbit sebelum dapat disimpan atau diterbitkan. | PATCH /employees/{id}/sk/{sk_id}; POST /employees/{id}/sk; POST /employees/{id}/sk/{sk_id}/issue; POST /employees/{id}/sk/{sk_id}/supersede |
| `DECREE_NOT_EDITABLE` | — | SK yang sudah terbit, digantikan, atau dicabut tidak dapat diubah langsung. Gunakan aksi Ganti untuk membuat SK pengganti atau Cabut untuk membatalkan SK terbit. | PATCH /employees/{id}/sk/{sk_id} |
| `DECREE_NOT_FOUND` | — | SK tidak ditemukan. | GET /employees/{id}/sk/{sk_id}/file; PATCH /employees/{id}/assignments/{assignment_id}; PATCH /employees/{id}/sk/{sk_id}; POST /employees/position-assignments; POST /employees/{id}/assignments; POST /employees/{id}/sk/{sk_id}/issue; POST /employees/{id}/sk/{sk_id}/revoke; POST /employees/{id}/sk/{sk_id}/supersede; POST /employees/{id}/status |
| `DECREE_NOT_ISSUABLE` | — | SK berstatus {} tidak dapat diterbitkan. Hanya SK berstatus Draf, Diajukan, atau Disetujui yang bisa diterbitkan; gunakan aksi Ganti untuk membuat draf SK baru. | POST /employees/{id}/sk/{sk_id}/issue |
| `DECREE_NOT_ISSUED` | — | Penugasan hanya dapat merujuk SK yang sudah terbit. | PATCH /employees/{id}/assignments/{assignment_id}; POST /employees/position-assignments; POST /employees/{id}/assignments |
| `DECREE_NOT_REVOCABLE` | — | Hanya SK terbit yang dapat dicabut. | POST /employees/{id}/sk/{sk_id}/revoke |
| `DECREE_NOT_SUPERSEDABLE` | — | Hanya SK terbit yang dapat digantikan. | POST /employees/{id}/sk/{sk_id}/supersede |
| `DECREE_NUMBER_REQUIRED` | — | SK belum dapat diterbitkan karena nomor SK belum diisi. Klik Ubah draf untuk melengkapi nomor SK dan tanggal penetapan, lalu klik Terbitkan. | POST /employees/{id}/sk/{sk_id}/issue |
| `DECREE_REVOCATION_REASON_REQUIRED` | — | Alasan pencabutan wajib diisi. | POST /employees/{id}/sk/{sk_id}/revoke |
| `DECREE_SUPERSEDES_NOT_FOUND` | — | SK yang digantikan tidak ditemukan pada pegawai ini. | POST /employees/{id}/sk; POST /employees/{id}/sk/{sk_id}/supersede |
| `DECREE_TITLE_REQUIRED` | — | Judul SK wajib diisi (1-200 karakter) pada tahap pencatatan draf SK, misalnya \ | PATCH /employees/{id}/sk/{sk_id}; POST /employees/{id}/sk; POST /employees/{id}/sk/{sk_id}/supersede |
| `EMPLOYEE_NOT_FOUND` | — | Pegawai tidak ditemukan. | GET /employees/position-assignments; GET /employees/{id}; GET /employees/{id}/assignments; GET /employees/{id}/history; GET /employees/{id}/sk; PATCH /employees/{id}; PATCH /employees/{id}/educations/{education_id}; POST /employees/position-assignments; POST /employees/{id}/assignments; POST /employees/{id}/sk; POST /employees/{id}/sk/{sk_id}/supersede; POST /employees/{id}/status |
| `EMPTY_UPDATE` | — | Tidak ada kolom yang dikirim untuk diubah. | PATCH /employees/{id}; PATCH /employees/{id}/educations/{education_id} |
| `FILE_METADATA_REQUIRED` | — | Nama dan tipe berkas wajib diisi. | PATCH /employees/{id}/sk/{sk_id}; POST /employees/{id}/sk; POST /employees/{id}/sk/{sk_id}/supersede |
| `FILE_TOO_LARGE` | — | Ukuran berkas maksimum 2 MB. | PATCH /employees/{id}/sk/{sk_id}; POST /employees/{id}/sk; POST /employees/{id}/sk/{sk_id}/supersede |
| `HR_PROFILE_INCOMPLETE` | BR-HR-01 | Lengkapi biodata dan riwayat pendidikan GTK. | PATCH /employees/{id}; PATCH /employees/{id}/educations/{education_id}; POST /employees; POST /employees/{id}/educations |
| `IMPORT_EMPTY` | — | CSV wajib memiliki baris judul dan minimal satu baris data. | POST /employees/import |
| `IMPORT_HEADER_MISSING` | — | Kolom wajib `{required}` tidak ditemukan pada CSV. | POST /employees/import |
| `INSTITUTION_NOT_FOUND` | — | Lembaga tidak ditemukan. | PATCH /employees/{id}/assignments/{assignment_id}; POST /employees/position-assignments; POST /employees/{id}/assignments |
| `INVALID_BIRTH_DATE` | — | Tanggal lahir harus YYYY-MM-DD. | PATCH /employees/{id}; PATCH /employees/{id}/educations/{education_id}; POST /employees; POST /employees/import; POST /employees/{id}/educations |
| `INVALID_DATE` | — | {field} harus berformat YYYY-MM-DD. | PATCH /employees/{id}/assignments/{assignment_id}; PATCH /employees/{id}/sk/{sk_id}; POST /employees/import; POST /employees/position-assignments; POST /employees/{id}/assignments; POST /employees/{id}/status |
| `INVALID_EMPLOYMENT_STATUS` | — | Status kepegawaian tidak dikenali. | PATCH /employees/{id}; PATCH /employees/{id}/assignments/{assignment_id}; PATCH /employees/{id}/educations/{education_id}; POST /employees; POST /employees/import; POST /employees/position-assignments; POST /employees/{id}/assignments; POST /employees/{id}/educations |
| `INVALID_FILE_PAYLOAD` | — | Berkas harus dikirim sebagai data URL. | PATCH /employees/{id}/sk/{sk_id}; POST /employees/{id}/sk; POST /employees/{id}/sk/{sk_id}/supersede |
| `INVALID_NIK` | BR-EMP-01 | NIK harus 16 digit angka. | POST /employees; POST /employees/{id}/educations |
| `INVALID_PAYLOAD` | — | Isian mutasi pegawai tidak lengkap. | PATCH /employees/transfers/{id} |
| `INVALID_STATUS_TRANSITION` | BR-HR-02 | Status {} tidak dapat diubah menjadi {target}. | POST /employees/transfers/{id}/status; POST /employees/{id}/status |
| `INVALID_SUPERSEDES` | — | SK tidak dapat menggantikan pegawai. | POST /employees/{id}/sk; POST /employees/{id}/sk/{sk_id}/supersede |
| `INVALID_TRANSFER_KIND` | — | Jenis adalah mutasi atau tugas tambahan. | PATCH /employees/transfers/{id}; POST /employees/transfers |
| `INVALID_VERIFICATION_STATUS` | — | Status verifikasi data tidak dikenali. | PATCH /employees/{id}; PATCH /employees/{id}/educations/{education_id} |
| `NAME_REQUIRED` | BR-EMP-01 | Nama wajib diisi bila NIK belum terdaftar sebagai pengguna. | POST /employees; POST /employees/{id}/educations |
| `NIK_ALREADY_USED` | — | NIK sudah terdaftar pada ruang kerja ini. | POST /employees; POST /employees/{id}/educations |
| `NIK_IMMUTABLE` | BR-EMP-01 | NIK tidak dapat diubah; koreksi identitas lewat data orang. | PATCH /employees/{id}; PATCH /employees/{id}/educations/{education_id} |
| `NOT_FOUND` | — | Riwayat pendidikan tidak ditemukan. | DELETE /employees/{id}/educations/{education_id}; PATCH /employees/transfers/{id}; POST /employees/transfers/{id}/status |
| `ORG_UNIT_NOT_FOUND` | — | Unit kerja tidak ditemukan pada yayasan ini. | PATCH /employees/{id}/assignments/{assignment_id}; POST /employees/position-assignments; POST /employees/{id}/assignments |
| `POSITION_NOT_FOUND` | — | Jabatan tidak ditemukan pada ruang kerja ini. | POST /employees/position-assignments; POST /employees/{id}/assignments |
| `POSITION_REQUIRED` | — | Jabatan wajib diisi. | PATCH /employees/transfers/{id}; POST /employees/transfers |
| `TARGET_REQUIRED` | — | Pilih lembaga tujuan. | PATCH /employees/transfers/{id}; POST /employees/transfers |
| `TRANSFER_DECIDED` | — | Mutasi yang sudah diputuskan tidak dapat diubah. | PATCH /employees/transfers/{id} |
| `TRANSFER_TARGET_INVALID` | — | Lembaga tujuan harus berbeda dari lembaga asal. | PATCH /employees/transfers/{id}; POST /employees/transfers |
| `UNIT_OUT_OF_SCOPE` | — | Lembaga tujuan berada di luar yayasan Anda. | PATCH /employees/{id}/assignments/{assignment_id}; POST /employees/position-assignments; POST /employees/{id}/assignments |
| `UNIT_REQUIRED` | — | Unit internal wajib dipilih. | PATCH /employees/{id}/assignments/{assignment_id}; POST /employees/position-assignments; POST /employees/{id}/assignments |

### A.8 Konfigurasi UI web generik

Judul: **GTK** — layar `/employees/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `pegawai` | Pegawai | `mod_employees` | ya |
| `lintas-lembaga` | Penugasan lintas lembaga | `mod_employees` | ya |
| `jabatan` | Jabatan & tugas tambahan | `hr_positions` | ya |
| `penugasan-jabatan` | Pemangku jabatan | `hr_position_assignments` | ya |
| `mutasi` | Mutasi & tugas tambahan antar lembaga | `hr_transfers` | ya |
| `pendidikan` | Riwayat pendidikan | `mod_employee_educations` | tidak (tab anak/tautan) |

<!-- AUTO:END -->
