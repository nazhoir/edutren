# Referensi Domain Mendalam: Kurikulum Adaptif, Penilaian, BK, Rapor, & Akademik Pelengkap

Dokumen ini menjadi cetak biru fungsional bagi mesin akademik Postren agar mampu melayani berbagai jenis lembaga pendidikan dan kurikulum secara bersamaan (termasuk multi-kurikulum di dalam satu lembaga), terhubung dengan **E-Learning**, **Bimbingan Konseling (BK)**, **Mesin Rapor Multi-Format**, serta layanan akademik pelengkap.

---

## 1. Struktur Multi Kelas/Level, Multi Peminatan, Multi Rombel, & Mesin Kurikulum Adaptif

### 1.1 Hierarki Pengelompokan Fleksibel Ganda (*Multi-Level, Multi-Peminatan, Multi-Rombel, & Moving Class*)
Setiap lembaga dapat menyusun struktur pengelompokan belajar secara bertingkat sekaligus fleksibel:
1. **Multi Kelas / Level (`grade_levels`):** Tingkat 1-6 (SD/MI), 7-9 (SMP/MTs), 10-12/13 (SMA/MA/SMK), Marhalah/Ula-Wustha-Ulya (Pesantren/Madin), Level CEFR A1-C2 / Beginner-Advanced (Kursus), atau Semester/Tingkat Angkatan (PT).
2. **Multi Peminatan / Jurusan / Program (`specializations`):** Mendukung banyak peminatan dalam satu lembaga (contoh: RPL, TKJ, Akuntansi di SMK; Paket Mapel Pilihan Fase F di SMA Merdeka; Program Reguler, Tahfidz, Bilingual/Cambridge, Riset/Olimpiade; Takhasus Fiqih/Bahasa/Tahfidz di Pesantren; serta Konsentrasi Prodi di PT).
3. **Multi Rombel Induk (`PRIMARY_HOMEROOM`) + *Moving Class* (`ELECTIVE_MOVING_CLASS`):**
   - Di bawah setiap kombinasi Level & Peminatan dapat dibuat banyak Rombel (misal `XI-RPL-1`, `XI-RPL-2`, `XI-Tahfidz-Putra`) lengkap dengan kuota maksimal dan Wali Kelas/Musyrif.
   - Satu peserta didik terdaftar pada tepat 1 **Rombel Induk** sekaligus dapat bergabung di beberapa **Kelas Lintas Rombel (*Moving Class*)** untuk mata pelajaran pilihan (Fase F Kurikulum Merdeka) atau kelas takhasus/bahasa berbeda tanpa bentrok jadwal.

### 1.2 Mesin Kurikulum Adaptif & Multi-Kurikulum
Satu lembaga sering menjalankan lebih dari satu kurikulum secara bersamaan (misalnya masa transisi Kelas 7-8 memakai Kurikulum Merdeka sementara Kelas 9 masih K13, atau SMA yang memiliki Kelas Reguler Merdeka sekaligus Kelas Khusus Tahfidz/Cambridge). Karena itu, kurikulum di Postren diikat pada tingkat **Kelompok Belajar / Program (`study_groups`)**, bukan dipaksakan tunggal di tingkat Lembaga.

### 1.3 Struktur Pohon Kompetensi Universal (*Adaptive Competency Tree*)
Seluruh kerangka kurikulum dipetakan ke satu model hierarki node fleksibel (`cur_competency_nodes`) dengan preset resmi siap pakai serta *Custom Curriculum Builder*:

| Preset Kurikulum | Cakupan Lembaga | Hierarki Kompetensi | Skala Penilaian Bawaan | Jenis Rapor Bawaan |
| :--- | :--- | :--- | :--- | :--- |
| **Kurikulum Merdeka + P5 / P5RA** | SD/MI, SMP/MTs, SMA/MA/SMK | Fase -> Elemen -> CP -> TP; ditambah Proyek P5/P5RA (Dimensi -> Elemen -> Sub-elemen) | Angka `0-100` (Formatif/Sumatif) + Narasi TP; Proyek: `MB / SB / BSH / SAB` | Rapor Akademik + Rapor Proyek P5/P5RA |
| **Kurikulum PAUD / TK / Montessori** | PAUD, TK, RA, KB | Elemen Capaian (Nilai Agama, Jati Diri, Literasi/STEAM) -> Indikator Observasi | Kualitatif Narasi + Portofolio Foto (`BB / MB / BSH / BSB`) | Rapor Narasi & Portofolio Perkembangan |
| **Kurikulum 2013 (K13)** | Formal Transisi | KI-1/KI-2 (Sikap), KI-3 (Pengetahuan), KI-4 (Keterampilan) -> KD + KKM | Angka `0-100` terpisah Pengetahuan & Keterampilan + Predikat `A-D` | Rapor K13 (Pengetahuan, Keterampilan, Sikap) |
| **Kurikulum Pesantren (Salafiyah / KMI / Tahfidz)** | Pondok Pesantren, Madin, TPQ, Rumah Tahfidz | Fan Ilmu -> Kitab -> Bab/Fashl; Target Hafalan (Juz -> Surah -> Ayat) + Adab/Akhlaq | Angka `0-100` / Predikat Arab (*Mumtaz*, *Jayyid Jiddan*, *Jayyid*, *Maqbul*) + Kelancaran Hafalan | Rapor Kepesantrenan (Kitab, Tahfidz, Akhlaq, Asrama) |
| **Kurikulum Non-Formal / SKKNI / CEFR** | LKP/Kursus, Bimbel, PKBM | Program -> Unit Kompetensi (SKKNI) / Level (A1-C2) -> Modul/Pertemuan | Kompeten / Belum Kompeten (`K / BK`), Skor Tryout, atau Angka | Progress Report & E-Sertifikat Kompetensi |
| **Kurikulum Perguruan Tinggi (OBE / KKNI)** | Universitas, STAI, Ma'had Aly | Prodi -> CPL -> CPMK -> Mata Kuliah (SKS & Prasyarat) | Bobot Komponen -> Nilai Akhir -> Huruf Mutu (`A..E`) & Bobot (`4.00..0.00`) | KHS (IPS) & Transkrip Akademik (IPK) |
| **Kurikulum Kustom / Internasional** | Sekolah Cambridge / IB / Muatan Lokal | Disusun bebas oleh Admin Lembaga (level & label kustom) | Konfigurasi skala huruf (`A*-G`, `1-7 IB`), angka, atau rubrik | Rapor Kustom Template Builder |

---

## 2. Mesin Penilaian (*Assessment Engine*) & Integrasi Dua Arah *E-Learning*

### 2.1 Skema Penilaian Fleksibel
Setiap mata pelajaran/mata kuliah/program dapat menentukan komposisi komponen nilai sendiri (contoh: `Formatif 20%`, `Sumatif Lingkup Materi 40%`, `Sumatif Akhir Semester 40%`; atau `Presensi 10%`, `Tugas 25%`, `UTS 30%`, `UAS 35%`).

### 2.2 Integrasi Mendalam dengan Modul *E-Learning*
```mermaid
flowchart LR
    GB["Buku Nilai (Gradebook)\nKomponen: Sumatif 1 / UTS / Kuis"] <-->|"1. Tautkan Komponen"| EL["Modul E-Learning\n(Ujian CBT / Kuis / Tugas Daring)"]
    EL -->|"2. Sinkronisasi Skor Otomatis"| GB
    GB --> Cek{"Nilai < KKTP / KKM?"}
    Cek -- "Belum Tuntas" --> Rem["3. Tugaskan Modul & Kuis Remedial Otomatis di E-Learning"]
    Rem -->|"4. Sinkron Nilai Remedial\n(Aturan: Tertinggi / Batas KKM / Rata-Rata)"| GB
    Cek -- "Tuntas" --> Enrich["Opsional: Materi Pengayaan di E-Learning"]
    GB --> Desc["5. Pembangkit Deskripsi Capaian Otomatis\n(Bisa Disunting Pengajar) -> Siap Cetak Rapor"]
```

- **Tarik Nilai Otomatis (*Gradebook Sync*):** Pengajar menautkan kolom penilaian di buku nilai ke kuis/ujian CBT atau penugasan di modul `E-Learning`. Begitu siswa menyelesaikan kuis atau tugas dinilai, skor masuk otomatis ke buku nilai.
- **Alur Remedial & Pengayaan Terpadu:**
  - Sistem menandai peserta yang nilainya di bawah ambang ketuntasan (KKTP/KKM).
  - Pengajar dapat langsung memicu **Penugasan Remedial di E-Learning** (membuka materi pengulangan + kuis remedial khusus bagi daftar peserta yang belum tuntas).
  - Nilai hasil remedial direkam terpisah dari nilai asli (*audit trail* tetap utuh), lalu nilai akhir dihitung mengikuti kebijakan lembaga: `Ambil Tertinggi`, `Dibatasi Maksimal KKM/KKTP`, atau `Rata-Rata`.
- **Pembangkit Deskripsi Kompetensi Otomatis:** Untuk Kurikulum Merdeka dan K13, sistem menyusun draf narasi capaian secara otomatis berdasarkan Tujuan Pembelajaran (TP/KD) dengan nilai tertinggi dan yang masih perlu bimbingan, lalu guru dapat menyuntingnya sebelum dikunci.

---

## 3. Modul Bimbingan Konseling (BK)

Modul BK (`counseling`) beroperasi sebagai modul pendampingan menyeluruh bagi peserta didik (Sekolah Formal, Pesantren, maupun Kampus), bukan sekadar catatan pelanggaran:

### 3.1 Layanan Inti BK
1. **Penjadwalan & Booking Konseling:** Siswa, Santri, atau Mahasiswa dapat mengajukan janji temu konseling (individu maupun kelompok) melalui Web/Mobile, atau dijadwalkan atas rujukan Wali Kelas, Musyrif, maupun Dosen PA.
2. **Peringatan Dini Otomatis (*Early Warning Triggers*):** Sistem memicu tiket rekomendasi pendampingan BK secara otomatis apabila peserta memenuhi ambang risiko (misal: Alpa >= 3 hari dalam 1 bulan pada `Attendance`, penurunan nilai drastis pada buku nilai, atau akumulasi poin pelanggaran/*ta'zir* melewati batas).
3. **Pemetaan Minat-Bakat & Karir:** Menyimpan hasil asesmen gaya belajar, minat-bakat, rekomendasi peminatan jurusan SMA/SMK, serta pelacakan rencana studi lanjut/karir lulusan.
4. **Manajemen Kasus, *Home Visit*, & Panggilan Orang Tua:** Pencatatan tindak lanjut kasus, berita acara kunjungan rumah (*home visit*), penerbitan Surat Peringatan (SP1-SP3), dan Surat Panggilan Orang Tua resmi ber-QR.

### 3.2 Kebijakan Visibilitas & Kolaborasi Data BK
- **Kolaborasi Internal Terbuka:** Seluruh catatan konseling dan riwayat tindak lanjut kasus dapat diakses secara kolaboratif oleh **Guru BK / Konselor**, **Kepala Lembaga**, serta **Wali Kelas / Musyrif / Dosen PA** yang mendampingi peserta didik terkait agar penanganan selaras di kelas maupun asrama.
- **Isolasi dari Portal Eksternal:** Data konseling tetap tidak tampil pada guru mata pelajaran umum yang tidak relevan, dan **hanya** ringkasan pembinaan atau undangan yang secara eksplisit ditandai `Bagikan ke Orang Tua` yang muncul pada Portal Web/Mobile Wali.

---

## 4. Mesin Rapor Multi-Format (*Report Card Engine*)

1. **Multi-Rapor dalam Satu Periode:** Satu peserta didik dapat memiliki beberapa dokumen rapor pada semester yang sama sesuai program/kurikulumnya (contoh: santri MTs menerima *Rapor Akademik Kemenag*, *Rapor P5RA*, dan *Rapor Tahfidz & Kepesantrenan* sekaligus).
2. **Kustomisasi Templat per Lembaga (*Template Designer*):** Lembaga dapat memakai templat standar nasional/kemenag/pesantren atau menyesuaikan kop surat, logo, urutan tabel, kolom kehadiran/ekskul/catatan wali kelas, serta blok penanda tangan.
3. **Pengesahan Digital (`Sign`):** Setelah nilai dikunci (*finalized*), rapor PDF dapat dikirim massal ke modul `Sign` untuk dibubuhi tanda tangan elektronik Wali Kelas & Kepala Lembaga/Mudir lengkap dengan segel hash SHA-256 dan QR verifikasi keaslian.
4. **Kebijakan Syarat Akses Rapor Digital & Dispensasi:**
   - Lembaga dapat mengonfigurasi kebijakan rilis rapor di Portal/Mobile Wali: `Terbuka Otomatis` saat tanggal rilis, ATAU `Prasyarat Administrasi/Keuangan` (misal verifikasi tunggakan `Invoicing` atau pengembalian buku perpustakaan).
   - Wajib tersedia tombol **Dispensasi / Buka Akses Manual** oleh Kepala Lembaga atau Bendahara bagi penerima beasiswa atau wali dengan perjanjian cicilan agar hak akses informasi belajar tetap terjaga adil.

---

## 5. Modul Ajar ("Satu Mapel Satu Klik"), CBT, LMS, & Fitur Akademik Pelengkap

1. **Modul Ajar (*Satu Mapel Satu Klik*) & Asisten AI Opsional:**
   - Setiap mata pelajaran/mata kuliah memiliki satu ruang paket perangkat ajar lengkap: CP/ATP/Silabus, Prota, Promes, Modul Ajar/RPP, KKTP, LKPD, dan Rubrik Penilaian.
   - Guru dapat membuat perangkat ajar dari templat resmi, mengkloning perangkat ajar tahun sebelumnya dalam 1 klik, atau memakai **Asisten AI Generator opsional (BYOK / Add-on Cloud)** untuk menyusun draf Modul Ajar, LKPD, dan butir soal Bank Soal CBT sesuai CP/TP terpilih.
   - Satu klik `Publikasikan ke LMS` otomatis membentuk struktur bab, materi, dan tugas pada ruang kelas **LMS** rombel terkait, sementara pengesahan perangkat ajar oleh Kepala Lembaga/Waka Kurikulum berjalan lewat `Approvals` & `Sign`.
2. **CBT (*Bank Soal hingga Berita Acara*) & Mode Lokal LAN Offline-First:**
   - Bank soal multi-tipe (PG, PG Kompleks, Menjodohkan, Isian Singkat, Esai, Audio/Gambar) yang dapat dibagikan lintas unit Yayasan, pengacakan soal/opsi, token sesi pengawas ruang, dan proteksi anti-curang (deteksi pindah tab/fullscreen, *Safe Exam Browser*, serta kunci layar aplikasi Mobile).
   - Mendukung **Mode CBT Lokal LAN (*Local Exam Sync Node*)** agar ruang lab sekolah tetap dapat melaksanakan ujian ratusan peserta tanpa internet, lalu menyinkronkan jawaban dan **Berita Acara Pelaksanaan Ujian** (daftar hadir ruang, catatan kejadian khusus, TTD pengawas via `Sign`) beserta analisis butir soal ke server utama.
3. **Jadwal Anti-Bentrok Lintas Unit & Guru Pengganti (*Substitute Teacher*):**
   - Mesin jadwal memblokir bentrok ruangan, kelas, serta bentrok pengajar lintas unit Yayasan berdasarkan `person_id` (NIK).
   - Apabila guru berhalangan/cuti (`Time Off` / izin), sistem merekomendasikan **Guru Pengganti** yang sedang jam kosong dan serumpun mapel, mencatat jurnal kelas pengganti, serta otomatis mengalihkan hitungan honor jam mengajar di `Payroll` ke guru pengganti.
4. **Absensi Wajah per Jam Pelajaran (*Server-Side AI Face Recognition*):**
   - Menggunakan layanan AI pengenalan wajah opsional (*Python/ONNX* + `pgvector`) yang mendukung **pengenalan banyak wajah sekaligus dari 1 foto kelas (*group photo*)** yang diambil guru saat memulai jam pelajaran, maupun scan wajah tunggal (*liveness*) di perangkat kelas.
5. **Hubungan Industri / DU-DI (SMK & PT), Kesiswaan (OSIS & E-Vote), e-Perpus, & Aset:**
   - **Industri (`industry`):** Database mitra DU/DI & MoU (`Sign`), penempatan PKL/Magang/Khidmah, **Jurnal Harian PKL** (foto + GPS + validasi pembimbing industri via tautan ringan), penilaian PKL, serta BKK (Bursa Kerja Khusus).
   - **Kesiswaan (`student_affairs`):** Poin pelanggaran/prestasi, penerbitan SP1-SP3 (`Sign`), ekstrakurikuler (masuk Rapor/SKPI), organisasi **OSIS / OPPM / BEM** (pengurus, proker, proposal/LPJ), dan **E-Voting Digital** (1 pemilih = 1 suara anonim terverifikasi, rekap real-time).
   - **e-Perpus (`library`):** Katalog buku (ISBN/DDC/barcode), sirkulasi peminjaman/denda (terhubung ke syarat bebas pustaka rapor & `Invoicing`), dan **E-Book Reader** (PDF/EPUB).
   - **Aset (`assets`):** Inventaris aset tetap ber-QR Label, **Tiket Kerusakan / Pemeliharaan**, serta **Peminjaman Aset & Ruang** anti-bentrok.
   - **Bimbingan Karya Tulis / Skripsi / Risalah & Sidang (*Munaqasyah*):** Pengajuan judul, kartu bimbingan digital, jadwal tim penguji, dan berita acara revisi.
6. **Universal ID Card Studio (Kartu Anggota, Editor Visual 2 Sisi, & *E-Card*):**
   - **Editor Visual Drag-and-Drop 2 Sisi (Depan & Belakang):** Mendukung ukuran standar kartu PVC CR80 (`85.6 × 53.98 mm` portrait/landscape) maupun kustom (kartu ujian/nametag), teks variabel dinamis (`{{nama}}`, `{{nisn}}`, `{{rombel}}`, `{{peminatan}}`, `{{jabatan}}`, `{{masa_berlaku}}`), foto *auto-crop/masking*, QR Code & Barcode dinamis, serta penyematan tanda tangan digital pimpinan dari `Sign`.
   - **Semua Jenis Kartu dalam 1 Studio:** Kartu Pelajar/Siswa, Kartu Santri (terhubung UID RFID Cashless & Gerbang), KTM Mahasiswa, Kartu Peserta Kursus, Kartu Pegawai/GTK/Dosen, Kartu `e-Perpus`, dan Kartu Peserta Ujian `CBT`.
   - **Cetak Massal, *E-Card*, & Siklus Hidup Kartu:** Cetak massal PDF siap potong/printer PVC per rombel/unit, tampilan **Kartu Digital (*E-Card*)** di Web & Mobile App, penautan massal UID kartu fisik RFID/NFC, pencabutan otomatis QR & RFID kartu lama saat hilang/cetak ulang, serta verifikasi QR publik tanpa membocorkan NIK/alamat sensitif.
