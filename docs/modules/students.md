# Peserta Didik & PPDB — `students`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `students` |
| Nama tampil | Peserta Didik (istilah mengikuti jenis lembaga: siswa/santri/mahasiswa/peserta) |
| Tier / kategori | Inti / Pendidikan |
| Prefix API | `/api/v1/students` |
| Crate | `mod-students` |
| Rute web | `/modules/students` (daftar), `/modules/students/{id}` (detail, target), `/modules/students/ppdb` (target) |
| Menu | Modul Inti › Pendidikan › Peserta Didik |
| Prasyarat | — (modul data pokok) |
| Dirujuk oleh | 21 tabel di 11 modul lain (lihat 4.2) |
| Peran terkait | `STUDENT` (portal), `GUARDIAN` (portal), `PPDB_APPLICANT` (pendaftar) |
| Status implementasi | Backend: buat, daftar, impor. UI web: halaman generik (form + tabel + impor Excel). Mobile: — |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Buku induk peserta didik per lembaga berbasis NIK, menjadi satu-satunya sumber
`student_id` bagi modul lain, dan pintu penerimaan peserta didik baru (PPDB/PSB/PMB).

**Pengguna.** Admin lembaga/TU (kelola buku induk), panitia PPDB (seleksi), wali dan siswa
(portal, data sendiri), calon pendaftar (formulir PPDB).

**Termasuk.** Identitas peserta didik, tautan ke data orang (`core_persons`) dan wali
(`core_guardianships`), status keanggotaan (aktif, lulus, mutasi, keluar), impor/ekspor massal,
PPDB (gelombang, jalur, pendaftar, seleksi, daftar ulang).

**Tidak termasuk.** Rombel, kurikulum, nilai, rapor (`academic`); tagihan (`invoicing`); kamar
asrama (`boarding`); kartu (`id_cards`). Modul tersebut merujuk `mod_students`.

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Buku induk | Satu baris per siswa per lembaga, unik `(scope_id, nik)`; data identitas diambil dari data orang (NIK). | Ada | BR-IDN-01 |
| F-02 | Tautan data orang | Setiap siswa ditautkan ke `core_persons` lewat `edutren_ensure_person` (NIK yang sama = satu orang lintas modul). | Ada | BR-IDN-01, keputusan NIK 2026-12-11 |
| F-03 | Nama dari akun NIK | `full_name` boleh kosong bila NIK sudah terdaftar sebagai pengguna; nama diambil dari akun. | Ada | migrasi `20261210000023` |
| F-04 | Impor massal | Berkas Excel/CSV dengan templat berpanduan; diperiksa per baris sebelum disimpan. | Ada | §9.1 standar |
| F-05 | Pencarian & filter | Cari nama/NIK/NIS; filter status, kelas/rombel, tahun masuk. | Belum | — |
| F-06 | Detail siswa | Halaman detail dengan tab dari modul lain (rombel, tagihan, presensi, BK terbatas, kesiswaan, asrama, perpustakaan). | Sebagian (`GET /students/{id}`) | K-64, T-110, T-262 |
| F-07 | Ubah data & status | Ubah atribut sekolah (kelas, NIS/NISN), mutasi masuk/keluar, kelulusan, cuti. | Sebagian (tambah/ubah atribut lewat API; status belum) | K-64 |
| F-08 | Data wali | Tautkan wali (orang ber-NIK) dengan hubungan (ayah/ibu/wali) dan undang akun wali. | Sebagian (tabel `core_guardianships` + pengikatan WP-1.3; tanpa endpoint/UI) | T-016, T-112 |
| F-09 | Atribut per rumpun | NISN/NIS (formal), NIS pondok/mukim (pesantren), batch/program (kursus), NIM/prodi/angkatan (PT). | Belum | 00 REFERENCE/02 §4, T-101 |
| F-10 | Dokumen lampiran | KK, akta, ijazah/SKL, KIP/PKH. | Belum | 00 REFERENCE/02 §3D |
| F-11 | PPDB terpisah per lembaga | Gelombang, jalur (zonasi/prestasi/afirmasi/reguler/mutasi), kuota, biaya formulir, tahapan seleksi. | Belum | 00 REFERENCE/02 §1–2 |
| F-12 | PPDB tersentral yayasan | Satu portal untuk semua unit, paket bundling, pilihan 1/2 dengan pengalihan otomatis. | Belum | 00 REFERENCE/02 §1 |
| F-13 | Pendaftaran mandiri | Akun pendaftar `PPDB_APPLICANT` lewat `POST /auth/ppdb-register` (inti), NIK wajib. | Sebagian (akun saja; formulir & seleksi Belum) | modul inti `auth` |
| F-14 | Daftar ulang & aktivasi | Saat lulus seleksi: buat siswa, nomor induk otomatis, rombel/kamar awal, tagihan awal, undangan akun wali. | Belum | 00 REFERENCE/02 §5 |
| F-15 | Ekspor | Ekspor buku induk CSV/XLSX/PDF mengikuti filter. | Belum | §9.2 standar |
| F-16 | Portal wali/siswa | Profil anak/siswa, baca saja. | Belum | T-112 |

## 4. Entitas dan Relasi

### 4.1 Entitas

| Entitas | Tabel | Deskripsi | Kunci/unik | Siklus |
|---|---|---|---|---|
| Peserta didik | `mod_students` | Keanggotaan seseorang sebagai siswa di satu lembaga (scope). | PK `id`; unik `(scope_id, nik)` | `status` (lihat 10); saat ini default `ACTIVE`, tanpa CHECK |
| Data orang (inti) | `core_persons` | Identitas orang lintas modul, kunci NIK. | `nik` | — |
| Perwalian (inti) | `core_guardianships` | Wali ↔ siswa (person ↔ person). | `(guardian_person_id, student_person_id)` | — |
| Gelombang PPDB | `ppdb_waves` | Periode, jalur, kuota, biaya, tahapan seleksi. | `(scope_id, code)` | `DRAFT → OPEN → CLOSED → ANNOUNCED` |
| Pendaftar PPDB | `ppdb_applications` | Formulir pendaftar per gelombang, pilihan 1/2, nilai seleksi, keputusan. | `(wave_id, person_id)` | lihat 10.2 |
| Berkas siswa (belum ada di kode) | — (belum ada tabel) | Kunci berkas KK/akta/ijazah. | — | — |

Kolom `mod_students` yang wajib ditampilkan: `nik`, `full_name`, `birth_date`, `grade`, `status`,
`created_at`, `person_id` (tautan data orang).

### 4.2 Relasi

| Relasi | Kardinalitas | Ketentuan |
|---|---|---|
| `mod_students.person_id` → `core_persons.id` | banyak siswa (lintas lembaga) : satu orang | Diisi otomatis saat buat/impor. Wajib terisi untuk data baru. |
| `core_guardianships` (wali → siswa) | banyak : banyak | Menentukan akses portal wali. |
| Masuk dari modul lain | satu siswa : banyak | `invoicing` (`mod_invoices`), `academic` (`edu_study_group_memberships`, `grd_scores`, `rpt_cards`), `elearning` (`lms_enrollments`), `cbt` (`cbt_student_attempts`), `counseling` (5 tabel `bk_*`), `student_affairs` (`saf_discipline_points`, `saf_warning_letters`, `saf_evote_voter_roll`), `industry` (`ind_pkl_placements`), `library` (`lib_circulations`, `lib_ebook_read_logs`), `boarding` (4 tabel `edu_*`). |

Karena dirujuk 21 tabel, siswa **tidak boleh dihapus fisik**; gunakan status/arsip.

```mermaid
erDiagram
    core_persons ||--o{ mod_students : "person_id"
    core_persons ||--o{ core_guardianships : "wali / anak"
    mod_students ||--o{ mod_invoices : "tagihan"
    mod_students ||--o{ edu_study_group_memberships : "rombel"
    mod_students ||--o{ bk_cases : "BK"
    mod_students ||--o{ lib_circulations : "pinjam buku"
    mod_students ||--o{ edu_dorm_placements : "asrama"
```

### 4.3 Tabel PPDB & mutasi (migrasi 20261210000032)

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Gelombang PPDB | `ppdb_waves` | — | `DRAFT → OPEN → CLOSED`; `track`: DOMISILI, PRESTASI, AFIRMASI, MUTASI, REGULER |
| Pendaftar PPDB | `ppdb_applications` | — | `SUBMITTED → VERIFIED → TESTED → ACCEPTED → ENROLLED` (`REJECTED`) |
| Mutasi/pindah lembaga | `stu_transfers` | — | `DRAFT → SUBMITTED → APPROVED → RECEIVED → DONE` (`REJECTED`, `CANCELLED`); `kind`: INTERNAL/OUT/IN |

`ppdb_applications.wave_id` → `ppdb_waves`; `stu_transfers` → `mod_students`, `core_institutions`
(`from_unit_id`, `to_unit_id`), dan `edu_study_groups` (`to_group_id`). Ketiganya ditulis lewat
`/api/v1/rows/students/<tabel>`; status hanya berubah lewat aksi modul.

## 5. Halaman dan UI

| ID | Rute web | Jenis | Entitas | Izin lihat | Status |
|---|---|---|---|---|---|
| H-01 | `/modules/students` | list | `mod_students` | `AcademicRead` | Sebagian |
| H-02 | `/modules/students/{id}` | detail | `mod_students` | `AcademicRead` | Belum |
| H-03 | drawer di H-01/H-02 | form | `mod_students` | `AcademicWrite` | Sebagian (tambah saja) |
| H-04 | `/modules/students/students/import` | `ImportScreen` | `mod_students` | `AcademicWrite` | Ada |
| H-05 | `/modules/students/ppdb` | list + dashboard | gelombang & pendaftar | `AcademicWrite` | Belum |
| H-06 | `/modules/students/ppdb/{wave}/pendaftar/{id}` | detail | pendaftar | `AcademicWrite` | Belum |
| H-07 | `/daftar/<slug-lembaga>` (publik) | form | pendaftar | publik + akun pendaftar | Belum |
| H-08 | `/portal/students` | detail | siswa/anak | `PortalSelf` | Belum |

### 5.1 H-01 Daftar Peserta Didik
- Kartu ringkasan: jumlah siswa aktif, per tingkat/kelas, pendaftar PPDB terbuka (bila F-11 ada).
- Pencarian: nama, NIK (penuh atau 6 digit terakhir), NIS/NISN.
- Filter: status (default Aktif), kelas/rombel (`EntityPicker` rombel dari `academic`), tahun masuk, jenis kelamin.
- Kolom: NIK (termasker sesuai izin), Nama, Kelas/Rombel, Status, Tanggal daftar.
- Urutan: nama A–Z dan terbaru; paginasi keyset 50 baris.
- Aksi baris: **Lihat**, **Ubah**; menu Lainnya: Ubah status, Cetak kartu (bila `id_cards` aktif).
- Aksi massal: Ubah status, Pindahkan rombel (memanggil `academic`), Cetak kartu, Buat tagihan (memanggil `invoicing`), Ekspor terpilih.
- Tombol kanan atas: **Tambah Peserta Didik**, menu **Impor**, **Ekspor**.
- Kosong: "Belum ada peserta didik. Tambah satu per satu atau impor dari Excel."
- Kondisi kode: UI generik menampilkan 4 kolom (NIK, Nama, Kelas, Status) dari `GET /students` (maks 200 baris terbaru), tanpa pencarian/filter/paginasi.

### 5.2 H-02 Detail Peserta Didik
- Header: nama, NIK termasker, status (teks), kelas/rombel aktif, tautan data orang.
- Tab: **Ringkasan** (identitas dari `core_persons` + atribut sekolah), **Wali** (daftar wali + undang akun),
  **Akademik** (slot `academic`: rombel, nilai, rapor), **Keuangan** (slot `invoicing`: tagihan & saldo),
  **Presensi** (slot `attendance`), **Kesiswaan** (slot `student_affairs`), **BK** (slot `counseling`, hanya
  pemegang akses kasus K-19), **Asrama** (slot `boarding`), **Perpustakaan** (slot `library`),
  **Berkas**, **Riwayat** (audit).
- Tombol: Ubah, Ubah status, Cetak kartu, Arsipkan.

### 5.3 H-05/H-06 PPDB
- H-05: daftar gelombang (nama, jalur, periode, kuota, terisi, status) + dasbor (pendaftar per tahap).
- H-06: detail pendaftar: biodata (dari data orang), pilihan 1/2, berkas, nilai tiap tahap, keputusan, tombol **Luluskan**, **Tolak**, **Alihkan ke pilihan 2**, **Daftar ulang**.

## 6. Form dan Input

### FM-01 Tambah Peserta Didik — `POST /students`

| Label | Field API | Input | Wajib | Validasi/aturan | Sumber/default | Status |
|---|---|---|---|---|---|---|
| NIK | `nik` | `EntityPicker` data orang (cari NIK/nama) | ya | 16 digit angka (`INVALID_NIK`); unik per lembaga (`NIK_ALREADY_USED`) | — | Sebagian (input teks) |
| Nama lengkap | `full_name` | teks, terisi otomatis dari data orang | ya bila NIK belum terdaftar | `NAME_REQUIRED` bila NIK belum punya akun/data orang | dari akun pemilik NIK | Ada |
| Tanggal lahir | `birth_date` | tanggal | ya | `YYYY-MM-DD` (`INVALID_BIRTH_DATE`); tidak di masa depan | dari data orang | Ada (validasi masa depan Belum) |
| Kelas | `grade` | `EntityPicker` rombel (target) | tidak | dipilih di isian Rombel (`study_group_id`); `grade` mengikuti keanggotaan rombel (K-78) | — | Ada |
| Jenis kelamin, tempat lahir, agama | (data orang) | pilihan/teks | ya | sesuai `core_persons` | dari data orang | Belum |
| NIS/NISN atau atribut rumpun | `school_attrs` (target) | teks | sesuai rumpun | unik per lembaga | — | Belum |
| Tanggal masuk | `enrolled_on` (target) | tanggal | ya | ≤ hari ini | hari ini | Belum |

### FM-02 Ubah Peserta Didik — target `PATCH /students/{id}`
Field sama dengan FM-01 kecuali NIK (tidak dapat diubah; koreksi NIK lewat data orang oleh admin).
Status: Ada (API dan UI).

### FM-03 Ubah Status — target `POST /students/{id}/status`
| Label | Field | Input | Wajib | Validasi | Status |
|---|---|---|---|---|---|
| Status baru | `status` | pilihan | ya | transisi valid (10.1) | Ada |
| Tanggal berlaku | `effective_on` | tanggal | ya | ≤ hari ini | Ada (opsional, bawaan hari ini) |
| Alasan / tujuan mutasi | `reason` | area teks | ya untuk Mutasi/Keluar | maks 500 | Ada |

### FM-04 Gelombang PPDB (`POST /students/ppdb-waves`)
Nama, jalur (multi), periode buka–tutup, kuota per jalur, biaya formulir (uang), tahapan seleksi
(urutan: berkas, tes, wawancara, keputusan), pilihan 2 diizinkan (saklar). Status: Belum.

### FM-05 Formulir Pendaftaran (`POST /students/ppdb-applications`; formulir publik belum ada di kode)
Biodata orang (NIK, nama, TTL, jenis kelamin, agama, alamat), data wali (NIK, nama, HP), sekolah
asal, jalur, pilihan 1/2, unggah berkas. Status: Sebagian (akun lewat `POST /auth/ppdb-register`).

## 7. Tombol dan Aksi

| ID | Tombol | Lokasi | Izin | Konfirmasi | Endpoint | Efek | Status |
|---|---|---|---|---|---|---|---|
| A-01 | Tambah Peserta Didik | H-01 | `AcademicWrite` | — | `POST /students` | buat siswa + tautan data orang | Ada |
| A-02 | Impor | H-01 | `AcademicWrite` | ringkasan per baris | `POST /students/import?dry_run=` | tambah massal; NIK yang sudah ada ditolak dengan keterangan baris | Ada |
| A-03 | Ekspor | H-01 | `AcademicRead` | — | target `GET /students/export` | unduh CSV/XLSX | Belum |
| A-04 | Ubah | H-01, H-02 | `AcademicWrite` | — | `PATCH /students/{id}` | ubah atribut | Ada (API); UI Ada |
| A-05 | Ubah status (Mutasi, Luluskan, Keluar, Cuti, Aktifkan) | H-02, massal | `AcademicWrite` | ya, sebut nama & status | `POST /students/{id}/status` | ubah status + catat riwayat | Ada (API); UI Ada |
| A-06 | Arsipkan / Pulihkan | H-02, massal | `Manage` | ya | target, belum ada di kode: `POST /students/{id}/archive` | sembunyikan dari daftar | Belum |
| A-07 | Undang akun wali | H-02 tab Wali | `AcademicWrite` | — | memakai `POST /auth/users` (inti) peran `GUARDIAN` | akun wali + perwalian | Belum (UI) |
| A-08 | Cetak kartu | H-01, H-02 | izin `id_cards` | — | `POST /id_cards` | kartu pelajar | Sebagian (via modul `id_cards`) |
| A-09 | Lihat daftar | H-01 | `AcademicRead` | — | `GET /students` | daftar | Ada (tanpa izin baca khusus) |
| A-10 | Lihat wali | H-02 tab Wali | `AcademicRead` | — | `GET /students/{id}/guardians` | relasi `core_guardianships` | API Ada |
| A-11 | Tambah wali | H-02 tab Wali | `AcademicWrite` | — | `POST /students/{id}/guardians` | buat data orang bila NIK belum ada (`edutren_ensure_person`; nama dan tanggal lahir wajib, `GUARDIAN_DATA_INCOMPLETE`) lalu tautkan | API Ada |
| A-12 | Lepas wali | H-02 tab Wali | `AcademicWrite` | ya | `DELETE /students/{id}/guardians` | hapus perwalian saja, bukan data orang | API Ada |

### 7.1 Endpoint dari router gabungan

Endpoint berikut dipasang lewat `.merge(...)` di router modul dan baru terdata setelah inventaris mengikuti router gabungan (PR 63 modul). Ketentuannya sama dengan aksi di atas.

| Aksi | Izin | Endpoint | Galat utama | Status |
|---|---|---|---|---|
| list transfers | `AcademicRead` | `GET /students/transfers` | — | Ada (API) |
| create transfer | `AcademicWrite` | `POST /students/transfers` | — | Ada (API) |
| update transfer status | `Approve` | `POST /students/transfers/{id}/status` | `NOT_FOUND` | Ada (API) |
| update transfer | `AcademicWrite` | `PATCH /students/transfers/{id}` | hanya selama `DRAFT` | Ada (API dan UI) |
| lembaga tujuan mutasi | `AcademicRead` | `GET /students/transfers/targets` | lembaga lain seyayasan yang sejenjang (K-104) | Ada (API dan UI) |
| surat pindah | `AcademicRead` | `GET /students/transfers/{id}/letter` | `TRANSFER_LETTER_NOT_FOUND` untuk mutasi masuk | Ada (API dan UI) |
| daftar dosen PA | `AcademicRead` | `GET /students/advisors` | jumlah bimbingan tiap dosen dan mahasiswa yang belum punya PA (K-113) | Ada (API dan UI) |
| bimbingan satu dosen | `AcademicRead` | `GET /students/advisors/{employee_id}/students` | `ADVISOR_NOT_FOUND` | Ada (API dan UI) |
| atur bimbingan | `AcademicWrite`, bagian akademik | `PATCH /students/advisors/{employee_id}/students` | `ADVISEES_INVALID`, `ADVISEES_CHANGED`, `ADVISOR_INACTIVE`, `ACADEMIC_OFFICE_ONLY` | Ada (API dan UI) |
| daftar orang tua/wali | `AcademicRead` | `GET /students/guardians`, `GET /students/guardians/{id}` | — | Ada (API dan UI) |
| tambah orang tua/wali | `AcademicWrite` | `POST /students/guardians` | — | Ada (API dan UI) |
| ubah orang tua/wali | `AcademicWrite` | `PATCH /students/guardians/{id}` | — | Ada (API dan UI) |
| lepas orang tua/wali | `AcademicWrite` | `DELETE /students/guardians/{id}` | hubungan dilepas, data orang tetap | Ada (API dan UI) |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Impor CSV/XLSX | Kolom mengikuti formulir tambah; rombel dan prodi ditulis dengan nama. Kunci alami: NIK per lembaga. `dry_run=true` memeriksa tanpa menyimpan. Hasil `ImportReport` berisi galat per baris; satu baris salah membatalkan batch (maks 500 baris). Wali diimpor terpisah di `/modules/students/guardians/import`. | Ada |
| B-02 | Ekspor | Kolom tabel + tanggal lahir, wali utama, rombel; NIK dimasker sesuai izin. | Belum |
| B-03 | Ubah status massal | Luluskan satu angkatan, mutasi kelompok. | Belum |
| B-04 | Pindah rombel / naik kelas | Diteruskan ke `academic` (keanggotaan rombel). | Belum |
| B-05 | Cetak kartu massal | Diteruskan ke `id_cards`. | Belum |
| B-06 | Tagihan banyak siswa | Lewat **Item tagihan** di modul `invoicing`. | Ada |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip | Catatan |
|---|---|---|---|---|---|---|
| Peserta didik (`mod_students`) | Ada `POST /students`; massal `POST /students/import` | Ada `GET /students` (maks 200, tanpa keyset/filter) | Ada `GET /students/{id}` | Ada `PATCH /students/{id}` | Hapus: **Tidak boleh** (dirujuk 21 tabel). Arsip: Belum | — |
| Gelombang PPDB | Belum | Belum | Belum | Belum | Hapus hanya draft | — |
| Pendaftar PPDB | Belum (sebagian: akun via `/auth/ppdb-register`) | Belum | Belum | Belum (sebelum diputuskan) | Tidak boleh setelah keputusan | — |

## 10. Alur Status

### 10.1 Peserta didik (target; kode saat ini hanya `ACTIVE`, tanpa CHECK)

```mermaid
stateDiagram-v2
    [*] --> ACTIVE: dibuat / daftar ulang
    ACTIVE --> ON_LEAVE: cuti
    ON_LEAVE --> ACTIVE: aktif kembali
    ACTIVE --> TRANSFERRED_OUT: mutasi keluar
    ACTIVE --> GRADUATED: lulus
    ACTIVE --> DROPPED_OUT: keluar
    TRANSFERRED_OUT --> [*]
    GRADUATED --> [*]
    DROPPED_OUT --> [*]
```

Siswa non-aktif tidak muncul di pemilih siswa modul lain (tagihan baru, presensi, rombel).

### 10.2 Pendaftar PPDB (target)
`DRAFT → SUBMITTED → VERIFIED → TESTED → ACCEPTED | REJECTED | REDIRECTED (pilihan 2) → RE_REGISTERED`.
`RE_REGISTERED` membuat baris `mod_students` (F-14).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | NIK 16 digit angka. | `INVALID_NIK` (BR-STU-01) | Ada |
| R-02 | Satu NIK satu baris siswa per lembaga. | UNIQUE `(scope_id, nik)` → `NIK_ALREADY_USED` | Ada |
| R-03 | NIK yang sama di modul lain = satu data orang. | `edutren_ensure_person` (BR-IDN-01) | Ada |
| R-04 | Nama wajib kecuali NIK sudah terdaftar sebagai pengguna/orang. | `NAME_REQUIRED` | Ada |
| R-05 | Tanggal lahir `YYYY-MM-DD`. | `INVALID_BIRTH_DATE` | Ada |
| R-06 | Impor tidak boleh kosong dan maksimal 500 baris per permintaan. | `EMPTY_IMPORT`, `IMPORT_TOO_LARGE` | Ada |
| R-07 | Siswa tidak dihapus fisik setelah dirujuk modul lain. | tidak ada endpoint hapus | Ada (dengan tidak menyediakan hapus) |
| R-08 | Transisi status hanya sesuai 10.1; mutasi/keluar wajib alasan. | target `INVALID_STATUS_TRANSITION` | Belum |
| R-09 | Kuota gelombang PPDB tidak boleh terlampaui saat menerima pendaftar. | target, belum ada di kode: `ADMISSION_QUOTA_FULL` | Belum |

## 12. Hak Akses

| Aksi | Izin | Peran bawaan (ROLE_GRANTS) | Catatan |
|---|---|---|---|
| Lihat daftar/detail | `AcademicRead` (target) | ADMIN, PRINCIPAL/HEAD/KEPALA, TEACHER/GURU, STAFF, COUNSELOR/BK | Kode: `GET /students` hanya butuh login (gap G-02). |
| Tambah, impor, ubah, status | `AcademicWrite` | ADMIN, PRINCIPAL/HEAD/KEPALA, TEACHER/GURU, STAFF | Sebaiknya dipersempit ke TU/admin akademik (keputusan pemilik). |
| Arsip | `Manage` | ADMIN | — |
| Portal profil sendiri/anak | `PortalSelf` | STUDENT, GUARDIAN | lewat `/portal/*` (target). |
| PPDB kelola | `AcademicWrite` | panitia (peran target `ADMISSION_COMMITTEE`) | Belum ada peran khusus. |

## 13. Integrasi, Audit, dan Notifikasi

- **Data orang:** `edutren_ensure_person` menautkan `person_id`; nama dari `edutren_person_name(nik)`.
- **Modul perujuk:** 11 modul memakai `student_id` (4.2). Siswa non-aktif tidak boleh dipilih untuk transaksi baru (target).
- **Academic:** penempatan rombel (`edu_study_group_memberships`) dilakukan di `academic`; `grade` di sini hanya teks sementara (T-101).
- **Invoicing:** tagihan awal saat daftar ulang (F-14, target); tagihan formulir PPDB (target).
- **Audit:** tulis dicatat audit gateway (`api:students`); belum ada aksi audit domain.
- **Notifikasi (T-113, target):** pendaftar — status seleksi; wali — undangan akun, perubahan status anak.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Halaman detail, ubah, ubah status, arsip belum ada. | Data salah tidak dapat dikoreksi dari UI. | P1 | T-110, T-111 |
| G-02 | `GET /students` tanpa izin baca khusus dan tanpa keyset/pencarian. | Semua pengguna login dapat membaca; daftar > 200 tidak terjangkau. | P1 | T-103 (perluasan), §10 standar |
| G-03 | Status siswa tanpa CHECK dan tanpa alur. | Tidak ada mutasi/kelulusan resmi. | P1 | — |
| G-04 | `grade` teks bebas, bukan relasi rombel. | Kelas tidak sinkron dengan `academic`. | P2 | T-101 |
| G-05 | Data wali tanpa endpoint/UI. | Portal wali tidak dapat dipakai end-to-end. | P1 | T-016 (lanjutan), T-112 |
| G-06 | PPDB (gelombang, formulir, seleksi, daftar ulang) belum ada. | Penerimaan siswa di luar sistem. | P1 | — |
| G-07 | ~~Impor tanpa dry-run/laporan galat; NIK ganda dilewati tanpa laporan.~~ | Selesai: dry-run dan galat per baris. | — | — |
| G-08 | Ekspor belum ada. | Pelaporan manual. | P2 | §9.2 standar |
| G-09 | Atribut rumpun (NISN/NIS/NIM/mukim/batch) dan berkas belum ada. | Buku induk belum memenuhi kebutuhan dapodik/EMIS/PDDIKTI. | P2 | T-280 (profil per rumpun) |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `students` |
| Nama manifest | Data Siswa |
| Tier | Inti (core) |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-students` |
| Prefix API | `/api/v1/students` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | `OPERATOR` (Operator Data), `STUDENT` (Siswa (portal)), `GUARDIAN` (Wali (portal)), `PPDB_APPLICANT` (Calon Peserta Didik) |
| UI web generik `/modules/students` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/education/screens/AdmissionPage.svelte`, `frontend/apps/web/src/lib/modules/education/screens/AdvisorsScreen.svelte` |
| Jumlah endpoint / tabel | 24 / 4 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/students` | `list` | staff | AcademicRead + AcademicWrite | StudentListQuery | halaman `StudentRow` | — | — |
| POST | `/students` | `create` | staff | AcademicWrite | StudentInput | `StudentRow` | gateway | — |
| POST | `/students/import` | `import_students` | staff | AcademicWrite | ImportRequest | `ImportReport` | domain + gateway | — |
| GET | `/students/export` | `export_students` | staff | AcademicRead | KeysetQuery | Response | — | — |
| GET | `/students/{id}` | `get_one` | staff | AcademicRead + AcademicWrite | path:Uuid | `StudentDetail` | domain + gateway | — |
| PATCH | `/students/{id}` | `update` | staff | AcademicWrite | UpdateRequest | `StudentDetail` | domain + gateway | — |
| POST | `/students/{id}/status` | `change_status` | staff | AcademicWrite | StatusRequest | `StudentDetail` | domain + gateway | — |
| GET | `/students/{id}/guardians` | `list_guardians` | staff | AcademicRead + AcademicWrite | KeysetQuery | Response | — | — |
| POST | `/students/{id}/guardians` | `link_guardian` | staff | AcademicWrite | GuardianInput | `GuardianRow` | gateway | — |
| DELETE | `/students/{id}/guardians` | `unlink_guardian` | staff | AcademicWrite | GuardianLink | `Value` | domain + gateway | — |
| GET | `/students/advisors` | `list_advisors` | staff | AcademicRead + AcademicWrite | — | `Advisors` | domain + gateway | — |
| GET | `/students/advisors/{employee_id}/students` | `show_advisees` | staff | AcademicRead | path:Uuid | `Advisees` | — | — |
| PATCH | `/students/advisors/{employee_id}/students` | `save_advisees` | staff | AcademicWrite | AdviseeChanges | `Advisees` | gateway | — |
| GET | `/students/guardians` | `list` | staff | AcademicRead + AcademicWrite | StudentListQuery | halaman `StudentRow` | — | — |
| POST | `/students/guardians` | `create` | staff | AcademicWrite | StudentInput | `StudentRow` | gateway | — |
| GET | `/students/guardians/{id}` | `get_one` | staff | AcademicRead + AcademicWrite | path:Uuid | `StudentDetail` | domain + gateway | — |
| PATCH | `/students/guardians/{id}` | `update` | staff | AcademicWrite | UpdateRequest | `StudentDetail` | domain + gateway | — |
| DELETE | `/students/guardians/{id}` | `remove` | staff | AcademicWrite | path:Uuid | `Value` | domain + gateway | — |
| GET | `/students/transfers` | `list` | staff | AcademicRead + AcademicWrite | StudentListQuery | halaman `StudentRow` | — | — |
| POST | `/students/transfers` | `create` | staff | AcademicWrite | StudentInput | `StudentRow` | gateway | — |
| GET | `/students/transfers/targets` | `targets` | staff | AcademicRead | — | daftar `TargetRow` | — | — |
| PATCH | `/students/transfers/{id}` | `update` | staff | AcademicWrite | UpdateRequest | `StudentDetail` | domain + gateway | — |
| POST | `/students/transfers/{id}/status` | `update_status` | staff | Approve | StatusRequest | `TransferRow` | domain + gateway | — |
| GET | `/students/transfers/{id}/letter` | `letter` | staff | AcademicRead | path:Uuid | `TransferLetter` | — | — |

### A.3 DTO request

**`StudentListQuery`** — dipakai `GET /students`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `institution_id` | `Option<Uuid>` | tidak | One institution of the Foundation (Foundation workspace only). |

**`StudentInput`** — dipakai `POST /students`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `nik` | `String` | ya | — |
| `full_name` | `String` | tidak | May be empty when the NIK is already registered as a user; the name is taken from the account. |
| `birth_date` | `String` | ya | — |
| `grade` | `Option<String>` | tidak | — |
| `nis` | `Option<String>` | tidak | Biodata & institution columns from the form; previously ignored so the list/detail showed "—" even when the user filled them in. |
| `nisn` | `Option<String>` | tidak | — |
| `gender` | `Option<String>` | tidak | — |
| `birth_place` | `Option<String>` | tidak | — |
| `religion` | `Option<String>` | tidak | — |
| `address` | `Option<String>` | tidak | — |
| `study_group_id` | `Option<Uuid>` | tidak | — |
| `enrolled_on` | `Option<String>` | tidak | — |
| `boarding_status` | `Option<String>` | tidak | — |
| `study_program_id` | `Option<Uuid>` | tidak | — |
| `entry_year` | `Option<i32>` | tidak | — |
| `advisor_employee_id` | `Option<Uuid>` | tidak | — |

**`ImportRequest`** — dipakai `POST /students/import`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `rows` | `Vec<StudentInput>` | ya | — |

**`KeysetQuery`** — dipakai `GET /students/export`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`UpdateRequest`** — dipakai `PATCH /students/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `nik` | `Option<String>` | tidak | — |
| `full_name` | `Option<String>` | tidak | — |
| `birth_date` | `Option<String>` | tidak | — |
| `birth_place` | `Option<Option<String>>` | tidak | — |
| `gender` | `Option<Option<String>>` | tidak | — |
| `religion` | `Option<Option<String>>` | tidak | — |
| `address` | `Option<Option<String>>` | tidak | — |
| `grade` | `Option<Option<String>>` | tidak | — |
| `nis` | `Option<Option<String>>` | tidak | — |
| `nisn` | `Option<Option<String>>` | tidak | — |
| `study_group_id` | `Option<Option<Uuid>>` | tidak | — |
| `enrolled_on` | `Option<Option<String>>` | tidak | — |
| `boarding_status` | `Option<Option<String>>` | tidak | — |
| `study_program_id` | `Option<Option<Uuid>>` | tidak | — |
| `entry_year` | `Option<Option<i32>>` | tidak | — |
| `advisor_employee_id` | `Option<Option<Uuid>>` | tidak | — |

**`StatusRequest`** — dipakai `POST /students/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |
| `effective_on` | `Option<String>` | tidak | — |
| `reason` | `Option<String>` | tidak | — |

**`GuardianInput`** — dipakai `POST /students/{id}/guardians`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `relation` | `Option<String>` | tidak | `AYAH`, `IBU`, or `WALI` (when empty). |
| `guardian_person_id` | `Option<Uuid>` | tidak | The guardian person; `nik` finds or creates one instead. |
| `nik` | `Option<String>` | tidak | — |
| `full_name` | `Option<String>` | tidak | — |
| `birth_date` | `Option<chrono::NaiveDate>` | tidak | Required with `nik` when that person is not registered yet. |
| `gender` | `Option<String>` | tidak | `L` or `P`; only used for a guardian who is not registered yet. |

**`GuardianLink`** — dipakai `DELETE /students/{id}/guardians`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `guardian_person_id` | `Uuid` | ya | — |

**`AdviseeChanges`** — dipakai `PATCH /students/advisors/{employee_id}/students`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

### A.4 DTO response

- **`StudentRow`**: `id`, `nik`, `full_name`, `birth_date`, `grade`?, `nis`?, `nisn`?, `gender`?, `study_group_id`?, `boarding_status`?, `study_program_id`?, `entry_year`?, `advisor_employee_id`?, `status`, `created_at`, `enrolled_on`?, `institution_id`?, `institution_name`?
- **`StudentDetail`**: `id`, `scope_type`, `scope_id`, `person_id`?, `nik`, `full_name`, `birth_date`, `birth_place`?, `gender`?, `religion`?, `address`?, `grade`?, `nis`?, `nisn`?, `study_group_id`?, `boarding_status`?, `study_program_id`?, `entry_year`?, `advisor_employee_id`?, `enrolled_on`?, `enrollment_verified_at`?, `status`, `created_at`
- **`GuardianRow`**: `id`, `student_id`, `student_name`, `guardian_person_id`, `relation`, `is_primary`, `full_name`, `nik`, `birth_date`, `gender`?, `phone`?, `email`?, `occupation`?, `address_line`?, `institution_name`?, `created_at`
- **`TargetRow`**: `id`, `label`, `hint`?
- **`TransferRow`**: `id`, `scope_id`, `transfer_number`?, `student_id`, `student_name`, `kind`, `from_unit_id`?, `from_unit_name`?, `to_unit_id`?, `to_unit_name`?, `school_name`?, `reason`, `effective_on`?, `status`, `to_group_id`?, `document_key`?, `period_id`?
- **`TransferLetter`**: `number`?, `status`, `effective_on`?, `reason`, `destination`?, `institution_name`, `institution_npsn`?, `institution_nsm`?, `student_name`, `nis`?, `nisn`?, `birth_place`?, `birth_date`, `gender`?, `grade`?, `guardian_name`?

### A.5 Tabel dan kolom

**`mod_students`** — migrasi `20261203000001_fase1_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `nik` | `VARCHAR(20)` | ya | — | — | — |
| `full_name` | `VARCHAR(200)` | ya | — | — | — |
| `birth_date` | `DATE` | ya | — | — | — |
| `grade` | `VARCHAR(40)` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'ACTIVE' | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |
| `nisn` | `VARCHAR(20)` | tidak | — | — | — |
| `nis` | `VARCHAR(30)` | tidak | — | — | — |
| `gender` | `CHAR(1)` | tidak | — | — | — |
| `birth_place` | `VARCHAR(100)` | tidak | — | — | — |
| `religion` | `VARCHAR(20)` | tidak | — | — | — |
| `address` | `TEXT` | tidak | — | — | — |
| `study_group_id` | `UUID` | tidak | — | — | `edu_study_groups` |
| `enrolled_on` | `DATE` | tidak | — | — | — |
| `enrollment_verified_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `enrollment_verified_by` | `UUID` | tidak | — | — | `core_users` |
| `boarding_status` | `VARCHAR(20)` | tidak | — | — | — |
| `study_program_id` | `UUID` | tidak | — | — | — |
| `entry_year` | `INTEGER` | tidak | — | — | — |
| `advisor_employee_id` | `UUID` | tidak | — | — | `mod_employees` |

Unik: `UNIQUE (scope_id, nik)`

**`ppdb_applications`** — migrasi `20261210000032_students_ppdb_transfers.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `wave_id` | `UUID` | ya | — | — | `ppdb_waves` |
| `registration_number` | `VARCHAR(40)` | ya | — | — | — |
| `nik` | `VARCHAR(20)` | ya | — | — | — |
| `full_name` | `VARCHAR(200)` | ya | — | — | — |
| `birth_date` | `DATE` | ya | — | — | — |
| `gender` | `CHAR(1)` | tidak | — | `L`, `P` | — |
| `origin_school` | `VARCHAR(200)` | tidak | — | — | — |
| `guardian_name` | `VARCHAR(200)` | tidak | — | — | — |
| `guardian_phone` | `VARCHAR(30)` | tidak | — | — | — |
| `study_program_id` | `UUID` | tidak | — | — | — |
| `test_score` | `NUMERIC(6, 2)` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'SUBMITTED' | `SUBMITTED`, `VERIFIED`, `TESTED`, `ACCEPTED`, `REJECTED`, `ENROLLED` | — |
| `note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `applicant_user_id` | `UUID` | tidak | — | — | `core_users` |
| `enrolled_student_id` | `UUID` | tidak | — | — | `mod_students` |
| `fee_status` | `VARCHAR(20)` | ya | 'UNPAID' | — | — |
| `fee_minor` | `BIGINT` | tidak | — | — | — |
| `fee_channel` | `VARCHAR(16)` | tidak | — | — | — |
| `fee_paid_on` | `DATE` | tidak | — | — | — |
| `fee_account_label` | `VARCHAR(240)` | tidak | — | — | — |
| `fee_sender_name` | `VARCHAR(120)` | tidak | — | — | — |
| `fee_proof_key` | `VARCHAR(120)` | tidak | — | — | — |
| `fee_reason` | `VARCHAR(300)` | tidak | — | — | — |

Unik: `UNIQUE (scope_id, registration_number)`

**`ppdb_waves`** — migrasi `20261210000032_students_ppdb_transfers.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `track` | `VARCHAR(20)` | ya | — | `DOMISILI`, `PRESTASI`, `AFIRMASI`, `MUTASI`, `REGULER` | — |
| `opens_on` | `DATE` | ya | — | — | — |
| `closes_on` | `DATE` | ya | — | — | — |
| `quota` | `INTEGER` | ya | — | — | — |
| `form_fee_minor` | `BIGINT` | ya | 0 | — | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | `DRAFT`, `OPEN`, `CLOSED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `academic_year_id` | `UUID` | tidak | — | — | `edu_academic_years` |

**`stu_transfers`** — migrasi `20261210000032_students_ppdb_transfers.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `transfer_number` | `VARCHAR(50)` | tidak | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `kind` | `VARCHAR(16)` | ya | — | `INTERNAL`, `OUT`, `IN` | — |
| `from_unit_id` | `UUID` | tidak | — | — | `core_institutions` |
| `to_unit_id` | `UUID` | tidak | — | — | `core_institutions` |
| `to_group_id` | `UUID` | tidak | — | — | `edu_study_groups` |
| `school_name` | `VARCHAR(200)` | tidak | — | — | — |
| `reason` | `TEXT` | ya | — | — | — |
| `effective_on` | `DATE` | tidak | — | — | — |
| `new_member_number` | `VARCHAR(40)` | tidak | — | — | — |
| `document_key` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | `DRAFT`, `SUBMITTED`, `APPROVED`, `RECEIVED`, `DONE`, `REJECTED`, `CANCELLED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `period_id` | `UUID` | tidak | — | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_students.person_id` | `core_persons` | `core` | tidak |
| `mod_students.study_group_id` | `edu_study_groups` | `academic` | ya |
| `mod_students.enrollment_verified_by` | `core_users` | `core` | tidak |
| `mod_students.advisor_employee_id` | `mod_employees` | `employees` | ya |
| `ppdb_applications.wave_id` | `ppdb_waves` | `students` | tidak |
| `ppdb_applications.applicant_user_id` | `core_users` | `core` | tidak |
| `ppdb_applications.enrolled_student_id` | `mod_students` | `students` | tidak |
| `ppdb_waves.academic_year_id` | `edu_academic_years` | `academic` | ya |
| `stu_transfers.student_id` | `mod_students` | `students` | tidak |
| `stu_transfers.from_unit_id` | `core_institutions` | `core` | tidak |
| `stu_transfers.to_unit_id` | `core_institutions` | `core` | tidak |
| `stu_transfers.to_group_id` | `edu_study_groups` | `academic` | ya |
| `mod_invoices.student_id` (modul `invoicing`) | `mod_students` | `students` | masuk |
| `edu_study_group_memberships.student_id` (modul `academic`) | `mod_students` | `students` | masuk |
| `grd_scores.student_id` (modul `academic`) | `mod_students` | `students` | masuk |
| `rpt_cards.student_id` (modul `academic`) | `mod_students` | `students` | masuk |
| `lms_enrollments.student_id` (modul `elearning`) | `mod_students` | `students` | masuk |
| `cbt_student_attempts.student_id` (modul `cbt`) | `mod_students` | `students` | masuk |
| `bk_sessions.student_id` (modul `counseling`) | `mod_students` | `students` | masuk |
| `bk_cases.student_id` (modul `counseling`) | `mod_students` | `students` | masuk |
| `bk_interest_assessments.student_id` (modul `counseling`) | `mod_students` | `students` | masuk |
| `bk_home_visits.student_id` (modul `counseling`) | `mod_students` | `students` | masuk |
| `bk_parent_summons.student_id` (modul `counseling`) | `mod_students` | `students` | masuk |
| `saf_discipline_points.student_id` (modul `discipline`) | `mod_students` | `students` | masuk |
| `saf_warning_letters.student_id` (modul `discipline`) | `mod_students` | `students` | masuk |
| `saf_evote_voter_roll.student_id` (modul `evote`) | `mod_students` | `students` | masuk |
| `ind_pkl_placements.student_id` (modul `industry`) | `mod_students` | `students` | masuk |
| `lib_circulations.student_id` (modul `library`) | `mod_students` | `students` | masuk |
| `lib_ebook_read_logs.student_id` (modul `library`) | `mod_students` | `students` | masuk |
| `edu_dorm_placements.student_id` (modul `boarding`) | `mod_students` | `students` | masuk |
| `edu_tahfidz_logs.student_id` (modul `boarding`) | `mod_students` | `students` | masuk |
| `edu_leave_permits.student_id` (modul `boarding`) | `mod_students` | `students` | masuk |
| `edu_health_visits.student_id` (modul `boarding`) | `mod_students` | `students` | masuk |
| `ltr_requests.student_id` (modul `letters`) | `mod_students` | `students` | masuk |
| `rpt_cocurricular.student_id` (modul `academic`) | `mod_students` | `students` | masuk |
| `rpt_extracurricular_grades.student_id` (modul `academic`) | `mod_students` | `students` | masuk |
| `edu_promotion_items.student_id` (modul `academic`) | `mod_students` | `students` | masuk |
| `pst_halaqah_members.student_id` (modul `boarding`) | `mod_students` | `students` | masuk |
| `pst_tahfidz_exams.student_id` (modul `boarding`) | `mod_students` | `students` | masuk |
| `pst_kitab_progress.student_id` (modul `boarding`) | `mod_students` | `students` | masuk |
| `pst_prayer_attendance.student_id` (modul `boarding`) | `mod_students` | `students` | masuk |
| `pst_visits.student_id` (modul `boarding`) | `mod_students` | `students` | masuk |
| `bk_referrals.student_id` (modul `counseling`) | `mod_students` | `students` | masuk |
| `bk_anecdotal_notes.student_id` (modul `counseling`) | `mod_students` | `students` | masuk |
| `bk_behavior_contracts.student_id` (modul `counseling`) | `mod_students` | `students` | masuk |
| `bk_requests.student_id` (modul `counseling`) | `mod_students` | `students` | masuk |
| `lms_submissions.student_id` (modul `elearning`) | `mod_students` | `students` | masuk |
| `pt_krs_items.student_id` (modul `academic`) | `mod_students` | `students` | masuk |
| `pt_grades.student_id` (modul `academic`) | `mod_students` | `students` | masuk |
| `pt_student_semesters.student_id` (modul `academic`) | `mod_students` | `students` | masuk |
| `pt_academic_leaves.student_id` (modul `academic`) | `mod_students` | `students` | masuk |
| `pt_tracer_studies.student_id` (modul `academic`) | `mod_students` | `students` | masuk |
| `crs_enrollments.student_id` (modul `courses`) | `mod_students` | `students` | masuk |
| `crs_session_attendance.student_id` (modul `courses`) | `mod_students` | `students` | masuk |
| `crs_placements.student_id` (modul `courses`) | `mod_students` | `students` | masuk |
| `crs_ratings.student_id` (modul `courses`) | `mod_students` | `students` | masuk |
| `saf_extracurricular_members.student_id` (modul `student_affairs`) | `mod_students` | `students` | masuk |
| `pt_prior_courses.student_id` (modul `academic`) | `mod_students` | `students` | masuk |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ADVISEES_CHANGED` | — | Dosen PA sebagian mahasiswa baru saja diubah orang lain. Muat ulang daftarnya, lalu ulangi. | PATCH /students/advisors/{employee_id}/students |
| `ADVISEES_INVALID` | — | Kirim 1 sampai {MAX_CHANGES} mahasiswa, masing-masing satu kali. | PATCH /students/advisors/{employee_id}/students |
| `ADVISOR_INACTIVE` | — | Pegawai ini sudah tidak aktif, jadi tidak bisa menerima mahasiswa bimbingan baru. | PATCH /students/advisors/{employee_id}/students |
| `ADVISOR_NOT_FOUND` | — | Dosen tidak ditemukan pada ruang kerja ini. | GET /students/advisors/{employee_id}/students; PATCH /students/advisors/{employee_id}/students |
| `EFFECTIVE_ON_IN_FUTURE` | BR-STU-01 | Tanggal berlaku tidak boleh di masa depan. | POST /students/{id}/status |
| `EMPTY_UPDATE` | — | Tidak ada kolom yang dikirim untuk diubah. | PATCH /students/guardians/{id}; PATCH /students/transfers/{id}; PATCH /students/{id} |
| `ENROLLED_ON_IN_FUTURE` | BR-STU-01 | Tanggal terdaftar tidak boleh di masa depan. | PATCH /students/guardians/{id}; PATCH /students/transfers/{id}; PATCH /students/{id} |
| `GRADE_UNKNOWN` | — | Kelas '{name}' bukan tingkat kelas terdaftar; isi teks bebas ditolak. | PATCH /students/guardians/{id}; PATCH /students/transfers/{id}; PATCH /students/{id}; POST /students; POST /students/guardians; POST /students/transfers |
| `GUARDIAN_NOT_FOUND` | — | Data orang tua atau wali tidak ditemukan pada ruang kerja ini. | DELETE /students/guardians/{id}; DELETE /students/{id}/guardians; GET /students/advisors; POST /students/transfers/{id}/status |
| `INVALID_BIRTH_DATE` | — | Tanggal lahir harus YYYY-MM-DD. | PATCH /students/guardians/{id}; PATCH /students/transfers/{id}; PATCH /students/{id}; POST /students; POST /students/guardians; POST /students/import; POST /students/transfers; POST /students/{id}/guardians |
| `INVALID_EFFECTIVE_ON` | — | Tanggal berlaku harus YYYY-MM-DD. | POST /students/{id}/status |
| `INVALID_ENROLLED_ON` | — | Tanggal terdaftar harus YYYY-MM-DD. | PATCH /students/guardians/{id}; PATCH /students/transfers/{id}; PATCH /students/{id}; POST /students; POST /students/guardians; POST /students/import; POST /students/transfers; POST /students/{id}/guardians |
| `INVALID_ENTRY_YEAR` | BR-STU-01 | Tahun masuk harus lebih dari 0. | PATCH /students/guardians/{id}; PATCH /students/transfers/{id}; PATCH /students/{id} |
| `INVALID_GENDER` | BR-STU-01 | Jenis kelamin harus L atau P. | PATCH /students/guardians/{id}; PATCH /students/transfers/{id}; PATCH /students/{id}; POST /students; POST /students/guardians; POST /students/import; POST /students/transfers; POST /students/{id}/guardians |
| `INVALID_NIK` | BR-STU-01 | NIK harus 16 digit angka. | POST /students; POST /students/guardians; POST /students/import; POST /students/transfers; POST /students/{id}/guardians |
| `INVALID_STATUS_TRANSITION` | BR-STU-01 | Status {} tidak dapat diubah menjadi {target}. | POST /students/transfers/{id}/status; POST /students/{id}/status |
| `NAME_REQUIRED` | BR-STU-01 | Nama wajib diisi bila NIK belum terdaftar sebagai pengguna. | PATCH /students/guardians/{id}; PATCH /students/transfers/{id}; PATCH /students/{id}; POST /students; POST /students/guardians; POST /students/import; POST /students/transfers; POST /students/{id}/guardians |
| `NIK_ALREADY_USED` | — | NIK sudah terdaftar pada ruang kerja ini. | POST /students; POST /students/guardians; POST /students/transfers; POST /students/{id}/guardians |
| `NIK_IMMUTABLE` | BR-STU-01 | NIK tidak dapat diubah; koreksi identitas lewat data orang. | PATCH /students/guardians/{id}; PATCH /students/transfers/{id}; PATCH /students/{id} |
| `NOT_FOUND` | — | Pendaftaran PPDB tidak ditemukan. | DELETE /students/guardians/{id}; DELETE /students/{id}/guardians; GET /students/advisors/{employee_id}/students; GET /students/guardians/{id}; GET /students/transfers/{id}/letter; GET /students/{id}; PATCH /students/advisors/{employee_id}/students; PATCH /students/guardians/{id}; PATCH /students/transfers/{id}; PATCH /students/{id}; POST /students/transfers/{id}/status; POST /students/{id}/status |
| `REASON_REQUIRED` | BR-STU-01 | Mutasi keluar atau keluar wajib menyertakan alasan. | POST /students/{id}/status |
| `STUDENT_NOT_FOUND` | — | Peserta didik tidak ditemukan. | DELETE /students/guardians/{id}; DELETE /students/{id}/guardians; GET /students/advisors; GET /students/guardians/{id}; GET /students/{id}; PATCH /students/guardians/{id}; PATCH /students/transfers/{id}; PATCH /students/{id}; POST /students/{id}/status |
| `STUDENT_REFERENCE_UNKNOWN` | — | Data rujukan tidak ditemukan pada ruang kerja ini. | PATCH /students/guardians/{id}; PATCH /students/transfers/{id}; PATCH /students/{id}; POST /students; POST /students/guardians; POST /students/transfers |
| `TRANSFER_LETTER_NOT_FOUND` | — | Surat pindah hanya diterbitkan untuk siswa yang pindah dari lembaga ini. | GET /students/transfers/{id}/letter |

### A.8 Konfigurasi UI web generik

Judul: **Data Siswa** — layar `/students/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `siswa` | Peserta didik | `mod_students` | ya |
| `wali` | Orang tua & wali | `core_guardianships` | ya |
| `dosen-pa` | Dosen PA | `mod_students` | ya |
| `pindah-lembaga` | Pindah lembaga & mutasi | `stu_transfers` | ya |
| `mutasi` | Riwayat mutasi | `stu_transfers` | ya |
| `alumni` | Alumni & lulusan | `mod_students` | ya |
| `ppdb-gelombang` | Gelombang SPMB | `ppdb_waves` | ya |
| `ppdb-pendaftar` | Pendaftar SPMB | `ppdb_applications` | ya |

<!-- AUTO:END -->
