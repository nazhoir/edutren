# Alur Penambahan dan Penugasan GTK (Guru, Dosen, Ustadz, Instruktur, dan Tenaga Kependidikan)

Dokumen ini adalah rujukan kebutuhan pemilik untuk penambahan sumber daya manusia pendidik dan tenaga kependidikan
(GTK) di Edutren. Berlaku untuk dua bentuk ruang kerja K-67: **Yayasan** dengan lembaga `MANAGED` (lembaga di bawah
Yayasan), dan **Lembaga mandiri** (`STANDALONE`). Mode "Afiliasi" tidak ada lagi (K-67).

Tanda status:
- **[AKTUAL]** terverifikasi di kode (nama tabel, kolom, route, dan layar ada di repositori).
- **[BELUM]** belum diverifikasi ujung-ke-ujung; rujukan ke tugas penutup di §7.

> Status implementasi (K-66, DITERAPKAN, F4.06): form bertahap `/employees/new`, API di bawah `/api/v1/employees`,
> registri SK `hr_sk_documents`, penugasan `hr_position_assignments`, unit kerja `core_org_units`, dan portal pegawai.

---

## 1. Identitas Tunggal Berdasarkan NIK

Setiap orang disimpan sebagai satu profil induk (`core_persons`) yang dikunci NIK [AKTUAL: `lookup-nik` di
`org/mod.rs`, `persons/lookup-nik`]:

- Admin memasukkan NIK. Jika belum ada, admin mengisi biodata satu kali.
- Jika NIK sudah ada di ruang kerja yang sama, admin menarik profil itu dan menambahkan penugasan baru tanpa mengetik
  ulang biodata atau riwayat pendidikan.

---

## 2. Data Input

### A. Informasi pribadi
Nama lengkap, NIK 16 digit (wajib, divalidasi), tempat dan tanggal lahir, jenis kelamin, email (dipakai untuk undangan
akun), nomor HP/WhatsApp. [AKTUAL: `birth_*`, `gender`, `phone`, `email` pada `POST /employees`]

**Celah:** agama dan golongan darah tidak disimpan (tidak ada kolomnya di modul). Lihat §7.

### B. Tempat tinggal
Provinsi, kabupaten/kota, kecamatan, desa/kelurahan, RT/RW, alamat lengkap, kode pos, dan status tempat tinggal.
**[BELUM]** — alamat juga tidak tersimpan pada modul pegawai; §7.

### C. Keluarga dan status perkawinan
Nama ibu kandung (wajib untuk pelaporan Dapodik/EMIS/PDDIKTI), nama ayah, status perkawinan, nama pasangan (wajib bila
kawin), jumlah anak. [AKTUAL: `marital_status`, `spouse_name` pada `POST /employees`. Nama ibu, ayah, dan jumlah anak
**[BELUM]** diverifikasi di kolom modul.]

### D. Riwayat pendidikan
Minimal dua jenjang: jenjang dasar (SD/MI) dan satu pendidikan terakhir. Setiap jenjang berisi institusi, jurusan
atau program studi, tahun masuk (wajib untuk D1 sampai S3), tahun lulus, nomor ijazah (wajib untuk SLTA ke atas), dan
berkas scan ijazah (wajib untuk SD/MI dan SLTA ke atas). [AKTUAL: `educations[]` dengan `level`, `year_in`,
`year_out`, `diploma_number`, `diploma_key`; aturan minimal dua riwayat dan NIK 16 digit di `issue_employee`.]

### E. Klasifikasi kepegawaian: lima atribut terpisah [AKTUAL]
Klasifikasi tidak disimpan dalam satu kolom:

| Atribut | Kolom | Nilai |
|---|---|---|
| Jenis pegawai | `employee_class` | `YAYASAN`, `SATUAN_PENDIDIKAN`, `PERGURUAN_TINGGI`, `LAINNYA` |
| Kategori tenaga kerja | `workforce_category` | `PENDIDIK`, `TENAGA_KEPENDIDIKAN` |
| Peran fungsional | `functional_role` | teks terkontrol, mis. `GURU_KELAS`, `KEPALA_SEKOLAH`, `PUSTAKAWAN` |
| Status kepegawaian | `employment_status` | `GTY`, `PTY`, `GTT`, `PTT`, `DPK`, `DIPERKERJAKAN`, `PNS`, `PPPK`, `HONORER`, `KONTRAK`, `MAGANG`, `LAINNYA` |
| Status hidup | `status` | `PENDING_SK`, `ACTIVE`, `INACTIVE`, `LEAVE`, `SUSPENDED`, `RETIRED`, `TERMINATED`, `DECEASED` |

Kolom `gtk_type` (GURU/TENDIK) tetap wajib pada pendataan baru karena dipakai modul lain (warisan). Tempat tugas induk
memakai `satminkal_type`, `satminkal_id`, dan `satminkal_name`. Penugasan lintas unit dicatat sebagai baris
`hr_position_assignments` dengan `unit_type`, `unit_id`, dan `unit_label`.

---

## 3. Penugasan dan Tugas Utama

### A. Penugasan [AKTUAL]
Penugasan di `hr_position_assignments` dengan `assignment_kind` (`UTAMA`, `TAMBAHAN`, `RANGKAP`, `SEMENTARA`), unit
tujuan, tanggal keputusan, TMT, dan snapshot `workforce_category` dan `employment_status`. Siklusnya `PLANNED → ACTIVE
→ ENDED`. Route: `POST` dan `PATCH /employees/{id}/assignments`.

Fungsi atau jabatan utama disesuaikan dengan kategori:
- **Pendidik**: guru, calon guru, ustadz/pengajar diniyah, muhaffizh, instruktur atau tutor kursus, dosen atau pengajar
  ma'had aly.
- **Tenaga kependidikan**: staf administrasi, musyrif, manajemen, layanan teknis.

### B. Registri SK [AKTUAL]
Satu registri `hr_sk_documents`, dengan:
- `purpose`: `APPOINTMENT`, `TERMINATION`, `PROMOTION` (keputusan kepegawaian), serta `ASSIGNMENT`, `TRANSFER`,
  `OTHER` (penugasan operasional).
- `decree_kind`: `SK_YAYASAN`, `SK_LEMBAGA`, `SK_PNS`, `SK_KEMENAG`, `SK_DINAS`, `SK_PT`, `LAINNYA`.
- `issuer_type` (`FOUNDATION`, `INSTITUTION`, `EXTERNAL`) dan `issuer_name`. Penerbit eksternal wajib menyebut nama.
- Nomor, tanggal SK, TMT, tanggal berakhir (opsional), dan judul.
- Berkas: unggahan data URL dengan batas ukuran, atau tautan ke dokumen sistem. [BELUM] penyimpanan berkas terpusat
  (lihat `infrastructure.md`, F1.06).
- Status `DRAFT → ISSUED → REVOKED` atau `SUPERSEDED`. SK yang sudah terbit tidak diubah; koreksi dilakukan dengan
  SK pengganti (`supersedes_id`).
- Persetujuan per tujuan: `APPOINTMENT`, `TERMINATION`, dan `PROMOTION` pada lembaga `MANAGED` melewati tahap
  `SK_REVIEW`; `ASSIGNMENT`, `TRANSFER`, dan `OTHER` diterbitkan langsung oleh pemegang `HR_WRITE`.
- Penerbitan sistem belum menandatangani dokumen di modul `sign`. [BELUM] (F4.08).

### C. Tugas utama [AKTUAL sebagian]
- Tempat tugas: Yayasan, atau salah satu lembaga di bawahnya.
- Jenis aktivitas mengikuti kategori: pembelajaran (untuk pendidik) atau kependidikan (untuk tenaga kependidikan).
- Contoh tugas kependidikan: kepala lembaga, kepala tata usaha, bendahara, musyrif, petugas UKS, pustakawan, laboran,
  teknisi, kasir koperasi, kebersihan, pengemudi, satpam, dan lainnya (kolom teks bebas).
- Contoh tugas pembelajaran sesuai jenis lembaga: guru mapel, guru kelas, guru BK; ustadz pengampu kitab; instruktur
  program; dosen pengampu mata kuliah dan dosen pembimbing akademik. Daftar lengkap belum diverifikasi terhadap seed.
- Data SK tugas utama (bila terpisah dari SK pengangkatan): nomor, tanggal, jenis, dan berkas.

---

## 4. Alur Menurut Peran dan Mode

### Skenario 1: Admin Yayasan
1. Mengisi biodata, keluarga, riwayat pendidikan (atau menarik profil NIK yang sudah ada).
2. Mengisi penugasan (tempat tugas di Yayasan atau salah satu lembaga) dan tugas utama, serta mengunggah SK.
3. Setelah disimpan, penugasan langsung berstatus aktif pada unit tujuan. [AKTUAL untuk penugasan oleh `HR_WRITE`;
   aturan tahap persetujuan per tujuan di §3B.]

### Skenario 2: Admin Lembaga pada lembaga `MANAGED`
1. Mengisi biodata dan riwayat pendidikan, lalu fungsi dan tugas yang diajukan kepada Yayasan.
2. Pegawai dicatat dengan status `PENDING_SK`. [AKTUAL: `PENDING_SK` pada kode]
3. SK `APPOINTMENT` diajukan lewat `SK_REVIEW`. SK penugasan (`ASSIGNMENT`, `TRANSFER`, `OTHER`) terbit langsung.
4. Admin Yayasan memeriksa berkas, termasuk scan ijazah wajib (SD/MI dan SLTA ke atas), lalu menerbitkan SK. Status
   menjadi aktif. [BELUM] notifikasi ke Admin Yayasan saat pengajuan.

### Skenario 3: Admin Lembaga `STANDALONE`
1. Lembaga berdiri sendiri tanpa Yayasan. Admin lembaga mengisi biodata dan penugasan, dan mencatat SK kepala lembaga
   langsung.
2. Penugasan aktif setelah disimpan.

---

## 5. Keterkaitan dengan Modul Lain

- **Recruitment**: konversi pelamar yang diterima menjadi draf pegawai. [BELUM] belum ada aksi "Jadikan GTK" di
  `apps/web/src/lib/app/actions.ts`; uji TC-HR-01 belum diotomasi (F4.06).
- **Approvals**: persetujuan berjenjang untuk pengajuan Skenario 2 melalui modul `approvals` (K-66 dan F4.08).
- **Sign**: draf SK dapat ditandatangani elektronik dengan segel dan QR. [BELUM] (F4.08).
- **Time Off, Appraisals, Payroll**: modul ini mengambil data pegawai dari `employees`. Keterkaitan ini dibatasi oleh
  FK lintas modul (`time_off` → `employees`) yang sedang dipindah ke referensi lunak (F3.01).

---

## 6. Pemetaan ke Implementasi

| Langkah | Layar | API |
|---|---|---|
| Cek NIK | `/employees/new` | `GET /persons/lookup-nik?nik=`, `GET /employees?q=` |
| Biodata dan keluarga | `/employees/new` | `POST /employees` |
| Lima atribut klasifikasi | `/employees/new` | kolom di §2E |
| Penempatan | `/employees/new` | `satminkal_*`; unit dari `GET /org-units` |
| Riwayat pendidikan | `/employees/new` | `educations[]` |
| Penugasan | tab **Penugasan** di `/employees/[id]` | `POST` dan `PATCH /employees/{id}/assignments` |
| SK | tab **SK** di `/employees/[id]` | `POST` dan `PATCH /employees/{id}/sk`, `/sk/{sk_id}/issue`, `/revoke`, `/supersede`, `/file` |
| Ubah status dan riwayat | tombol **Ubah status** | `POST /employees/{id}/status`, `GET /employees/{id}/history` |
| Impor massal | `/modules/employees/employees/import` | `POST /employees/import?dry_run=` |
| Laporan | ringkasan daftar | `GET /employees/summary`, `/reports/expiring-sk`, `/reports/unverified`, `/export` |

**Batas jabatan.** Master jabatan (`hr_positions`) hanya memuat jabatan struktural, fungsional, dan tugas tambahan.
Wali kelas atau musyrif dicatat di penempatan rombel (`edu_study_groups.homeroom_employee_id`). Jabatan mengajar dicatat
di `edu_teaching_assignments`, dan penjadwalan mapel di `edu_schedules`. Keduanya tidak masuk `hr_positions`.

---

## 7. Celah dan Tugas Penutup

| Celah | Tugas |
|---|---|
| Alamat, agama, dan golongan darah belum disimpan | F4.06 |
| Nama ibu, nama ayah, dan jumlah anak belum diverifikasi di kolom modul | F4.06 |
| Konversi dari Recruitment belum ditemukan di UI | F4.06 |
| Notifikasi ke Admin Yayasan belum diverifikasi | F4.12 |
| Penandatanganan SK lewat `sign` belum terhubung | F4.08 |
| Portal pegawai baru berupa API | F5.03 |
| Laporan belum dipecah per hierarki unit | F4.10 |
| Berkas SK belum disimpan di penyimpanan terpusat | F1.06 |
