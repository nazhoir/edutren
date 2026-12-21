# Kebutuhan Fungsional (Functional Requirements) - Edutren

Dokumen ini mendefinisikan daftar lengkap kebutuhan fungsional sistem Edutren berbasis modul yang dapat dipilih sesuai kebutuhan (bergaya Odoo).

---

## 1. Inti Platform, Sistem Modular, & Lisensi UI (`FR-CORE` & `FR-MOD`)

| Kode | Kebutuhan Fungsional | Prioritas |
| :--- | :--- | :---: |
| **FR-CORE-01** | Sistem menyediakan login *Single Account* (Email/No HP), rotasi JWT + *Refresh Token*, *Context Switcher* lintas Yayasan/Lembaga/Wali, dan RBAC per modul. | P0 |
| **FR-CORE-02** | Pengguna dapat membuat ruang kerja **Yayasan** atau **Lembaga Mandiri (`STANDALONE`)**, memilih preset 4 rumpun lembaga, serta menempatkan Lembaga di bawah Yayasan dalam mode `MANAGED` (K-67; mode `AFFILIATED` ditiadakan). | P0 |
| **FR-MOD-01** | Sistem menyediakan katalog **Apps** di mana Admin Yayasan/Lembaga dapat mengaktifkan (*install*) atau menonaktifkan modul sesuai kebutuhan, lengkap dengan pengaktifan otomatis modul prasyarat (*dependency resolution*). | P0 |
| **FR-MOD-02** | Semua modul dan antarmuka web gratis tanpa kuota jumlah modul (K-67); pembuatan Yayasan/Lembaga memerlukan token lisensi gratis dari dashboard Edutren (`dash.edutren.com`). | P0 |
| **FR-MOD-03** | Aplikasi mobile resmi Android & iOS dapat dipakai semua ruang kerja tanpa langganan (K-67); backend hanya mengunci aplikasi *Custom Branding* ke merek pemiliknya (`X-Brand-App-Id`, BR-MOD-05). | P0 |
| **FR-MOD-04** | Sistem menyimpan profil konfigurasi **Custom Branding Mobile App** per Yayasan/Lembaga (nama aplikasi, logo, ikon, warna tema, *bundle ID*, dan *tenant lock*) untuk pembangkitan aplikasi *white-label* Android & iOS berbiaya tambahan. | P2 |

---

## 2. Rumpun Keuangan: *Invoicing*, *Accounting*, & *Expenses* (`FR-FIN`)

| Kode | Modul | Kebutuhan Fungsional | Prioritas |
| :--- | :---: | :--- | :---: |
| **FR-FIN-01** | `invoicing` | Pembuatan faktur & tagihan biaya pendidikan (SPP/Syahriah/UKT/Kursus), penjadwalan tagihan berulang (*recurring*), diskon/beasiswa, dan pembayaran loket maupun Payment Gateway (VA/QRIS). | P0 |
| **FR-FIN-02** | `invoicing` | Dukungan **Single Invoice** lintas unit Lembaga pada Yayasan `MANAGED` beserta alokasi otomatis pelunasan piutang (*Split Ledger*) ke kas masing-masing unit. | P1 |
| **FR-FIN-03** | `accounting` | Pembukuan *double-entry* penuh dengan Bagan Akun (COA) preset nirlaba **ISAK 35** & **SAK EP**, buku besar, neraca saldo, rekonsiliasi rekening bank, dan pelacakan penyusutan aset tetap. | P1 |
| **FR-FIN-04** | `accounting` | Penyusunan **RAPBS / RKAS** per sumber dana (SPP, BOS Reguler/Kinerja, BOP, Donasi), pelaporan **SPJ BOS** (pemetaan kode komponen juknis BOS, BKU, Buku Pembantu Kas/Bank/Pajak, bundel kuitansi/nota via `Sign`, serta ekspor format bantu **ARKAS** & **ERKAM**), dan konsolidasi ISAK 35 Yayasan. | P1 |
| **FR-FIN-05** | `expenses` | Pengajuan klaim pengeluaran operasional dan *reimbursement* pegawai disertai unggahan foto/PDF bukti nota, deteksi nota ganda, alur persetujuan, serta pencairan via kas langsung atau digabung ke `Payroll`. | P1 |
| **FR-FIN-06** | `wallet` | **Dompet Cashless, Tabungan, & Bayar Tagihan:** Manajemen dua kantong terpisah (**Dompet Belanja Cashless** berbatas harian & **Rekening Tabungan/Simpanan** ber-target/buku tabungan digital), otorisasi transaksi lapangan menggunakan **Kartu (RFID/QR)** maupun **Biometrik Sidik Jari**, serta pembayaran langsung & *auto-debit* tagihan `Invoicing` dan denda `library`. | P1 |

---

## 3. Rumpun Ritel, Logistik, & Aset: *Point of Sale*, *Inventory*, & *Assets* (`FR-OPS`)

| Kode | Modul | Kebutuhan Fungsional | Prioritas |
| :--- | :---: | :--- | :---: |
| **FR-OPS-01** | `pos` | Antarmuka kasir kantin, koperasi, dan toko kitab/seragam dengan manajemen sesi kasir (*open/close register*), cetak struk termal, dan antrean transaksi offline sementara. | P1 |
| **FR-OPS-02** | `pos` | Penerimaan pembayaran kasir melalui Tunai, QRIS, dan tap kartu **RFID Dompet Cashless Santri/Pegawai** dengan verifikasi PIN serta penegakan batas belanja harian otomatis. | P1 |
| **FR-OPS-03** | `inventory` | Pengelolaan katalog produk, kategori, barcode, multi-gudang/lokasi (Gudang Koperasi, Dapur Asrama, Gudang ATK), penerimaan pemasok, transfer internal antar-gudang, dan stok opname. | P1 |
| **FR-OPS-04** | `inventory` | Pengurangan stok barang fisik secara otomatis saat terjadi penjualan di `POS` atau pengeluaran barang dapur/ATK yang telah disetujui di `Approvals`, dilengkapi peringatan stok minimum. | P1 |
| **FR-OPS-05** | `assets` | Pencatatan inventaris aset tetap & sarpras ber-**QR Label** (terhubung penyusutan ke `Accounting`), pelaporan **Tiket Kerusakan / Pemeliharaan** dengan foto & status teknisi, serta **Peminjaman Aset & Ruang** anti-bentrok jadwal. | P1 |

---

## 4. Rumpun SDM / GTK: *Employees*, *Recruitment*, *Time Off*, *Payroll*, & *Appraisals* (`FR-HR`)

| Kode | Modul | Kebutuhan Fungsional | Prioritas |
| :--- | :---: | :--- | :---: |
| **FR-HR-01** | `employees` | Sentralisasi direktori pegawai & GTK berbasis Profil Induk NIK, validasi riwayat keluarga & minimal 2 jenjang pendidikan beserta unggahan ijazah (SD & SLTA+), kontrak, penugasan lintas unit, dan arsip SK. | P0 |
| **FR-HR-02** | `recruitment` | Manajemen lowongan kerja per jabatan/unit, papan kanban tahapan seleksi pelamar, penjadwalan tes/microteaching, penilaian pewawancara, dan konversi 1-klik pelamar diterima menjadi profil `Employees`. | P2 |
| **FR-HR-03** | `time_off` | Pengaturan jenis cuti & izin, alokasi kuota cuti tahunan (PTO) massal/individu, pengajuan & persetujuan cuti, kalender ketersediaan tim, serta sinkronisasi otomatis ke status `Attendance`. | P1 |
| **FR-HR-04** | `payroll` | Konfigurasi aturan komponen gaji, kalkulasi draf slip gaji otomatis (gaji pokok + jam mengajar valid dari `Attendance` + klaim `Expenses` - potongan), perhitungan *employer costs* (BPJS & pajak), slip PDF, dan jurnal ke `Accounting`. | P2 |
| **FR-HR-05** | `appraisals` | Siklus penilaian kinerja berkala pegawai & supervisi akademik pengajar menggunakan templat KPI/rubrik kustom, evaluasi mandiri, penilaian atasan, dan rekap skor historis. | P2 |

---

## 5. Rumpun Tata Kelola Digital: *Approvals* & *Sign* (`FR-GOV`)

| Kode | Modul | Kebutuhan Fungsional | Prioritas |
| :--- | :---: | :--- | :---: |
| **FR-GOV-01** | `approvals` | Pembuat jenis permohonan kustom (kolom dinamis, batas nominal minimal yang memicu persetujuan ekstra, urutan *approver* sekuensial/paralel) untuk SK GTK Yayasan, pengadaan, RAB, dan izin acara. | P0 |
| **FR-GOV-02** | `sign` | Pembuatan surat resmi & surat perizinan dari templat variabel berpenomoran otomatis, penempatan bidang tanda tangan PDF secara visual, pengiriman permohonan tanda tangan elektronik, segel SHA-256, dan QR verifikasi. | P1 |

---

## 6. Rumpun Web Publik, LMS, CBT, & e-Perpus (`FR-WEB`)

| Kode | Modul | Kebutuhan Fungsional | Prioritas |
| :--- | :---: | :--- | :---: |
| **FR-WEB-01** | `website` | Pembuat halaman situs publik Yayasan/Lembaga dengan blok tata letak, domain kustom, dan integrasi otomatis halaman PPDB, Karir (`Recruitment`), dan Katalog Kelas. | P2 |
| **FR-WEB-02** | `blog` | Manajemen artikel berita, pengumuman, dan kajian dengan editor teks kaya, kategori/tag, *sitemap.xml*, dan metadata SEO/OpenGraph. | P2 |
| **FR-WEB-03** | `elearning` | **LMS & E-Learning:** Ruang kelas harian per Rombel/Mapel (pengumuman kelas, materi terhubung ke *Modul Ajar*, pengumpulan tugas + rubrik), kursus daring mandiri, kuis remedial otomatis, dan E-Sertifikat. | P1 |
| **FR-WEB-04** | `cbt` | **CBT (Ujian Berbasis Komputer):** Bank soal multi-tipe lintas unit Yayasan, pengacakan, token sesi pengawas, anti-curang (tab/fullscreen, *Safe Exam Browser*, kunci layar Mobile), **Mode CBT Lokal LAN Offline-First**, **Berita Acara Ujian** bertanda tangan `Sign`, dan analisis butir soal. | P1 |
| **FR-WEB-05** | `library` | **e-Perpus:** Katalog buku fisik (ISBN, DDC, barcode eksemplar), sirkulasi peminjaman/pengembalian/denda otomatis (terhubung ke bebas pustaka rapor & `Invoicing`), serta **E-Book Reader** (PDF/EPUB). | P1 |

---

## 7. Rumpun Pendidikan, Kesiswaan, Industri, BK, & Kepesantrenan (`FR-EDU`)

| Kode | Modul | Kebutuhan Fungsional | Prioritas |
| :--- | :---: | :--- | :---: |
| **FR-EDU-01** | `students` | Buku induk peserta didik berbasis NIK, tautan akun Wali multi-anak, impor Excel tervalidasi, mutasi, direktori alumni, serta **Universal ID Card Studio** (editor *drag-and-drop* 2 sisi CR80/kustom untuk Kartu Pelajar/Santri/KTM/GTK/e-Perpus/CBT, cetak massal PDF/PVC, *E-Card*, penautan massal RFID, blokir otomatis kartu lama, & verifikasi QR publik). | P0 |
| **FR-EDU-02** | `students` | **PPDB Hibrida:** Mendukung gelombang **Tersentral Yayasan** (paket bundling lintas unit, Pilihan 1 & Pilihan 2 cadangan otomatis, biaya formulir gabungan) maupun **Terpisah per Lembaga**, lengkap dengan integrasi tes seleksi di modul `CBT`. | P1 |
| **FR-EDU-03** | `attendance` | Presensi harian, kegiatan asrama, serta **Absensi Wajah per Jam Pelajaran** berbasis *Server-Side AI Face Recognition* (mendukung *group photo* 1 foto kelas maupun scan tunggal), QR/RFID, GPS Selfie, dan *webhook* fingerprint. | P0 |
| **FR-EDU-04** | `academic` | **Multi-Level, Multi-Peminatan, Multi-Rombel, *Moving Class*, & Multi-Kurikulum:** Mendukung banyak tingkat/level, peminatan/jurusan/program khusus, banyak rombel induk + kelas lintas rombel (*Moving Class*), preset kurikulum & **Modul Ajar** (*satu mapel satu klik* + AI opsional + 1-klik terbit ke LMS). | P1 |
| **FR-EDU-05** | `academic` | **Jadwal Tanpa Bentrok & Guru Pengganti:** Anti-bentrok ruang/kelas/pengajar lintas unit Yayasan + rekomendasi **Guru Pengganti** otomatis saat cuti/izin (`Time Off`) yang mengalihkan honor jam mengajar ke `Payroll`. | P1 |
| **FR-EDU-06** | `academic` | **Assessment Engine & Mesin Rapor Multi-Format:** Multi-skala nilai, sinkronisasi kuis/remedial otomatis via LMS/`CBT`, multi-rapor + *Template Designer* + `Sign` + kebijakan syarat akses & **Dispensasi Manual**, serta Bimbingan Skripsi/Risalah. | P1 |
| **FR-EDU-07** | `counseling` | **Bimbingan Konseling (BK):** Booking jadwal konseling, peringatan dini otomatis, pemetaan minat-bakat & karir, *home visit*, SP & surat panggilan orang tua (akses kolaboratif Guru BK, Wali Kelas/Musyrif, & Kepala Lembaga). | P1 |
| **FR-EDU-08** | `student_affairs` | **Kesiswaan:** Buku poin pelanggaran & prestasi, penerbitan SP1-SP3 (`Sign`), ekstrakurikuler (masuk Rapor/SKPI), organisasi **OSIS / OPPM / BEM** (pengurus, proker, proposal/LPJ), dan **E-Voting Digital** (1 pemilih = 1 suara anonim, bilik suara QR/login). | P1 |
| **FR-EDU-09** | `industry` | **Hubungan Industri / DU-DI (SMK & PT):** Database mitra DU/DI & MoU (`Sign`), penempatan PKL/Magang/Khidmah, **Jurnal Harian PKL** (foto + GPS + validasi pembimbing industri via tautan ringan), nilai PKL, dan BKK (Bursa Kerja Khusus). | P1 |
| **FR-EDU-10** | `boarding` | Manajemen gedung/kamar asrama putra-putri terpisah, setoran Tahfidz (*Ziyadah*/*Muraja'ah*) & kitab, izin pulang ber-QR pos keamanan, Poskestren, Dompet Santri, serta ekspor templat Dapodik/EMIS. | P1 |
| **FR-EDU-11** | `industry` | **Validasi Data DU/DI & PKL:** Nama mitra dan nama pembimbing wajib diisi dan dibatasi panjangnya; nama mitra unik per ruang kerja (`IND_PARTNER_DUPLICATE`); tanggal selesai PKL harus setelah tanggal mulai (`IND_INVALID`); satu siswa tidak boleh memiliki dua penempatan PKL pada tanggal mulai yang sama; jurnal harian unik per tanggal. Rincian fitur ada di FR-EDU-09. |
| **FR-EDU-12** | `library` | **Validasi Katalog & Peminjaman e-Perpus:** Judul buku wajib diisi (maksimal 200 karakter); tahun terbit 1400–2200; ISBN unik per ruang kerja; barcode eksemplar wajib dan unik; eksemplar yang tidak tersedia tidak dapat dipinjam; peminjaman hanya dapat dikembalikan satu kali. |
| **FR-EDU-13** | `boarding` | **Validasi Asrama & Penempatan Santri:** Nama asrama wajib dan unik per ruang kerja; kapasitas asrama 1–500 dan tidak boleh dilampaui; satu santri hanya memiliki satu penempatan kamar aktif; setoran hafalan wajib mencantumkan surah; waktu izin pulang wajib format RFC 3339. Rincian fitur ada di FR-EDU-10. |

---

## 8. Rumpun Perguruan Tinggi & Ma'had Aly (`FR-PT`)

| Kode | Modul | Kebutuhan Fungsional | Prioritas |
| :--- | :---: | :--- | :---: |
| **FR-PT-01** | `siakad` | Manajemen struktur organisasi kampus **Multi-Fakultas -> Multi-Jurusan -> Multi-Program Studi/Konsentrasi** (D3/D4/S1/Profesi/S2/S3/Ma'had Aly) beserta pembatasan hak akses struktural (Rektor/Dekan/Kaprodi). | P1 |
| **FR-PT-02** | `siakad` | Siklus SIAKAD penuh: Kurikulum OBE/KKNI (CPL/CPMK/RPS/MBKM/RPL), Perwalian PA & KRS Online (+ validasi UKT & dispensasi), BAP perkuliahan, KHS (IPS/IPK), Yudisium, Wisuda, PISN Ijazah, dan SKPI. | P1 |
| **FR-PT-03** | `siakad` | Manajemen **Bimbingan Tugas Akhir** (Skripsi/Tesis/Disertasi/Risalah: judul, sempro, kartu bimbingan, cek kemiripan, sidang, auto-ingest Repository) serta **KKN & MBKM** (posko desa, DPL, logbook harian foto+GPS, penilaian). | P1 |
| **FR-PT-04** | `pddikti_connector` | **Konektor Neo Feeder PDDIKTI & EMIS Pendis:** Sinkronisasi WebService API dua arah (Pull & Push) melalui worker antrean + *Pre-Flight Validator* + dukungan *Local Bridge Agent* untuk server LAN/VPN kampus, disertai fallback Ekspor/Impor Excel/CSV. | P2 |
| **FR-PT-05** | `repository_journal` | **Institutional Repository** (OAI-PMH 2.0, Dublin Core, kontrol embargo bab, auto-ingest TA) dan **Portal Jurnal Ilmiah** native bergaya OJS (*double-blind peer review*, Issue/Volume, XML DOI Crossref) + konektor OJS eksternal. | P2 |
| **FR-PT-06** | `quality_assurance` | **SPMI Digital (PPEPP):** Manajemen dokumen kebijakan/standar mutu, pelaksanaan **AMI** (checklist auditor, temuan KTS/OB), tindak lanjut **PTK**, dan notulen **RTM**. | P2 |
| **FR-PT-07** | `quality_assurance` | **SPME / Akreditasi BAN-PT & LAM:** Penyusunan LED & LKPS dengan **Auto-Populasi Tabel LKPS** real-time dari SIAKAD, HR Dosen/NIDN, LPPM/Repository, & Accounting, simulasi skor akreditasi, dan gudang bukti fisik. | P2 |
| **FR-PT-08** | `lppm_activities` | Manajemen **LPPM** (Hibah Penelitian & PkM Dosen, monev, luaran HKI, rekap BKD SISTER) serta **Pelaporan Kegiatan Unit/Prodi/Ormawa** (Proposal -> `Approvals` -> `Accounting` -> LPJ & foto otomatis tertaut ke bukti SPMI). | P2 |
