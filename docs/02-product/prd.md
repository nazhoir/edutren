# Product Requirements Document (PRD) - Edutren

**Nama Produk:** Edutren  
**Arsitektur Produk:** Modular ERP & Education Management Suite (Pilih Modul Sesuai Kebutuhan, ala Odoo)  
**Platform Antarmuka:** Desktop Web Browser (SvelteKit 5) & Aplikasi Mobile Native Android/iOS (React Native / Expo)  
**Mesin Backend:** Rust (`Axum` + `SQLx` + `Utoipa OpenAPI`)  

---

## 1. Ringkasan Produk

Edutren menyatukan **ERP Modular bergaya Odoo** dengan **Sistem Manajemen Pendidikan & Kepesantrenan** dalam satu platform. Baik **Yayasan** (menaungi banyak lembaga) maupun **Lembaga Mandiri** (berdiri sendiri tanpa yayasan) bebas mengaktifkan hanya modul yang mereka butuhkan dari layar **Apps (Katalog Modul)**. Setiap modul yang diaktifkan langsung terintegrasi di atas satu database terpadu tanpa sinkronisasi manual.

---

## 2. Arsitektur Pengalaman Modular (Ala Odoo)

### 2.1 *App Home Grid* & Katalog Modul (*Apps Manager*)
- Setelah login, pengguna disambut layar beranda ikon aplikasi (*App Switcher*) yang hanya menampilkan modul yang aktif pada konteks Yayasan/Lembaga terpilih dan diizinkan bagi perannya.
- Admin Yayasan atau Admin Lembaga memiliki akses ke menu **Apps** untuk memasang (*Install*) atau menonaktifkan modul kapan saja, lengkap dengan keterangan modul prasyarat (*Dependencies*).
- Tersedia **Single Account + Context Switcher** di pojok kanan atas untuk berpindah ruang kerja (misal dari Pengurus Yayasan -> Dosen Kampus -> Wali Santri) dalam 1 klik.

### 2.2 Bundel Rekomendasi Awal Berdasarkan 4 Rumpun Lembaga

Meskipun admin bebas memasang kombinasi modul apa pun, sistem menawarkan bundel awal saat ruang kerja baru dibuat:

| Rumpun Lembaga | Istilah Utama | Rekomendasi Modul Awal (*Starter Bundle*) | Modul Ekspansi Populer |
| :--- | :--- | :--- | :--- |
| **1. Pendidikan Formal** (TK-SMA/SMK) | Siswa, Guru, Rombel | `Students`, `Employees`, `Attendance`, `Academic`, `Invoicing` | `Accounting`, `Payroll`, `Time Off`, `Website`, `E-Learning`, `POS`, `Inventory` |
| **2. Kepesantrenan & Diniyah** (Pondok, Madin, TPQ) | Santri, Ustadz/Musyrif, Kamar/Halaqah | `Students`, `Employees`, `Boarding & Pesantren`, `Attendance`, `Invoicing`, `POS` | `Inventory` (Dapur & Koperasi), `Accounting`, `Approvals`, `Sign`, `Website`, `Blog` |
| **3. Non-Formal Umum** (Kursus/LKP, Bimbel, PKBM) | Peserta, Instruktur, *Batch* | `Website`, `Students`, `E-Learning`, `Academic` (*Batch* & Sertifikat), `Invoicing` | `Blog`, `Recruitment`, `Payroll`, `Expenses`, `Accounting` |
| **4. Perguruan Tinggi & Ma'had Aly** | Mahasiswa, Dosen, Prodi/SKS | `Students`, `Employees`, `Academic` (KRS/KHS), `Invoicing`, `Website` | `E-Learning`, `Accounting`, `Research/Blog`, `Approvals`, `Sign`, `Appraisals`, `Payroll` |

---

## 3. Spesifikasi Katalog Modul Edutren (25 Modul Terpadu)

### A. Keuangan (*Finance*)
1. **Accounting (`accounting`):** Buku besar *double-entry* (**ISAK 35** & **SAK EP**), rekonsiliasi bank, penyusunan **RAPBS / RKAS** per sumber dana, serta pelaporan **SPJ BOS / BOP** (pemetaan kode komponen juknis BOS, BKU, Buku Pembantu Kas/Bank/Pajak, bundel kuitansi/nota via `Sign`, dan ekspor format bantu **ARKAS** & **ERKAM**).
2. **Invoicing (`invoicing`):** Tagihan SPP/Syahriah/UKT/Kursus, faktur berulang, diskon/beasiswa, Payment Gateway (VA/QRIS), dan **Single Invoice** lintas unit Yayasan.
3. **Expenses (`expenses`):** Klaim pengeluaran operasional & *reimbursement* pegawai/GTK dengan foto struk, persetujuan, dan pencairan ke kas/gaji.

### B. Ritel, Logistik, & Aset (*Sales, Supply Chain, & Facilities*)
4. **Point of Sale / POS (`pos`):** Kasir layar sentuh Kantin, Koperasi, & Toko Kitab/Seragam (Tunai, QRIS, Kartu RFID Dompet Santri/Pegawai + limit harian + offline queue).
5. **Inventory (`inventory`):** Stok barang habis pakai & dagangan multi-gudang (Koperasi, Dapur Asrama, ATK), transfer gudang, stok opname barcode, dan potong stok otomatis dari `POS`.
6. **Aset & Pemeliharaan (`assets`):** Inventaris aset tetap & sarpras ber-**QR Label** (terhubung penyusutan ke `Accounting`), **Tiket Kerusakan / Pemeliharaan (*Helpdesk*)** dengan foto kerusakan & penugasan teknisi, serta **Peminjaman Aset & Ruang** (proyektor, lab, aula, kendaraan) anti-bentrok jadwal.

### C. Sumber Daya Manusia (*Human Resources / GTK*)
6. **Employees (`employees`):**
   - Pusat informasi seluruh pegawai dan GTK berbasis Profil Induk NIK, riwayat keluarga, validasi pendidikan & ijazah (sesuai [01-Alur Tambah GTK.md](../00%20REFERENCE/01-Alur%20Tambah%20GTK.md)), kontrak kerja, arsip SK, dan penugasan lintas unit.
7. **Recruitment (`recruitment`):**
   - Papan *Kanban* pipeline rekrutmen (Lamaran Masuk -> Seleksi Berkas -> Tes/Microteaching -> Wawancara Yayasan -> Penawaran Kerja -> *Hired*), penjadwalan wawancara, dan konversi langsung kandidat terpilih ke `Employees`.
8. **Time Off (`time_off`):**
   - Alokasi kuota cuti tahunan (PTO), izin sakit, cuti melahirkan, dan tugas luar; kalender ketidakhadiran tim agar jadwal mengajar dapat dicarikan guru pengganti; terhubung otomatis ke `Attendance` & `Payroll`.
9. **Payroll (`payroll`):**
   - Aturan struktur gaji per golongan/jabatan, penarikan otomatis jam mengajar valid dari `Attendance`, tunjangan, potongan kasbon/koperasi, perhitungan biaya pemberi kerja (*employer costs*: BPJS Kesehatan/Ketenagakerjaan & PPh 21), penerbitan slip gaji PDF, dan posting jurnal ke `Accounting`.
10. **Appraisals (`appraisals`):**
    - Siklus penilaian kinerja berkala pegawai & supervisi akademik Guru/Dosen/Ustadz, formulir evaluasi kustom (penilaian mandiri, rekan sejawat, atasan/Kepala Lembaga), dan rencana pengembangan kompetensi.

### D. Tata Kelola, Persuratan, & Tanda Tangan Digital (*Governance*)
12. **Approvals (`approvals`):** Mesin permohonan persetujuan dinamis (SK GTK Yayasan, pengadaan, RAPBS/RAB, izin kegiatan, peminjaman aset, pengesahan Modul Ajar).
13. **Sign (`sign`):** Pembuatan surat resmi & surat perizinan dari templat variabel (SK, Surat Tugas, Surat Keterangan Aktif, Surat Izin Kegiatan/Keluar) dengan penomoran otomatis, pengiriman permohonan tanda tangan elektronik PDF bersegel SHA-256, dan QR verifikasi.

### E. Web Publik, Konten, & Pembelajaran Daring (*Website & Learning*)
13. **Website (`website`):**
    - Pembuat halaman web profil Yayasan dan masing-masing Lembaga berbasis blok komponen siap pakai, mendukung domain sendiri (*custom domain*), halaman kontak, serta menyematkan halaman PPDB/PMB dan lowongan kerja `Recruitment` secara langsung.
14. **Blog (`blog`):**
    - Penerbitan berita kegiatan sekolah/pondok, buletin yayasan, dan artikel keilmuan/kajian dengan pengelompokan kategori, tag, penulis, jadwal terbit, dan pengaturan meta SEO/OpenGraph.
16. **LMS / E-Learning (`elearning`):** Ruang kelas harian per Rombel/Mapel (pengumuman kelas, distribusi materi terhubung ke **Modul Ajar**, pengumpulan tugas + rubrik) sekaligus kursus daring mandiri, kuis remedial otomatis, dan E-Sertifikat.
17. **CBT (`cbt`):** Sistem ujian berbasis komputer dari Bank Soal lintas unit Yayasan (PG, PG Kompleks, Menjodohkan, Isian, Esai, Audio/Gambar), token pengawas, pengamanan anti-curang (deteksi pindah tab/fullscreen, *Safe Exam Browser*, kunci layar Mobile App), **Mode CBT Lokal LAN Offline-First**, hingga **Berita Acara Ujian** digital (`Sign`) & analisis butir soal.
18. **e-Perpus (`library`):** Katalog buku fisik (ISBN, klasifikasi DDC, barcode eksemplar), sirkulasi peminjaman/pengembalian/denda otomatis (terhubung ke syarat bebas pustaka rapor & `Invoicing`), dan **E-Book Reader** (PDF/EPUB baca langsung di Web & Mobile).

### F. Pendidikan, Kesiswaan, Industri, BK, & Kepesantrenan (*Education Core*)
19. **Students, Admissions, & ID Card Studio (`students`):** Buku induk peserta didik berbasis NIK, mutasi/alumni, **PPDB Hibrida** (Tersentral Yayasan dengan paket bundling & Pilihan 1/2 cadangan, maupun Terpisah per Lembaga dengan tes seleksi CBT), serta **Universal ID Card Studio** (editor visual *drag-and-drop* 2 sisi CR80/kustom untuk Kartu Pelajar/Santri/KTM/GTK/e-Perpus/Ujian CBT, cetak massal PDF/PVC, *E-Card* Web & Mobile, penautan massal RFID, blokir otomatis kartu lama saat cetak ulang, & verifikasi QR publik).
20. **Attendance (`attendance`):** Presensi harian, kegiatan asrama, serta **Absensi Wajah per Jam Pelajaran** berbasis *Server-Side AI Face Recognition* (mendukung pengenalan banyak wajah sekaligus dari 1 foto kelas / *group photo* maupun scan tunggal), QR/RFID, GPS Selfie, dan *webhook* fingerprint.
21. **Academic, Modul Ajar, Jadwal, & Rapor (`academic`):**
    - **Multi-Level, Multi-Peminatan, Multi-Rombel, & *Moving Class*:** Mendukung banyak tingkat/level, banyak peminatan/jurusan/program khusus (RPL/TKJ, Fase F Mapel Pilihan, Tahfidz, Bilingual, Takhasus, Konsentrasi Prodi), banyak rombel berkuota per tingkat, serta keanggotaan ganda pada kelas lintas rombel (*Moving Class*).
    - **Multi-Kurikulum & Modul Ajar (*Satu Mapel Satu Klik*):** Preset Merdeka/P5, PAUD, K13, Pesantren, Kursus SKKNI/CEFR, PT OBE/SKS + Custom Builder; perangkat ajar lengkap (CP/ATP/Prota/Promes/RPP/LKPD/Rubrik) dengan kloning 1-klik, **opsional Asisten AI Generator (BYOK/Cloud)**, dan 1-klik terbit ke LMS.
    - **Jadwal Tanpa Bentrok & Guru Pengganti:** Anti-bentrok ruang/kelas/guru lintas unit Yayasan + rekomendasi **Guru Pengganti** otomatis saat cuti/izin (`Time Off`) yang mengalihkan honor jam mengajar ke `Payroll`.
    - **Penilaian & Multi-Rapor:** Multi-skala, tarik nilai & remedial otomatis via LMS/CBT, multi-rapor + *Template Designer* + `Sign` + syarat akses/dispensasi, serta Bimbingan Skripsi/Risalah.
22. **Bimbingan Konseling / BK (`counseling`):** Booking konseling, peringatan dini otomatis, minat-bakat & karir, *home visit*, SP & panggilan orang tua (kolaboratif Guru BK + Wali Kelas + Kepala Lembaga).
23. **Kesiswaan (`student_affairs`):** Buku poin pelanggaran & prestasi, penerbitan SP1-SP3 (`Sign`), ekstrakurikuler (masuk Rapor/SKPI), organisasi **OSIS / OPPM / BEM** (pengurus, proker, proposal/LPJ), serta **E-Voting Digital** (1 pemilih = 1 suara anonim, bilik suara QR/login, rekap real-time).
24. **Hubungan Industri / DU-DI (`industry`):** Mitra DU/DI & MoU (`Sign`), penempatan PKL/Magang/Khidmah SMK & PT, **Jurnal Harian PKL** (foto + GPS + validasi pembimbing industri via tautan ringan), nilai/sertifikat PKL, dan BKK (Bursa Kerja Khusus).
25. **Boarding & Pesantren (`boarding`):** Gedung/kamar asrama (*Sakan*), Tahfidz & Kitab, izin pulang ber-QR gerbang, Poskestren, dan Dompet Santri.

### G. Perguruan Tinggi & Ma'had Aly (*Higher Education Suite*)
26. **SIAKAD, Bimbingan TA, & KKN/MBKM (`siakad`):** Mendukung hirarki **Multi-Fakultas -> Multi-Jurusan -> Multi-Prodi/Konsentrasi** (D3, D4, S1, Profesi, S2, S3, Ma'had Aly), Kurikulum OBE/KKNI (CPL/CPMK/RPS/MBKM/RPL), Perwalian PA & KRS Online, BAP, KHS, Yudisium, Wisuda, PISN Ijazah, SKPI, Bimbingan Skripsi/Tesis/Disertasi/Risalah, serta manajemen KKN (posko desa, DPL, logbook foto+GPS).
27. **Konektor Neo Feeder PDDIKTI & EMIS Pendis (`pddikti_connector`):** Sinkronisasi WebService API dua arah (Pull & Push Mahasiswa, Kurikulum, Kelas, KRS, Nilai, AKM, Kelulusan, Dosen) lengkap dengan *Pre-Flight Validator*, *Local Bridge Agent* (untuk server Neo Feeder lokal/VPN), dan jalur cadangan Ekspor/Impor Excel/CSV.
28. **Website Repository & Jurnal Ilmiah (`repository_journal`):** *Institutional Repository* berstandar **OAI-PMH & Dublin Core** (auto-ingest TA pasca yudisium, terindeks GARUDA & Google Scholar) sekaligus Portal Jurnal Ilmiah native bergaya OJS (*double-blind peer review*, Issue/Volume, **DOI Crossref**) + konektor OJS eksternal.
29. **Penjaminan Mutu Digital SPMI & SPME (`quality_assurance`):** Siklus **SPMI PPEPP** (Dokumen Mutu, AMI/Audit Mutu Internal, temuan KTS/OB, PTK, RTM) dan **SPME Akreditasi BAN-PT/LAM** (LED + LKPS dengan **Auto-Populasi Data LKPS** langsung dari SIAKAD, HR, LPPM, & Accounting + simulasi skor akreditasi).
30. **LPPM, BKD, & Pelaporan Kegiatan (`lppm_activities`):** Manajemen Hibah Penelitian & PkM Dosen, luaran HKI, rekap Tridharma/BKD SISTER, serta alur Pelaporan Kegiatan Unit/Prodi/Ormawa (Proposal -> `Approvals` -> `Accounting` -> LPJ & foto otomatis masuk gudang bukti SPMI).

---

## 4. Strategi Platform Antarmuka (UI) & Ketentuan Pemakaian (K-67)

| Platform Antarmuka | Teknologi Client | Kebijakan Biaya Antarmuka | Cakupan Pengguna & Fitur Unggulan |
| :--- | :--- | :--- | :--- |
| **Desktop Web Browser** (Termasuk Browser Laptop/Tablet) | **SvelteKit 3 + Svelte 5** (`frontend/apps/web`) | **GRATIS** *(semua modul, tanpa batas jumlah modul)* | Seluruh 37 kode modul tersedia penuh: dasbor Yayasan/Lembaga, akuntansi, penggajian, builder Website/E-Learning, kanban Recruitment, kasir POS, dan portal web Wali/Siswa. |
| **Mobile App Resmi (Android & iOS)** | **React Native / Expo** (`frontend/apps/mobile`) | **GRATIS** *(aplikasi resmi untuk semua ruang kerja)* | Aplikasi native *Edutren Mobile* di Play Store & App Store: presensi kamera GPS instan, push notification real-time, pengajuan *Time Off* & scan struk *Expenses*, klik *Approvals* & *Sign* bagi pimpinan, serta Portal Wali/Santri/Mahasiswa. |
| **Custom Branding Mobile App (Android & iOS)** | **React Native / Expo + EAS Build Pipeline** | **BERBAYAR** *(layanan tambahan: UI kustom aplikasi mobile dan publikasi di akun Play Store lembaga; harga di `edutren-website/packages/data/pricing.json`)* | Aplikasi Android & iOS eksklusif atas nama Yayasan/Pondok/Kampus sendiri (ikon, splash screen, palet warna tema, nama aplikasi kustom, dan publikasi ke akun Play Store / App Store institusi). |

---

## 5. Matriks Ketergantungan Antar-Modul (*Module Dependency Graph*)

```mermaid
flowchart TD
    Core["Core Workspace & Identity\n(Yayasan, Lembaga, Users, NIK)"]
    
    Core --> Emp["Employees"]
    Core --> Std["Students & Admissions"]
    Core --> Inv["Invoicing"]
    Core --> Prod["Inventory"]
    Core --> App["Approvals"]
    Core --> Sign["Sign"]
    Core --> Web["Website"]

    Emp --> Rec["Recruitment"]
    Emp --> TO["Time Off"]
    Emp --> Att["Attendance"]
    Emp --> Eva["Appraisals"]
    Emp --> Exp["Expenses"]
    Emp & Att & TO --> Pay["Payroll"]

    Inv --> Acc["Accounting"]
    Prod & Inv --> POS["Point of Sale"]
    
    Std --> Aca["Academic (Formal / Kursus / PT)"]
    Std --> Brd["Boarding & Pesantren"]
    
    Web --> Blog["Blog"]
    Core --> ELearn["E-Learning"]
```

*Catatan:* Penghubung jembatan (*bridge features*) aktif secara dinamis ketika dua modul dipasang bersamaan. Contohnya: `POS` dapat berjalan hanya dengan `Invoicing/Payments` dasar untuk jasa/menu sederhana, dan otomatis mengaktifkan pemotongan stok gudang ketika `Inventory` ikut dipasang, serta otomatis menjurnal ke buku besar ketika `Accounting` dipasang.
