# Alur Penambahan dan Penugasan GTK (Guru, Dosen, Ustadz, Instruktur, & Tenaga Kependidikan)

Dokumen ini menjadi acuan standar proses penambahan sumber daya manusia pendidik dan tenaga kependidikan (selanjutnya disebut GTK) pada platform Edutren, baik untuk skenario Yayasan Terkelola, Yayasan Mode Afiliasi, maupun Lembaga Mandiri.

---

## 1. Prinsip Identitas Tunggal Berbasis NIK

Setiap individu GTK disimpan sebagai satu **Profil Induk (`Person`)** berbasis Nomor Induk Kependudukan (NIK):
- Saat Admin Yayasan atau Admin Lembaga memasukkan NIK, sistem memeriksa apakah NIK tersebut sudah tercatat di ruang kerja Yayasan/Lembaga terkait.
- Jika NIK belum terdaftar, admin mengisi formulir biodata lengkap satu kali.
- Jika NIK sudah terdaftar pada unit lain di bawah Yayasan yang sama (contoh: Guru mengajar di SMP dan ditugaskan juga di SMA atau Pondok Pesantren), admin cukup menarik profil induk yang sudah ada dan langsung menambahkan **Penugasan Baru** tanpa mengetik ulang biodata maupun riwayat pendidikan.

---

## 2. Struktur Data Input GTK

### A. Informasi Pribadi
- Nama Lengkap (Wajib)
- NIK 16 Digit (Wajib, tervalidasi format & keunikan)
- Tempat Lahir (Wajib)
- Tanggal Lahir (Wajib)
- Jenis Kelamin (Wajib: Laki-laki / Perempuan)
- Agama
- Golongan Darah
- Email (digunakan juga untuk undangan akun login Single Account)
- Nomor HP / WhatsApp Aktif

### B. Informasi Tempat Tinggal
- Provinsi
- Kabupaten / Kota
- Kecamatan
- Desa / Kelurahan
- RT & RW
- Alamat Lengkap
- Kode Pos
- Status Tempat Tinggal (Opsi: Milik Sendiri, Rumah Orang Tua, Rumah Saudara, Rumah Dinas/Asrama, Kontrak, Kos, Lainnya)

### C. Informasi Keluarga & Status Perkawinan
- Nama Ibu Kandung (Wajib untuk sinkronisasi regulasi Dapodik/EMIS/PDDIKTI)
- Nama Ayah Kandung
- Status Perkawinan (Opsi: Kawin, Belum Kawin, Duda/Janda)
- Nama Pasangan (Muncul & wajib diisi jika memilih Kawin)
- Jumlah Anak

### D. Riwayat Pendidikan
Minimal wajib menginput **2 jenjang pendidikan**: jenjang dasar (**SD/MI**) dan minimal satu **pendidikan terakhir**.
- Jenjang Pendidikan (Opsi: SD/MI, SMP/MTs, SMA/MA/SMK, D1, D2, D3, D4/S1, S2, S3, Pendidikan Pesantren/Ma'had)
- Nama Institusi Pendidikan & Jurusan/Program Studi
- Tahun Masuk (Hanya wajib untuk tingkat perkuliahan D1 s/d S3)
- Tahun Lulus (Wajib untuk semua jenjang)
- Nomor Ijazah (Wajib untuk jenjang SLTA/Sederajat ke atas)
- Upload File Scan Ijazah (Wajib untuk jenjang SD/MI dan jenjang SLTA ke atas)

---

## 3. Data Penugasan & Tugas Utama

Bagian penugasan menyesuaikan dengan **Rumpun Lembaga** (Formal, Kepesantrenan/Diniyah, Non-Formal/Kursus, Perguruan Tinggi/Ma'had Aly) serta peran penginput.

### A. Detail Penugasan Kepegawaian
- Tanggal Efektif Mulai Bertugas (TMT)
- Fungsi / Jabatan Utama:
  - **Pendidik**: Guru, Calon Guru, Ustadz/Pengajar Diniyah, Muhaffizh (Pembimbing Tahfidz), Instruktur/Tutor Kursus, Dosen/ Pengajar Ma'had Aly
  - **Tenaga Kependidikan (Tendik)**: Staf Administrasi, Pengurus Asrama/Musyrif, Manajemen, Layanan Teknis
- Status Kepegawaian / Penugasan:
  - Guru / Dosen / Pegawai Tetap Yayasan (GTY/PTY)
  - Guru / Dosen / Pegawai Tetap Lembaga (khusus Lembaga Mandiri)
  - Guru / Pegawai Tidak Tetap (GTT/PTT / Honorer / Dosen Luar Biasa)
  - Guru / Pegawai Diperbantukan (DPK)
  - Guru / Pegawai Dipekerjakan
- Data Surat Keputusan (SK) Penugasan:
  - Nomor SK
  - Tanggal SK
  - Jenis SK (Opsi: SK Yayasan, SK Kepala Lembaga, SK PNS/ASN, SK Kemenag/Dinas, Lainnya)
  - Upload File Scan SK (PDF/Gambar)

### B. Detail Tugas Utama
- Tempat Tugas: **Yayasan** atau **Lembaga** (jika memilih Lembaga pada akun Yayasan, muncul daftar unit lembaga di bawah naungan Yayasan)
- Jenis Aktivitas (kondisional sesuai Fungsi/Jabatan):
  - **Pembelajaran / Pengajaran** (muncul hanya ketika Fungsi/Jabatan termasuk kategori Pendidik)
  - **Kependidikan / Manajerial & Dukungan** (muncul hanya ketika Fungsi/Jabatan termasuk kategori Tenaga Kependidikan)
- Rincian Jenis Tugas:
  - **Khusus Kependidikan**:
    - Kepala Lembaga Pendidikan (Kepala Sekolah / Mudir / Pimpinan Pondok / Rektor / Ketua STAI / Direktur LKP)
    - Kepala Tata Usaha (Yayasan / Lembaga)
    - Bendahara (Yayasan / Lembaga)
    - Musyrif / Pembina Asrama (khusus rumpun Pesantren)
    - Petugas Poskestren / UKS
    - Pustakawan
    - Laboran
    - Teknisi Workshop / Bengkel / IT
    - Kasir Koperasi / Kantin
    - Petugas Kebersihan
    - Pengemudi
    - Penjaga Sekolah / Kompleks
    - Tenaga Keamanan (Satpam)
    - Lainnya (muncul kolom teks agar admin dapat mengisi nama tugas secara manual)
  - **Khusus Pembelajaran / Pengajaran (menyesuaikan preset jenis lembaga)**:
    - *Sekolah Formal*: Guru Mapel, Guru Kelas, Guru BK, Guru Inklusi, Guru Pendamping, Guru BK-TIK
    - *Pesantren & Diniyah*: Ustadz Pengampu Kitab/Madin, Muhaffizh/Pengampu Halaqah Tahfidz, Pembimbing Bahasa (Arab/Inggris)
    - *Kursus & Non-Formal*: Instruktur Program, Tutor Paket Kesetaraan (PKBM), Asesor Kompetensi
    - *Perguruan Tinggi & Ma'had Aly*: Dosen Pengampu Mata Kuliah, Dosen Pembimbing Akademik (PA), Dosen Pembimbing Tugas Akhir/Risalah
- Data SK Tugas Utama (jika terpisah dari SK pengangkatan):
  - Nomor SK Tugas, Tanggal SK, Jenis SK (SK Yayasan, SK Kepala Lembaga, SK PNS, dll.), dan Upload File SK.

---

## 4. Variasi Alur Berdasarkan Peran & Mode Lembaga

```mermaid
flowchart TD
    Start(["Mulai Tambah GTK"]) --> CekNIK{"Cek NIK di Profil Induk"}
    CekNIK -- "Belum Ada" --> InputBiodata["Input Biodata, Keluarga, & Riwayat Pendidikan"]
    CekNIK -- "Sudah Ada" --> TarikProfil["Gunakan Profil Induk yang Tersedia"]
    
    InputBiodata --> CekKonteks{"Siapa yang Menginput & Mode Lembaga?"}
    TarikProfil --> CekKonteks

    CekKonteks -- "Admin Yayasan" --> YayasanSK["Input Penugasan, Tugas Utama, & Upload SK"]
    YayasanSK --> Aktif(["Status GTK: Aktif & Undangan Akun Terkirim"])

    CekKonteks -- "Admin Lembaga (Mode Terkelola Yayasan)" --> Ajukan["Input Usulan Fungsi, Jabatan, & Tugas Utama"]
    Ajukan --> StatusPending["Status: Menunggu Persetujuan Yayasan"]
    StatusPending --> ReviewYayasan{"Review Admin Yayasan"}
    ReviewYayasan -- "Disetujui" --> TerbitSK["Admin Yayasan Input Nomor/Tanggal/File SK"]
    TerbitSK --> Aktif
    ReviewYayasan -- "Revisi / Ditolak" --> Perbaikan["Kembali ke Admin Lembaga dengan Catatan"]
    Perbaikan --> Ajukan

    CekKonteks -- "Admin Lembaga (Mandiri / Mode Afiliasi)" --> MandiriSK["Admin Lembaga Input Penugasan & SK Lembaga Langsung"]
    MandiriSK --> Aktif
```

### Skenario 1: Input Langsung oleh Admin Yayasan
1. Admin Yayasan mengisi Informasi Pribadi, Tempat Tinggal, Keluarga, Status Perkawinan, dan Riwayat Pendidikan (atau memilih dari NIK yang sudah ada).
2. Admin Yayasan langsung mengisi **Penugasan**, memilih **Tempat Tugas** (di tingkat Yayasan atau salah satu Lembaga naungan), mengisi **Tugas Utama**, serta mengunggah **SK Penugasan & SK Tugas**.
3. Begitu disimpan, penugasan GTK langsung berstatus **Aktif** pada unit tujuan tanpa tahapan antrean persetujuan.

### Skenario 2: Input oleh Admin Lembaga (Terhubung ke Yayasan - Mode Terkelola)
1. Admin Lembaga mengisi Informasi Pribadi, Tempat Tinggal, Keluarga, Status Perkawinan, dan Riwayat Pendidikan.
2. Pada bagian kepegawaian, Admin Lembaga mengisi **Fungsi/Jabatan dan Tugas yang Diajukan kepada Yayasan** (tanpa mengisi Nomor SK Yayasan).
3. Data tersimpan dengan status `PENDING_APPROVAL` dan mengirim notifikasi ke ruang kerja Admin Yayasan.
4. Admin Yayasan memeriksa kelengkapan berkas (termasuk scan ijazah wajib SD & SLTA+). Jika disetujui, Admin Yayasan melengkapi Tanggal Efektif, Nomor SK, Tanggal SK, Jenis SK, serta mengunggah file SK.
5. Status berubah menjadi **Aktif**, dan GTK resmi tercatat di Lembaga pengusul maupun direktori induk Yayasan.

### Skenario 3: Input oleh Admin Lembaga Mandiri atau Mode Afiliasi
1. Berlaku untuk Lembaga yang berdiri sendiri tanpa Yayasan, atau Lembaga yang terhubung ke Yayasan dalam **Mode Afiliasi (Penghubung Saja)** di mana kebijakan kepegawaian didelegasikan penuh ke Lembaga.
2. Admin Lembaga mengisi biodata lengkap, rincian Penugasan, Tugas Utama, serta langsung menginput SK Kepala Lembaga.
3. Penugasan GTK langsung berstatus **Aktif** setelah disimpan oleh Admin Lembaga.

---

## 5. Integrasi dengan Ekosistem Modul HR & Governance (Ala Odoo)

Alur penambahan GTK ini terpusat pada modul **Employees**, dan secara opsional terhubung langsung apabila Yayasan/Lembaga mengaktifkan modul pendamping berikut:
- **Recruitment:** Kandidat pelamar yang dinyatakan *Diterima (Hired)* pada pipeline rekrutmen dapat dikonversi dalam 1 klik menjadi draf profil **Employees (GTK)** tanpa mengetik ulang biodata dan CV/ijazah yang sudah diunggah pelamar.
- **Approvals:** Alur pengajuan jabatan/tugas dari Admin Lembaga ke Admin Yayasan (Skenario 2) dikelola melalui mesin persetujuan **Approvals** yang fleksibel (mendukung persetujuan berjenjang, misal Kepala Lembaga -> Kabid SDM Yayasan -> Ketua Yayasan).
- **Sign:** Dokumen SK Yayasan atau Kontrak Kerja GTK tidak harus dicetak fisik terlebih dahulu; apabila modul **Sign** aktif, draf SK dapat langsung dikirim untuk ditandatangani secara elektronik oleh Ketua Yayasan dan GTK terkait lengkap dengan hash keaslian dan QR Code.
- **Time Off, Appraisals, & Payroll:** Begitu status GTK **Aktif**, profil otomatis siap menerima alokasi kuota cuti (**Time Off**), jadwal evaluasi kinerja/supervisi (**Appraisals**), serta struktur gaji dan tarif mengajar (**Payroll**).
