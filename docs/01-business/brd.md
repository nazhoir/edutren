# Business Requirements Document (BRD) - Postren

**Nama Produk:** Postren  
**Versi Dokumen:** 2.0 (Arsitektur Modular ERP + Pendidikan)  
**Tanggal Pembaruan:** 2 Desember 2026  
**Status:** Disetujui untuk Perancangan Teknis  

---

## 1. Latar Belakang Masalah

Yayasan dan lembaga pendidikan di Indonesia tidak hanya mengurus jadwal belajar dan daftar hadir siswa. Dalam praktiknya, sebuah Yayasan atau Pondok Pesantren mengelola organisasi yang kompleks layaknya gabungan institusi akademik, asrama, unit ritel (kantin/koperasi), pengelola logistik/dapur, pemberi kerja ratusan pegawai, hingga penerbit media publikasi dan kursus daring.

Pengelolaan tersebut umumnya terhambat oleh lima masalah struktural:
1. **Sistem Terpecah-pecah (*Siloed Software*):** Lembaga terpaksa memakai aplikasi terpisah untuk akademik sekolah, aplikasi kasir toko untuk koperasi, spreadsheet untuk gaji/cuti/rekrutmen SDM, tanda tangan basah manual untuk SK, dan CMS terpisah untuk website/PPDB yang datanya tidak pernah sinkron.
2. **Aplikasi Monolitik yang Kaku:** Lembaga kursus kecil hanya butuh modul Invoicing, E-Learning, dan Website, sedangkan Yayasan besar membutuhkan seluruh rangkaian ERP (Accounting, Inventory, POS, HR lengkap, Approvals, Sign, dan Kepesantrenan). Memaksakan seluruh menu aktif sekaligus membingungkan pengguna kecil, sementara sistem yang terlalu sederhana gagal melayani yayasan besar.
3. **Fragmentasi antara Yayasan dan Unit Lembaga:** Lembaga bisa berdiri sendiri atau bernaung di bawah Yayasan; bahkan di dalam satu Yayasan, ada unit yang dikelola penuh oleh pusat dan ada unit otonom yang hanya membutuhkan Yayasan sebagai penghubung jejaring.
4. **Duplikasi Identitas Individu:** Seorang santri yang mondok di pesantren sekaligus sekolah di SMP milik Yayasan yang sama (atau guru yang mengajar di dua unit) sering diinput berulang kali di sistem berbeda.
5. **Ketidaksesuaian Struktur Antar-Jenis Pendidikan:** Struktur kelas sekolah formal berbeda jauh dengan kamar asrama/halaqah pondok pesantren, gelombang (*batch*) lembaga kursus, maupun sistem SKS/KRS perguruan tinggi dan Ma'had Aly.

---

## 2. Visi & Tujuan Bisnis

Postren adalah **Platform ERP & Manajemen Pendidikan Modular (ala Odoo)** yang dirancang khusus untuk ekosistem **Yayasan** dan **Lembaga Pendidikan** (Formal, Kepesantrenan, Kursus/Non-Formal, dan Perguruan Tinggi/Ma'had Aly).

Sasaran utama bisnis Postren meliputi:
1. **Arsitektur Pilih-Sesuai-Kebutuhan (*Modular Apps*):** Setiap Yayasan atau Lembaga dapat memulai dari 1-2 modul yang paling dibutuhkan hari ini, lalu mengaktifkan modul lainnya kapan saja seiring pertumbuhan organisasi, di mana setiap modul yang dipasang langsung saling terhubung tanpa integrasi manual.
2. **Fleksibilitas Organisasi Yayasan & Lembaga:** Mendukung penuh Lembaga Mandiri (`STANDALONE`), Lembaga Terkelola Yayasan (`MANAGED`), serta Lembaga Otonom Berjejaring (`AFFILIATED`).
3. **Model Monetisasi Berjenjang yang Rendah Hambatan Masuk:** Menggratiskan antarmuka **Desktop Web Browser** untuk skema *One-App-Free* / modul dasar guna mendorong adopsi masif, kemudian memonetisasi penambahan multi-modul ERP di Cloud, langganan **Aplikasi Mobile Native (Android & iOS)**, serta layanan **Custom Branding (White-Label) Mobile App** bagi Yayasan/Lembaga.

---

## 3. Katalog Ekosistem Modul Postren (Modular App Suite)

Pengguna dapat memilih dan memasang modul sesuai kebutuhan dari tujuh rumpun aplikasi terintegrasi. Katalog rancangan di bawah berisi 30 entri; kode aktual memiliki 34 kode modul dalam 33 crate `mod-*` (lihat [`docs/system-analysis/01-module-catalog.md`](../system-analysis/01-module-catalog.md)).

### A. Rumpun Keuangan (*Finance*)
1. **Invoicing:** Penagihan SPP/Syahriah/UKT/Kursus, faktur berulang otomatis, *Single Invoice* lintas unit Yayasan, dan integrasi Payment Gateway (VA/QRIS).
2. **Accounting:** Pembukuan akuntansi *double-entry* penuh (mendukung standar nirlaba **ISAK 35** & **SAK EP**), rekonsiliasi bank, penyusunan **RAPBS / RKAS** per sumber dana, serta pelaporan **SPJ BOS / BOP** (kode komponen juknis BOS, BKU, Buku Pembantu Kas/Bank/Pajak, bundel nota bertanda tangan `Sign`, dan ekspor format bantu **ARKAS** & **ERKAM**).
3. **Expenses:** Pengajuan klaim pengeluaran operasional dan *reimbursement* pegawai/GTK disertai unggahan bukti nota, alur persetujuan, dan pencairan otomatis ke buku kas/akuntansi.

### B. Rumpun Operasional, Ritel, & Logistik (*Operations & Supply Chain*)
4. **Point of Sale (POS):** Sistem kasir cepat untuk Kantin Pondok, Koperasi Sekolah, dan Toko Seragam/Kitab. Mendukung pembayaran tunai, QRIS, maupun tap kartu RFID **Dompet Cashless Santri/Pegawai** dengan kontrol batas jajan harian.
5. **Inventory:** Manajemen stok barang habis pakai & dagangan multi-gudang (Gudang Koperasi, Gudang Dapur Asrama, Gudang ATK), penerimaan barang, mutasi antar-unit, stok opname, serta pemotongan stok otomatis dari transaksi POS.
6. **Aset & Pemeliharaan (`assets`):** Inventarisasi aset tetap & sarpras ber-**QR Label** (terhubung penyusutan ke `Accounting`), **Tiket Kerusakan / Pemeliharaan (*Helpdesk*)** dengan foto & status teknisi, serta **Peminjaman Aset & Ruang** (lab, proyektor, aula, kendaraan) anti-bentrok.

### C. Rumpun Sumber Daya Manusia (*HR / SDM & GTK*)
7. **Employees:** Direktori terpusat seluruh informasi pegawai dan GTK berbasis Profil Induk NIK, riwayat pendidikan/ijazah, penugasan lintas unit, dan arsip SK.
8. **Recruitment:** Pelacakan pipeline rekrutmen calon Guru, Ustadz, Dosen, dan Staf (publikasi lowongan ke modul Website, papan tahapan seleksi/microteaching, dan konversi 1-klik pelamar diterima menjadi data *Employees*).
9. **Time Off:** Pengelolaan jatah cuti tahunan (PTO), cuti melahirkan, izin sakit, dan dinas luar beserta kalender ketersediaan pengajar yang tersinkronisasi langsung dengan jadwal presensi.
10. **Payroll:** Pengelolaan slip gaji, struktur gaji fleksibel, kalkulasi otomatis honor mengajar dari rekap presensi, komponen tunjangan/potongan, serta perhitungan biaya pemberi kerja (*employer costs* seperti BPJS/pajak) ke jurnal *Accounting*.
11. **Appraisals:** Penilaian kinerja berkala GTK dan karyawan, instrumen supervisi akademik pengajar, target KPI, serta umpan balik terstruktur.

### D. Rumpun Tata Kelola & Persuratan Digital (*Governance & Productivity*)
12. **Approvals:** Mesin pembuatan dan validasi permohonan persetujuan dinamis lintas organisasi (persetujuan SK GTK oleh Yayasan, pengajuan pengadaan, RAPBS/RAB, izin kegiatan, peminjaman aset).
13. **Sign (Surat, Perizinan, & Tanda Tangan Digital):** Pembuatan surat resmi & surat izin langsung dari templat variabel (SK, Surat Tugas, Surat Keterangan, Perizinan kegiatan/keluar), penomoran otomatis, permohonan tanda tangan elektronik PDF bersegel SHA-256, dan verifikasi QR Code.

### E. Rumpun Publikasi Digital, LMS, CBT, & Perpustakaan (*Web, Learning, & Library*)
14. **Website:** Pembuat situs profil resmi Yayasan/Lembaga yang terhubung langsung ke PPDB/PMB, lowongan kerja (`Recruitment`), dan katalog kelas.
15. **Blog:** Manajemen artikel berita kegiatan sekolah/pesantren, pengumuman resmi, dan kajian ber-SEO.
16. **LMS / E-Learning:** Ruang kelas harian (materi terhubung ke *Modul Ajar*, tugas, pengumuman kelas), kursus daring mandiri, kuis remedial otomatis, dan sertifikat digital.
17. **CBT (Computer-Based Test):** Ujian berbasis komputer dari Bank Soal lintas unit Yayasan, token pengawas, pengamanan anti-curang (tab/fullscreen, SEB, kunci layar Mobile), **Mode CBT Lokal LAN Offline-First**, hingga **Berita Acara Ujian** digital & analisis butir soal.
18. **e-Perpus (`library`):** Katalog buku fisik (ISBN/DDC/barcode), sirkulasi peminjaman/pengembalian/denda otomatis, bebas pustaka, dan **E-Book Reader** (PDF/EPUB).

### F. Rumpun Pendidikan, Kesiswaan, Industri, & Kepesantrenan (*Education Verticals*)
19. **Students & Admissions:** Buku induk peserta didik berbasis NIK, mutasi/alumni, dan **PPDB Hibrida** (Tersentral Yayasan maupun Terpisah per Lembaga).
20. **Attendance:** Presensi harian, kegiatan asrama, serta **Absensi Wajah (*Server-Side AI Face Recognition*, termasuk 1 foto kelas / *group photo*) per Jam Pelajaran**, QR/RFID, GPS Selfie, dan *webhook* fingerprint.
21. **Academic & Modul Ajar:** Multi-kurikulum adaptif (Merdeka/P5, PAUD, K13, Pesantren, Kursus, PT/SKS), **Modul Ajar** (*satu mapel satu klik* + opsional AI Generator), **Jadwal Anti-Bentrok & Guru Pengganti**, Penilaian, Multi-Rapor + Dispensasi, dan Skripsi/Risalah.
22. **Counseling (BK):** Booking konseling, peringatan dini otomatis, minat-bakat/karir, *home visit*, dan kolaborasi Guru BK + Wali Kelas + Kepala Lembaga.
23. **Kesiswaan (`student_affairs`):** Buku poin pelanggaran & prestasi, SP1-SP3, ekstrakurikuler, organisasi **OSIS / OPPM / BEM**, dan **E-Voting Digital**.
24. **Industri / DU-DI (`industry`):** Mitra DU/DI & MoU (khusus SMK/PT), penempatan PKL/Magang/Khidmah, **Jurnal Harian PKL** (foto + GPS + validasi pembimbing industri), nilai PKL, dan BKK.
25. **Boarding & Pesantren:** Asrama (*Sakan*), Tahfidz & Kitab, izin pulang ber-QR gerbang, Poskestren, dan Dompet Santri.

### G. Rumpun Perguruan Tinggi & Ma'had Aly (*Higher Education Suite*)
26. **SIAKAD, Bimbingan TA, & KKN/MBKM (`siakad`):** Hirarki Multi-Fakultas -> Multi-Jurusan -> Multi-Prodi/Konsentrasi, Kurikulum OBE/KKNI, Perwalian PA & KRS, BAP, KHS, Yudisium, PISN Ijazah, SKPI, Bimbingan Skripsi/Tesis/Disertasi/Risalah, serta manajemen KKN/MBKM (posko, DPL, logbook foto+GPS).
27. **Konektor Neo Feeder PDDIKTI & EMIS Pendis (`pddikti_connector`):** Sinkronisasi WebService API dua arah (Pull & Push) dilengkapi *Pre-Flight Validator*, *Local Bridge Agent* untuk server lokal/VPN kampus, serta jalur cadangan Ekspor/Impor Excel/CSV.
28. **Website Repository & Jurnal Ilmiah (`repository_journal`):** *Institutional Repository* berstandar OAI-PMH & Dublin Core (otomatis menarik naskah final TA pasca yudisium) dan Portal Jurnal Ilmiah native bergaya OJS (*double-blind peer review*, DOI Crossref) + konektor OJS eksternal.
29. **Penjaminan Mutu Digital SPMI & SPME (`quality_assurance`):** Siklus SPMI PPEPP (Dokumen Mutu, AMI, temuan KTS/OB, PTK, RTM) dan SPME Akreditasi BAN-PT/LAM (LED & LKPS dengan **Auto-Populasi Data LKPS** langsung dari SIAKAD, HR, LPPM, & Accounting + simulasi skor akreditasi).
30. **LPPM, BKD, & Pelaporan Kegiatan (`lppm_activities`):** Manajemen Hibah Penelitian & PkM Dosen, luaran HKI, rekap Tridharma/BKD SISTER, serta pelaporan kegiatan Unit/Prodi/Ormawa (Proposal -> `Approvals` -> `Accounting` -> LPJ otomatis menjadi bukti fisik SPMI).

---

## 4. Model Organisasi Yayasan-Lembaga & Empat Rumpun Pendidikan

Postren mempertahankan pemisahan fleksibel antara **Yayasan (`Foundation`)** dan **Lembaga (`Institution`)**:
- **Mandiri (`STANDALONE`):** Lembaga berdiri sendiri tanpa Yayasan; seluruh persetujuan (*Approvals*, SK *Employees*, dan *Accounting*) dikelola mandiri di dalam Lembaga.
- **Terkelola (`MANAGED`):** Lembaga berada di bawah tata kelola Yayasan; pengangkatan GTK melalui persetujuan & SK Yayasan, mendukung *Single Invoice* lintas unit, pengajuan RAB, dan konsolidasi *Accounting* tingkat Yayasan.
- **Afiliasi / Penghubung (`AFFILIATED`):** Lembaga otonom penuh secara keuangan dan kepegawaian, sementara Yayasan berfungsi sebagai penghubung jejaring antar-lembaga (rujukan profil induk NIK dan mutasi lanjut jenjang).

Setiap Lembaga juga memilih preset rumpun (**Formal**, **Kepesantrenan & Diniyah**, **Non-Formal/Kursus**, atau **Perguruan Tinggi/Ma'had Aly**) yang menyarankan bundel modul awal dan menyesuaikan kamus istilah antarmuka.

---

## 5. Model Lisensi, Harga Modul, & Monetisasi Antarmuka (UI)

Postren menerapkan struktur komersial **Mirip Odoo (Freemium Modular)** yang dipadukan dengan monetisasi platform antarmuka pengguna:

```mermaid
flowchart TB
    subgraph WebUI["Antarmuka Desktop Web Browser: GRATIS"]
        FreeTier["Paket Satu Modul / Dasar (One-App-Free) & Self-Hosted CE\nRp 0 untuk Akses Browser Web"]
        MultiMod["Paket Multi-Modul Cloud ERP\nLangganan sesuai jumlah modul aktif & kuota di Cloud"]
    end

    subgraph MobileUI["Antarmuka Mobile Native (Android & iOS): BERBAYAR"]
        StdApp["Aplikasi Resmi Postren Mobile (Play Store & App Store)\nLangganan Akses Mobile untuk Guru/Staf, Siswa, & Wali"]
        WhiteLabel["Add-on Custom Branding Mobile App (White-Label)\nBiaya Tambahan Setup + Pemeliharaan Aplikasi Beridentitas Yayasan/Lembaga"]
    end

    WebUI --> Core["Satu Backend API & Database Terpadu"]
    MobileUI --> Core
```

### Ketentuan Komersial Utama:
1. **Desktop Web Browser (Gratis Antarmuka):**
   - Seluruh pengelolaan melalui peramban web tidak dikenakan biaya lisensi antarmuka.
   - Mengikuti pola **One-App-Free / Freemium ala Odoo**: penggunaan 1 aplikasi mandiri di Cloud (misal hanya memakai *Invoicing* saja, *Website + Blog* saja, atau *E-Learning* saja) gratis selamanya dalam batas pemakaian wajar, begitu pula edisi komunitas *Self-Hosted*.
   - Apabila organisasi di Cloud mengaktifkan kombinasi banyak modul ERP sekaligus (misal *Employees + Payroll + Accounting + Inventory + POS + Academic*), dikenakan biaya langganan bulanan/tahunan proporsional terhadap modul yang dipilih.
2. **Aplikasi Mobile Android & iOS (Berbayar):**
   - Akses menggunakan aplikasi mobile native resmi Postren (dibangun dengan **React Native / Expo** untuk performa optimal kamera presensi GPS, notifikasi *push* instan, portal Wali Santri, pengajuan *Time Off*/*Expenses*, dan persetujuan *Approvals*/*Sign* di ponsel) merupakan fitur berbayar berlangganan.
   - Lembaga yang belum berlangganan paket Mobile tetap dapat mengoperasikan sistem secara penuh melalui Desktop Web Browser.
3. **Custom Branding Mobile App (Biaya Tambahan / Add-on White-Label):**
   - Yayasan atau Pondok Pesantren/Kampus dapat memesan aplikasi Android & iOS dengan **nama aplikasi, logo, ikon, warna tema, dan akun toko aplikasi milik institusi sendiri** (misal *"Al-Hikmah Mobile"* di Google Play Store dan Apple App Store) dengan biaya tambahan pembuatan dan pemeliharaan rilis berkala.

---

## 6. Indikator Keberhasilan Bisnis

- **Adopsi Bertahap (*Land and Expand*):** Lembaga dapat mulai aktif dalam waktu singkat hanya dengan memasang 1-2 modul inti tanpa terbebani konfigurasi modul yang belum dibutuhkan.
- **Integrasi Silang Otomatis Tanpa Input Ganda:** Penjualan di *POS* otomatis memotong stok *Inventory* dan mencatat jurnal di *Accounting*; pelamar di *Recruitment* otomatis menjadi *Employees*; cuti di *Time Off* dan klaim di *Expenses* otomatis masuk ke perhitungan *Payroll*.
- **Konversi Nilai Tambah Mobile & White-Label:** Pengalaman aplikasi native Android/iOS bagi Wali Murid/Santri dan pengajar mendorong konversi dari pengguna Desktop Web gratis ke pelanggan berbayar serta pemesan aplikasi *Custom Branding*.
