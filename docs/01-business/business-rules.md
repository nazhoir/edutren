# Aturan Bisnis (Business Rules) - Edutren

Dokumen ini memuat aturan bisnis mengikat yang wajib ditegakkan oleh logika backend dan antarmuka Edutren. Setiap aturan diberi kode unik `BR-[DOMAIN]-[NOMOR]`.

---

## 1. Aturan Organisasi, Yayasan, & Lembaga (`BR-ORG`)

- **BR-ORG-01 (Kemandirian Entitas):** Sebuah Lembaga (`Institution`) wajib dapat dibuat dan dioperasikan penuh meskipun kolom relasi Yayasan (`foundation_id`) bernilai kosong (`STANDALONE`).
- **BR-ORG-02 (Dua Mode Tata Kelola, K-67):** Lembaga di bawah Yayasan berstatus `MANAGED` (terkelola oleh Yayasan). Lembaga tanpa Yayasan berstatus `STANDALONE`. Tidak ada mode lain.
- **BR-ORG-03 (Satu Instalasi Satu Ruang Kerja, K-67):** Satu instalasi Edutren melayani tepat satu ruang kerja: **satu Yayasan** (dengan lembaga di bawahnya tanpa batas) **atau satu Lembaga Mandiri**. Yayasan kedua, atau lembaga mandiri di instalasi Yayasan, ditolak. *(Menggantikan aturan lama "Persetujuan Dua Arah Saat Penggabungan" dalam satu instalasi.)*
- *BR-ORG-04 dihapus (K-67): mode `AFFILIATED` ditiadakan sehingga isolasi wewenang antar-lembaga tidak lagi berlaku. Kode ini tidak dirujuk oleh kode.*
- **BR-ORG-05 (Data Terikat Yayasan; Keluar Lewat Ekspor, K-67):** Pada instalasi Yayasan, seluruh data (termasuk data lembaga di bawahnya dan profil orang) terikat ke Yayasan. Lembaga yang keluar tidak membawa data secara langsung: Yayasan mengekspor arsip lembaga tersebut, lalu lembaga mengimpornya ke instalasi mandiri baru tanpa kehilangan histori transaksi keuangan, stok, kepegawaian, dan akademik.

---

## 2. Aturan Sistem Modular & Lisensi Antarmuka (`BR-MOD`)

- **BR-MOD-01 (Prasyarat Modul):** Modul hanya dapat diaktifkan bila prasyarat kerasnya (manifest `dependencies.requires`) sudah aktif; bila belum, aktivasi ditolak `MODULE_DEPENDENCY_MISSING` dengan daftar prasyarat yang harus dipasang lebih dulu. *(Aturan lama "aktifkan prasyarat otomatis" tidak lagi berlaku; perilaku kode sejak 2026-12-11.)*
- **BR-MOD-02 (Lepas-Pasang Modul, K-67):** Modul dapat dipasang dan dicopot bebas selama **belum punya data** di ruang kerja. Bila sudah ada data: **copot ditolak** (`MODULE_HAS_DATA`, menyebut jumlah data), tetapi **menonaktifkan tetap boleh** (menu disembunyikan, endpoint dinonaktifkan, tabel dan rekaman historis tidak dihapus). Copot baru boleh setelah data diarsipkan dan dihapus permanen. Menonaktifkan atau mencopot ditolak bila masih ada modul aktif lain yang bergantung padanya.
- **BR-MOD-03 (Semua Modul Gratis, K-67):** Seluruh modul dan antarmuka web gratis tanpa batas jumlah modul. Pembuatan Yayasan/Lembaga tetap memerlukan token lisensi **gratis** dari dashboard Edutren (`dash.edutren.com`). *(Skema One-App-Free dihapus.)*
- **BR-MOD-04 (Aplikasi Mobile Resmi Gratis, K-67):** Aplikasi native resmi **Mobile Android & iOS** dapat dipakai semua ruang kerja tanpa langganan. Yang berbayar adalah Edutren managed dan layanan tambahan aplikasi mobile (BR-MOD-05), sesuai `edutren-website/packages/data/pricing.json`.
- **BR-MOD-05 (Isolasi Tenant pada Custom Branding Mobile App):** Aplikasi *Custom Branding (White-Label)* yang dibangun khusus untuk suatu Yayasan atau Lembaga dikunci ke `tenant_brand_id` milik institusi tersebut sehingga halaman login dan katalog publik di dalamnya hanya menampilkan identitas dan unit milik institusi pemesan.

---

## 3. Aturan Identitas & Sumber Daya Manusia (`BR-IDN` & `BR-HR`)

- **BR-IDN-01 (Keunikan NIK dalam Lingkup Ruang Kerja):** Dalam satu Yayasan atau satu Lembaga Mandiri, satu NIK 16 digit hanya merepresentasikan satu entitas `Person` (Profil Induk) yang dipakai bersama oleh modul `Employees` dan `Students`.
- **BR-IDN-02 (Satu Akun, Banyak Peran, K-58/K-67):** Satu akun pengguna (`User`) dapat memegang banyak peran dan berpindah konteks antara Yayasan, lembaga-lembaga di bawahnya, dan Portal Wali/Siswa di instalasi yang sama menggunakan *Context Switcher* tanpa login ulang.
- **BR-IDN-03 (Pemilihan Ruang Kerja Tergantung Akses):** Pengguna hanya dapat berpindah ke konteks (`membership`) yang memang dimilikinya. Pada aplikasi mobile bermerek (white-label), ruang kerja tujuan wajib cocok dengan merek aplikasi (`core_mobile_brand_configs.brand_slug`); bila tidak, akses ditolak dengan kode `CONTEXT_NOT_ACCESSIBLE` atau `BRAND_TENANT_MISMATCH`.
- **BR-HR-01 (Kelengkapan Biodata & Pendidikan GTK pada *Employees*):** Setiap profil GTK wajib memiliki Nama, NIK, Tempat/Tanggal Lahir, Jenis Kelamin, Nama Pasangan (jika Kawin), serta minimal **2 riwayat pendidikan** (SD/MI + pendidikan terakhir) lengkap dengan Tahun Masuk (wajib jenjang kuliah), Tahun Lulus (semua jenjang), Nomor Ijazah (SLTA+), dan unggahan scan ijazah (wajib SD & SLTA+).
- **BR-HR-02 (Alur Persetujuan SK Berdasarkan Mode Lembaga):** Pada mode `MANAGED`, penambahan/penugasan GTK oleh Admin Lembaga wajib melewati persetujuan (`Approvals`) Yayasan sebelum SK diterbitkan dan berstatus `ACTIVE`. Pada Admin Yayasan langsung atau instalasi `STANDALONE`, SK dapat diterbitkan langsung.
- **BR-HR-03 (Validasi Kuota Cuti pada *Time Off*):** Pengajuan cuti bertipe berkuota (seperti Cuti Tahunan) tidak boleh disetujui melebihi sisa saldo alokasi cuti pegawai pada periode berjalan, kecuali jenis izin tanpa kuota/potong gaji yang diotorisasi SDM.
- **BR-HR-04 (Keterkaitan *Time Off*, *Attendance*, & *Payroll*):** Hari kerja di mana pegawai memiliki rekaman `Time Off` berstatus `APPROVED` otomatis dikecualikan dari status Alpa pada `Attendance`, dan perhitungan draf `Payroll` hanya menarik sesi mengajar/kehadiran tervalidasi hingga tanggal *cut-off* sebelum dikunci permanen saat slip gaji terbit.
- **BR-EMP-01 (NIK Pegawai Valid dan Nama Wajib):** Penerbitan profil pegawai menolak NIK yang bukan 16 digit angka (`INVALID_NIK`). Bila NIK belum terdaftar sebagai pengguna, nama wajib diisi (`NAME_REQUIRED`); bila sudah terdaftar, nama diambil dari profil induk.
- **BR-STU-01 (Identitas Siswa dan Wali):** NIK siswa wajib 16 digit angka (`INVALID_NIK`). Wali harus dipilih dari orang yang sudah terdaftar, atau dibuat dengan NIK 16 digit; wali tidak boleh kosong.
- **BR-ATT-01 (Geofence Absensi):** Bila lembaga memiliki koordinat dan radius, absensi berbasis lokasi ditolak (`OUTSIDE_GEOFENCE`) jika jarak pengguna dari lembaga melebihi radius yang ditetapkan.
- **BR-REC-01 (Konversi Pelamar ke Pegawai):** Pelamar hanya dapat dikonversi menjadi pegawai bila NIK-nya 16 digit angka (`CONVERSION_NIK_REQUIRED`) dan tanggal lahirnya terisi (`CONVERSION_BIRTH_DATE_REQUIRED`).

---

## 4. Aturan Tata Kelola Dokumen: *Approvals* & *Sign* (`BR-GOV`)

- **BR-GOV-01 (Urutan & Kuorum *Approvals*):** Permohonan pada modul `Approvals` (pengadaan, pencairan dana, klaim `Expenses`, SK) tidak dapat beralih ke status `APPROVED` sebelum seluruh pemberi persetujuan wajib (*required approvers*) pada setiap jenjang memberikan persetujuan sesuai urutan aturan kategori permohonan.
- **BR-GOV-02 (Integritas Dokumen Bertanda Tangan di *Sign*):** Begitu seluruh penanda tangan menyelesaikan tanda tangan elektronik pada suatu dokumen PDF di modul `Sign`, berkas final disegel dengan nilai hash kriptografis **SHA-256** dan dilarang dimodifikasi; pembatalan dokumen hanya dapat dilakukan dengan menerbitkan berita acara pencabutan tanpa menghapus jejak audit penandatanganan.

---

## 5. Aturan PPDB, Kurikulum, Penilaian, BK, Rapor, & Akademik (`BR-PPDB`, `BR-CUR`, `BR-GRD`, `BR-BK`, `BR-RPT`, `BR-SCH`)

- **BR-PPDB-01 (Hibrida Tersentral vs Terpisah):** Gelombang penerimaan (`Admission Wave`) dapat beroperasi pada lingkup Yayasan (`FOUNDATION_CENTRALIZED`) maupun lingkup Lembaga tunggal (`INSTITUTION_STANDALONE`) secara bersamaan; pada gelombang tersentral yang mengaktifkan Pilihan Cadangan, peserta yang berstatus `NOT_ACCEPTED` pada Pilihan 1 otomatis dipindahkan ke antrean evaluasi Pilihan 2 tanpa pendaftaran ulang.
- **BR-PPDB-02 (Otonomi Aktivasi Peserta Didik):** Aktivasi peserta didik yang lulus daftar ulang dilakukan oleh panitia/admin lembaga tujuan tanpa mewajibkan penerbitan SK Yayasan per siswa, sembari mencegah pendaftaran aktif ganda pada program reguler yang sama di unit yang sama.
- **BR-CUR-01 (Multi-Level, Multi-Peminatan, Multi-Rombel, & Multi-Kurikulum):** Satu Lembaga dapat memiliki banyak Level/Kelas, banyak Peminatan/Jurusan, dan banyak Rombel dengan kurikulum berbeda yang aktif bersamaan; satu peserta didik wajib berada pada tepat 1 Rombel Induk (`PRIMARY_HOMEROOM`) per periode aktif dan diizinkan mengikuti lebih dari 1 kelompok *Moving Class* / mapel pilihan (`ELECTIVE_MOVING_CLASS`).
- **BR-CARD-01 (Pencabutan Otomatis Saat Cetak Ulang / Kartu Hilang):** Setiap penerbitan kartu anggota baru atau cetak ulang (`card_version + 1`) wajib secara otomatis memblokir (`REVOKED`) token QR dan UID RFID milik kartu versi sebelumnya agar kartu yang hilang tidak dapat disalahgunakan di POS kantin, gerbang, maupun perpustakaan.
- **BR-CARD-02 (Privasi Halaman Verifikasi QR Kartu Publik):** Halaman verifikasi publik yang terbuka saat QR Code pada kartu anggota dipindai hanya boleh menampilkan status keaktifan, foto, nama, nomor induk lokal, lembaga/rombel/peminatan, dan masa berlaku; dilarang keras menampilkan NIK, nomor KK, nomor HP, atau alamat rumah.
- **BR-CUR-02 (Pemisahan Asrama & Struktur Rumpun):** Penempatan gedung/kamar asrama pada modul `Boarding` wajib memisahkan santri Putra dan Putri; pengisian KRS pada rumpun `HIGHER_ED` wajib mematuhi batas SKS berdasarkan IPS dan persetujuan Dosen PA.
- **BR-GRD-01 (Integrasi Penilaian & Remedial *E-Learning*):** Setiap perubahan nilai hasil remedial wajib mempertahankan nilai asli pada riwayat audit; nilai akhir komponen yang diremedial dihitung otomatis berdasarkan kebijakan lembaga (`HIGHEST_SCORE`, `CAPPED_AT_KKM`, atau `AVERAGE`), baik untuk input manual maupun sinkronisasi otomatis dari kuis remedial `E-Learning`.
- **BR-GRD-02 (Syarat Sertifikat *E-Learning* / Kursus):** Sertifikat kelulusan otomatis hanya diterbitkan apabila peserta mencapai 100% penyelesaian materi wajib dan melampaui ambang kelulusan ujian akhir.
- **BR-BK-01 (Visibilitas Kolaboratif & Batas Eksternal BK):** Seluruh catatan konseling pada modul `Counseling (BK)` dapat dibaca secara kolaboratif oleh Guru BK, Kepala Lembaga, dan Wali Kelas/Musyrif/Dosen PA pendamping peserta didik terkait, tetapi tertutup bagi guru umum lain dan hanya muncul di Portal/Mobile Orang Tua apabila secara eksplisit ditandai `share_with_guardian = true`.
- **BR-RPT-01 (Multi-Rapor & Syarat Akses dengan Dispensasi):** Satu peserta didik dalam satu periode dapat memiliki beberapa dokumen rapor berbeda sesuai kurikulum/program aktifnya. Apabila lembaga mengaktifkan gerbang syarat akses rapor digital (administrasi/keuangan), sistem wajib menyediakan mekanisme **Dispensasi Manual** oleh Kepala Lembaga atau Bendahara untuk membuka akses bagi peserta tertentu.
- **BR-SCH-01 (Anti-Bentrok Jadwal Pengajar Lintas Unit Yayasan):** Ketika seorang GTK ditugaskan pada lebih dari satu unit Lembaga di bawah Yayasan yang sama (berdasarkan `person_id` yang sama), mesin penjadwalan wajib memblokir pembuatan jadwal mengajar yang beririsan hari dan jamnya di seluruh unit Yayasan tersebut.
- **BR-SCH-02 (Pengalihan Honor Guru Pengganti):** Ketika sesi mengajar diisi oleh **Guru Pengganti (*Substitute Teacher*)** yang sah, catatan jam tatap muka valid untuk perhitungan honor di modul `Payroll` otomatis dialihkan dari guru yang berhalangan ke guru pengganti tersebut.
- **BR-CBT-01 (Kerahasiaan Paket Soal & Sinkronisasi Lokal LAN):** Pada Mode CBT Lokal LAN, paket soal yang diunduh ke node ruang ujian wajib terenkripsi dan hanya dapat dibuka menggunakan token sesi aktif yang dirilis pengawas; lembar jawaban peserta dilarang dapat diubah setelah Berita Acara Pelaksanaan Ujian ditandatangani (`Sign`).
- **BR-ATT-FACE-01 (Ambang Kecocokan & Konfirmasi *Group Photo*):** Pada Absensi Wajah per Jam Pelajaran berbasis *group photo*, wajah peserta dengan skor kemiripan (*cosine similarity*) di atas ambang kepercayaan langsung ditandai `Hadir`, sedangkan wajah dengan skor ambang batas meragukan ditandai `Perlu Konfirmasi Guru` agar tidak terjadi salah absen.
- **BR-VOTE-01 (Kerahasiaan & Satu Suara *E-Voting* OSIS/BEM):** Pada modul `Kesiswaan (E-Vote)`, setiap peserta didik aktif dalam daftar pemilih tetap (DPT) hanya boleh menggunakan hak pilih tepat satu kali (`has_voted = true`); tabel pencatatan pilihan suara (`vote_ballots`) wajib dipisahkan tanpa menyimpan `student_enrollment_id` guna menjamin asas rahasia (*secret ballot*).
- **BR-BOS-01 (Kepatuhan Sumber Dana & Bukti SPJ BOS):** Pengeluaran yang ditandai bersumber dari dana **BOS / BOP** wajib dipetakan ke kode komponen juknis BOS, melampirkan bukti kuitansi/foto nota, menghitung otomatis pemotongan pajak relevan (PPN/PPh bila berlaku), dan tidak boleh melebihi sisa pagu anggaran RAPBS/RKAS yang telah disetujui.
- **BR-LIB-01 (Integrasi Bebas Pustaka & Peminjaman Aset):** Peminjaman ruang/aset pada modul `Assets` memblokir reservasi waktu bentrok pada aset yang sama; pada modul `e-Perpus`, peserta dengan pinjaman buku belum kembali atau denda belum lunas dapat ditandai otomatis pada status **Bebas Pustaka** saat syarat rilis rapor/kelulusan diperiksa.
- **BR-PT-01 (Isolasi Ruang Lingkup Struktural Kampus):** Pada rumpun `HIGHER_ED`, hak akses pejabat struktural mengikuti pohon organisasi Multi-Fakultas -> Multi-Jurusan -> Multi-Prodi (Dekan hanya mengelola Prodi di Fakultasnya; Kaprodi hanya mengelola Prodi miliknya).
- **BR-PT-02 (Pre-Flight & Idempotensi Konektor Neo Feeder):** Setiap pengiriman (*Push*) data ke WebService Neo Feeder PDDIKTI / EMIS Pendis wajib lulus *Pre-Flight Validator* terlebih dahulu dan menyimpan `pddikti_uuid` hasil pemetaan agar pengiriman ulang tidak pernah menduplikasi data mahasiswa atau kelas kuliah.
- **BR-PT-03 (Auto-Ingest Repository & *Double-Blind Peer Review*):** Naskah final Skripsi/Tesis/Disertasi/Risalah yang lolos yudisium otomatis diterbitkan ke `Repository` dengan menghormati pengaturan embargo akses per bab; pada Portal Jurnal Ilmiah, identitas penulis dan identitas *reviewer* wajib disamarkan secara ketat selama tahap *double-blind peer review*.
- **BR-PT-04 (Penutupan Temuan AMI & Integritas Auto-Populasi LKPS):** Temuan Ketidaksesuaian (`KTS`) pada Audit Mutu Internal (`SPMI`) tidak dapat ditutup sebelum auditee mengunggah bukti Permintaan Tindakan Koreksi (`PTK`) dan diverifikasi oleh auditor; angka statistik hasil **Auto-Populasi LKPS (`SPME`)** wajib menyimpan *snapshot* tanggal penarikan dan sumber modulnya agar dapat diaudit asesor BAN-PT/LAM.

---

## 6. Aturan Keuangan, *Inventory*, *POS*, & *Expenses* (`BR-FIN` & `BR-OPS`)

- **BR-FIN-01 (Ketidakubahan Transaksi Keuangan):** Faktur `Invoicing`, transaksi `POS`, mutasi dompet santri, klaim `Expenses` yang telah dibayar, serta jurnal `Accounting` berstatus `POSTED` dilarang dihapus atau diubah nominalnya secara langsung; koreksi wajib menggunakan mekanisme *reversal* / *credit note* / jurnal balik.
- **BR-FIN-02 (Alokasi *Single Invoice* Lintas Unit):** Pembayaran satu kode tagihan gabungan pada Yayasan `MANAGED` wajib memecah pelunasan piutang dan penerimaan kas (*Split Ledger*) secara presisi ke buku masing-masing unit Lembaga.
- **BR-FIN-03 (Pemisahan Kantong Dompet Cashless vs Tabungan & Otorisasi Kartu/Sidik Jari pada `wallet`):**
  - Setiap peserta didik atau pegawai dapat memiliki dua kantong terpisah di modul `wallet`: **Dompet Belanja (`SPENDING_WALLET`)** dengan batas jajan harian untuk `POS`, serta **Rekening Tabungan (`SAVINGS_ACCOUNT`)** (tabungan rutin/target) yang tidak ikut terpotong oleh belanja kantin harian dan penarikannya memerlukan otorisasi bendahara/orang tua.
  - Otorisasi transaksi cashless di kasir `POS` maupun loket mendukung **Kartu (RFID/NFC + QR dari `id_cards`)** beserta PIN opsional **ATAU Biometrik Sidik Jari** (*fingerprint scanner* USB lokal) sehingga transaksi tetap berjalan aman meski kartu hilang/tertinggal. Pencocokan sidik jari dilakukan di perangkat pembaca; server hanya menyimpan hash ID pendaftaran dan menolak template maupun gambar sidik jari (K-68).
  - Saldo dompet maupun tabungan dapat digunakan untuk **melunasi tagihan `Invoicing`** (SPP/Syahriah/UKT/Denda Perpus), termasuk melalui mandat **Auto-Debit** bulanan yang disetujui wali.
- **BR-FIN-04 (Anti-Klaim Ganda pada *Expenses*):** Setiap pengajuan `Expenses` di atas ambang nominal wajib melampirkan berkas bukti nota; sistem mendeteksi hash berkas/nomor nota duplikat pada periode yang sama untuk memberi peringatan kepada pemeriksa sebelum pencairan disetujui.
- **BR-FIN-05 (Keseimbangan Buku Besar *Accounting*):** Setiap entri jurnal pada modul `Accounting` wajib memenuhi $\sum \text{Debit} = \sum \text{Kredit}$ menggunakan aritmetika bilangan bulat presisi pasti.
- **BR-OPS-01 (Pencegahan Stok Negatif *Inventory*):** Untuk barang bertipe *Storable Product* (barang fisik terkelola stok), mutasi keluar gudang atau penjualan di `POS` tidak mengizinkan stok jatuh ke bawah nol kecuali gudang tersebut secara eksplisit mengizinkan *backorder* stok sementara sebelum opname.
