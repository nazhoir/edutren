# User Stories & Kriteria Penerimaan - Edutren

Dokumen ini menjabarkan *User Stories* beserta *Acceptance Criteria* terukur untuk arsitektur modular bergaya Odoo, seluruh rumpun aplikasi ERP + Pendidikan, serta kebijakan antarmuka Desktop Web dan Mobile Native.

---

## Epik 1: Sistem Modular (Ala Odoo), Organisasi, & Lisensi UI

### US-101: Memilih & Mengaktifkan Modul Sesuai Kebutuhan (*Apps Manager*)
- **Modul:** inti (Apps Manager) · **Endpoint:** `/api/v1/apps`, `/api/v1/apps/{code}/install`, `/api/v1/apps/{code}/disable`
- **Sebagai** Admin Yayasan atau Admin Lembaga, **saya ingin** memilih dan memasang hanya modul yang dibutuhkan organisasi saya dari katalog aplikasi, **sehingga** antarmuka tetap ringkas dan sesuai alur kerja kami.
- **Kriteria Penerimaan:**
  1. Halaman **Apps** menampilkan seluruh modul Edutren beserta status (`Terpasang` / `Tersedia`) dan daftar dependensinya.
  2. Saat admin mengklik `Pasang` pada modul `Payroll`, sistem memberi tahu dan mengaktifkan otomatis modul prasyaratnya (`Employees`, `Attendance`, `Time Off`).
  3. Menu navigasi dan *App Switcher* hanya menampilkan modul yang berstatus aktif pada ruang kerja tersebut.

### US-102: Akses Gratis Web dan Aplikasi Mobile Resmi (K-67)
- **Modul:** inti (autentikasi & mobile) · **Endpoint:** `/api/v1/auth/login`, `/api/v1/mobile/bootstrap`
- **Sebagai** pemilik Yayasan atau Lembaga baru, **saya ingin** memasang Edutren dan memakai semua modul lewat peramban web maupun aplikasi Android/iOS resmi tanpa biaya, **sehingga** saya dapat memulai tanpa hambatan biaya.
- **Kriteria Penerimaan:**
  1. Pembuatan Yayasan/Lembaga hanya memerlukan token lisensi gratis dari `edutren-console`; tidak ada batas jumlah modul aktif.
  2. Pengguna dapat masuk lewat aplikasi Android/iOS resmi tanpa langganan; server tidak menolak klien mobile resmi.
  3. Aplikasi *Custom Branding* tetap terkunci ke merek ruang kerja pemesannya (BR-MOD-05).

### US-103: Aplikasi Mobile dengan *Custom Branding (White-Label)*
- **Modul:** inti (white-label) · **Endpoint:** `/api/v1/mobile/bootstrap`, `/api/v1/mobile/ota-channels`
- **Sebagai** Pengurus Yayasan besar, **saya ingin** memiliki aplikasi Android dan iOS dengan nama, logo, dan warna khas Yayasan kami sendiri di Play Store dan App Store, **sehingga** kepercayaan wali santri dan citra institusi meningkat.
- **Kriteria Penerimaan:**
  1. Konfigurasi *tenant branding* menghasilkan build aplikasi Expo (`.aab` dan `.ipa`) yang menggunakan ikon, *splash screen*, skema warna, dan `bundleIdentifier`/`package` khusus milik Yayasan tersebut.
  2. Aplikasi terkunci langsung ke ruang kerja Yayasan pemesan tanpa menampilkan pemilih tenant milik organisasi lain.

### US-104: Lembaga Mandiri atau Terkelola Yayasan (`STANDALONE`, `MANAGED`)
- **Modul:** inti (organisasi) · **Endpoint:** `/api/v1/institutions`, `/api/v1/institutions/{institution_id}/capabilities`
- **Sebagai** Admin Lembaga dan Admin Yayasan, **kami ingin** Lembaga dapat berdiri sendiri sebagai instalasi mandiri atau berada di bawah Yayasan dengan mode Terkelola, **sehingga** tata kelola sesuai kondisi organisasi.
- **Kriteria Penerimaan:**
  1. Lembaga `STANDALONE` beroperasi penuh tanpa entitas Yayasan.
  2. Penggabungan dan pelepasan (*detach*) memerlukan persetujuan dua belah pihak tanpa menghilangkan histori data.

---

## Epik 2: HR Suite (*Recruitment*, *Employees*, *Time Off*, *Payroll*, *Appraisals*)

### US-201: Melacak Kandidat di *Recruitment* hingga Konversi Menjadi *Employees* (GTK)
- **Modul:** `recruitment` · **Endpoint:** `/api/v1/recruitment`, `/api/v1/recruitment/{id}/convert`
- **Sebagai** Staf SDM, **saya ingin** mengelola pelamar guru/staf pada papan tahapan seleksi dan mengubah kandidat diterima langsung menjadi data GTK, **sehingga** proses rekrutmen hingga penerbitan SK berjalan tersambung.
- **Kriteria Penerimaan:**
  1. Lowongan kerja yang dipublikasikan otomatis tayang di halaman karir jika modul `Website` aktif.
  2. Klik tombol `Jadikan Pegawai/GTK` pada pelamar berstatus *Hired* menyalin biodata dan lampiran ijazah ke formulir `Employees`, lalu menjalankan validasi wajib (NIK, minimal pendidikan SD + pendidikan terakhir) dan alur SK sesuai mode lembaga.

### US-202: Pengelolaan Kuota Cuti & Izin di *Time Off*
- **Modul:** `time_off` · **Endpoint:** `/api/v1/time_off`, `/api/v1/portal/time_off/requests`
- **Sebagai** GTK/Pegawai, **saya ingin** melihat sisa kuota cuti tahunan saya dan mengajukan permohonan cuti dari Web atau Mobile, **sehingga** jadwal ketidakhadiran saya tercatat resmi di presensi dan penggajian.
- **Kriteria Penerimaan:**
  1. Sistem memvalidasi sisa saldo alokasi cuti sebelum mengizinkan pengiriman permohonan berkuota.
  2. Setelah disetujui atasan, tanggal terkait ditandai di kalender tim dan dikecualikan dari potongan Alpa pada modul `Attendance` & `Payroll`.

### US-203: Penggajian Otomatis & Biaya Pemberi Kerja di *Payroll*
- **Modul:** `payroll` · **Endpoint:** `/api/v1/payroll`, `/api/v1/payroll/payslips`
- **Sebagai** Bendahara/SDM, **saya ingin** men-generate slip gaji kolektif yang menghitung gaji pokok, jam mengajar valid, potongan, serta beban BPJS/pajak pemberi kerja, **sehingga** penggajian akurat dan langsung terjurnal ke `Accounting`.
- **Kriteria Penerimaan:**
  1. Perhitungan *batch* gaji menggabungkan struktur gaji pegawai, data `Attendance`, `Time Off`, serta *reimbursement* `Expenses` yang belum dibayar.
  2. Slip gaji memisahkan komponen penerimaan bersih pegawai dan *employer costs* untuk laporan beban SDM di `Accounting`.

### US-204: Evaluasi Kinerja & Supervisi di *Appraisals*
- **Modul:** `appraisals` · **Endpoint:** `/api/v1/appraisals/cycles`
- **Sebagai** Kepala Lembaga, **saya ingin** menjalankan siklus penilaian kinerja semesteran bagi seluruh guru dan staf, **sehingga** hasil supervisi mengajar dan capaian KPI terdokumentasi rapi.
- **Kriteria Penerimaan:**
  1. Admin dapat membuat templat formulir penilaian sesuai peran (misal instrumen supervisi pedagogik untuk Guru/Dosen dan KPI layanan untuk Tendik).
  2. Pegawai mengisi evaluasi mandiri terlebih dahulu sebelum dinilai dan difinalisasi oleh atasan dalam pertemuan evaluasi.

---

## Epik 3: Governance Suite (*Approvals* & *Sign*)

### US-301: Membuat Permohonan & Validasi Berjenjang di *Approvals*
- **Modul:** `approvals` · **Endpoint:** `/api/v1/approvals`
- **Sebagai** staf atau kepala unit, **saya ingin** mengajukan permohonan resmi (pengadaan barang, pencairan dana acara, atau pengangkatan GTK ke Yayasan) melalui kategori persetujuan terstruktur, **sehingga** setiap keputusan memiliki jejak otorisasi jelas.
- **Kriteria Penerimaan:**
  1. Admin dapat mengonfigurasi jenis permohonan beserta kolom wajib (nominal, lampiran, tanggal, daftar barang) dan daftar *approver* berurutan/paralel.
  2. Pemberi persetujuan menerima notifikasi dan dapat menyetujui, menolak, atau meminta revisi disertai komentar.

### US-302: Tanda Tangan Elektronik Dokumen PDF di *Sign*
- **Modul:** `letters`, `sign` · **Endpoint:** `/api/v1/letters/{id}/sign`, `/api/v1/public/verify/{id}`
- **Sebagai** Ketua Yayasan atau Kepala Lembaga, **saya ingin** menandatangani SK, kontrak kerja, dan MoU secara elektronik langsung di layar, **sehingga** dokumen sah terbit dalam hitungan menit tanpa cetak kertas.
- **Kriteria Penerimaan:**
  1. Pengirim dokumen dapat menempatkan kolom tanda tangan, paraf, nama, dan tanggal pada posisi koordinat halaman PDF bagi setiap pihak penanda tangan.
  2. Setelah seluruh pihak menandatangani, sistem menghasilkan PDF tersegel SHA-256 lengkap dengan lembar log audit (waktu UTC, akun/email, IP) dan QR Code verifikasi publik.

---

## Epik 4: Finance & Operations Suite (*Invoicing*, *Expenses*, *Accounting*, *POS*, *Inventory*)

### US-401: Klaim Pengeluaran Pegawai di *Expenses*
- **Modul:** `expenses` · **Endpoint:** `/api/v1/expenses`, `/api/v1/expenses/{id}/pay`
- **Sebagai** pegawai yang membeli perlengkapan kegiatan lembaga dengan uang pribadi, **saya ingin** mengunggah foto nota dan mengajukan klaim penggantian di modul `Expenses`, **sehingga** dana saya diganti dengan transparan.
- **Kriteria Penerimaan:**
  1. Pengguna menginput tanggal, kategori beban, nominal, dan unggahan foto/PDF bukti pembayaran.
  2. Setelah disetujui manajer dan divalidasi bendahara, klaim dapat dibayar langsung via transfer kas atau dimasukkan ke periode `Payroll` berikutnya, serta otomatis membentuk jurnal beban di `Accounting`.

### US-402: Manajemen Stok Multi-Gudang di *Inventory* & Integrasi Kasir *POS*
- **Modul:** `inventory`, `pos` · **Endpoint:** `/api/v1/inventory/items`, `/api/v1/pos`
- **Sebagai** pengelola koperasi dan logistik pondok, **saya ingin** melacak stok barang di gudang koperasi maupun dapur asrama serta memotong stok otomatis saat terjual di kasir `POS`, **sehingga** persediaan selalu akurat.
- **Kriteria Penerimaan:**
  1. Mendukung pembuatan beberapa gudang/lokasi per lembaga, penerimaan barang masuk, transfer internal, dan penyesuaian stok opname.
  2. Penjualan produk fisik di `POS` (baik dibayar tunai, QRIS, maupun tap kartu RFID Dompet Santri dengan validasi limit harian) otomatis mengurangi saldo stok lokasi kasir terkait.

### US-403: Tagihan *Single Invoice* di *Invoicing* & Laporan *Accounting* (ISAK 35)
- **Modul:** `invoicing`, `accounting` · **Endpoint:** `/api/v1/invoicing`, `/api/v1/accounting/accounts`
- **Sebagai** Bendahara Yayasan dan Wali Santri, **kami ingin** tagihan lintas unit dapat dibayar sekaligus dan otomatis membukukan jurnal sesuai standar akuntansi nirlaba ISAK 35, **sehingga** orang tua terbantu dan laporan keuangan siap diaudit.
- **Kriteria Penerimaan:**
  1. Pembayaran VA/QRIS pada `Invoicing` otomatis melunasi piutang dan memecah alokasi kas ke unit Lembaga terkait.
  2. Modul `Accounting` menyajikan Neraca/Posisi Keuangan, Laporan Aktivitas (aset neto dengan/tanpa pembatasan), Arus Kas, dan rekonsiliasi mutasi bank.

---

## Epik 5: Web, Content, Learning, & Education Suite (*Website*, *Blog*, *E-Learning*, *Academic*, *Boarding*)

### US-501: Membangun Situs Profil & Artikel di *Website* + *Blog*
- **Modul:** `website`, `blog` · **Endpoint:** `/api/v1/public/websites`, `/api/v1/blog/posts`
- **Sebagai** tim humas lembaga, **saya ingin** menyusun halaman profil institusi dan menerbitkan berita kegiatan melalui editor blok visual, **sehingga** publik dan calon pendaftar mendapatkan informasi resmi terkini.
- **Kriteria Penerimaan:**
  1. Halaman `Website` otomatis menyambungkan menu PPDB (jika modul `Students` aktif), menu Karir (jika `Recruitment` aktif), dan Katalog Kelas (jika `E-Learning` aktif).
  2. Artikel `Blog` menghasilkan URL ramah SEO, *sitemap.xml*, dan metadata OpenGraph otomatis.

### US-502: Menyelenggarakan Kelas Daring & Kuis di *E-Learning*
- **Modul:** `elearning` · **Endpoint:** `/api/v1/elearning/courses`
- **Sebagai** Guru/Dosen/Instruktur Kursus, **saya ingin** menyusun kurikulum materi video/dokumen dan kuis evaluasi di `E-Learning`, **sehingga** peserta didik dapat belajar mandiri dan memperoleh sertifikat saat tuntas.
- **Kriteria Penerimaan:**
  1. Peserta dapat memantau persentase ketuntasan modul, mengerjakan kuis pilihan ganda/esai, dan mengunduh E-Sertifikat otomatis setelah melampaui nilai batas kelulusan.

### US-503: PPDB Hibrida (Tersentral Yayasan dengan Pilihan Cadangan vs Terpisah Lembaga)
- **Modul:** `students` (PPDB) · **Endpoint:** `/api/v1/students/ppdb-waves`, `/api/v1/students/ppdb-applications`
- **Sebagai** Panitia PPDB Yayasan maupun Admin Lembaga, **kami ingin** dapat menyelenggarakan gelombang penerimaan secara tersentral di Yayasan (mendukung bundling Pondok+SMP serta Pilihan 1 & Pilihan 2 cadangan) ataupun terpisah penuh di tiap Lembaga, **sehingga** kebijakan seleksi setiap unit tetap terjaga.
- **Kriteria Penerimaan:**
  1. Gelombang dapat diatur berlingkup `FOUNDATION_CENTRALIZED` atau `INSTITUTION_STANDALONE`.
  2. Jika peserta tidak lulus pada Pilihan 1 di gelombang tersentral, berkas otomatis berpindah ke antrean seleksi unit/jurusan Pilihan 2 tanpa perlu mengisi formulir ulang.
  3. Tes seleksi tulis dapat dihubungkan langsung ke kuis berwaktu di modul `E-Learning`.

### US-504: Menjalankan Multi-Kurikulum & Penilaian Terintegrasi Remedial *E-Learning*
- **Modul:** `academic` · **Endpoint:** `/api/v1/academic/curricula`, `/api/v1/academic/grade-components`
- **Sebagai** Wakil Kepala Bidang Kurikulum dan Guru/Dosen, **saya ingin** menerapkan kurikulum berbeda antar tingkat/program (misal Kurikulum Merdeka + K13 + Tahfidz/Cambridge) serta menautkan komponen penilaian ke kuis/remedial `E-Learning`, **sehingga** penilaian terekam otomatis dan remedial tertangani sistematis.
- **Kriteria Penerimaan:**
  1. Setiap Rombel/Program dapat memilih preset kurikulum sendiri atau kurikulum kustom.
  2. Nilai kuis/tugas dari `E-Learning` mengalir otomatis ke buku nilai; peserta di bawah KKTP/KKM dapat ditugaskan kuis remedial di `E-Learning`, dan nilai akhir dihitung sesuai aturan lembaga (`Tertinggi` / `Batas KKM` / `Rata-rata`) dengan tetap menyimpan nilai asli.

### US-505: Layanan Bimbingan Konseling (BK) Kolaboratif
- **Modul:** `counseling` · **Endpoint:** `/api/v1/counseling/cases`
- **Sebagai** Guru BK, Wali Kelas, dan Kepala Lembaga, **kami ingin** menerima peringatan dini siswa berisiko, mencatat sesi konseling, minat-bakat, *home visit*, serta menerbitkan panggilan orang tua secara kolaboratif, **sehingga** pendampingan siswa/santri tepat sasaran.
- **Kriteria Penerimaan:**
  1. Siswa/santri dapat memesan jadwal konseling, dan sistem otomatis menandai siswa dengan alpa beruntun atau poin pelanggaran tinggi.
  2. Catatan konseling dapat dibaca bersama oleh Guru BK, Wali Kelas/Musyrif, dan Kepala Lembaga, namun tidak muncul di Portal Orang Tua kecuali bagian yang ditandai `Bagikan ke Orang Tua`.

### US-506: Multi-Rapor Adaptif, Pengesahan *Sign*, & Kebijakan Akses Rapor Digital
- **Modul:** `academic` (rapor) · **Endpoint:** `/api/v1/academic/report-cards`, `/api/v1/academic/report-periods`
- **Sebagai** Kepala Lembaga dan Wali Kelas, **kami ingin** menerbitkan beberapa format rapor dalam 1 semester (Rapor Akademik, Rapor P5, Rapor Tahfidz/PAUD/KHS) dengan templat kustom, tanda tangan `Sign`, serta kontrol syarat akses & dispensasi, **sehingga** distribusi rapor tertib dan tepercaya.
- **Kriteria Penerimaan:**
  1. Satu peserta didik dapat menerima multi-rapor sesuai kurikulumnya, tersegel QR/`Sign`.
  2. Jika syarat akses rapor digital diaktifkan, Kepala Lembaga/Bendahara dapat memberikan **Dispensasi Manual** per peserta didik agar rapor tetap terbuka bagi penerima beasiswa atau peserta dengan kesepakatan cicilan.

### US-507: Akademik Pelengkap (Ekskul/SKPI, PKL/Khidmah, Skripsi/Risalah, & Jadwal Lintas Unit)
- **Modul:** `student_affairs`, `students` · **Endpoint:** `/api/v1/student_affairs/discipline-points`, `/api/v1/students`
- **Sebagai** pengelola akademik di SMK, Pesantren, Perguruan Tinggi, dan Yayasan multi-unit, **saya ingin** mengelola nilai Ekskul/SKPI, logbook PKL/Pengabdian, bimbingan Skripsi/Risalah, serta penjadwalan anti-bentrok lintas unit Yayasan, **sehingga** tidak ada tumpang tindih operasional.
- **Kriteria Penerimaan:**
  1. Nilai Ekskul otomatis tercantum di Rapor/SKPI; peserta PKL/Khidmah dapat mengisi *logbook* harian dari Web/Mobile; jadwal guru yang mengajar di 2 unit Yayasan otomatis diblokir jika jamnya berbenturan.
