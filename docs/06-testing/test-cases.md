# Skenario & Kasus Uji Utama (Test Cases) - Edutren

Dokumen ini memuat kasus uji inti untuk memverifikasi sistem modular ala Odoo, integrasi antar-modul ERP & Pendidikan, serta aturan pemakaian K-67: web dan mobile resmi gratis; berbayar: Edutren managed dan layanan tambahan aplikasi mobile (UI kustom, publikasi Play Store), sesuai `edutren-website/packages/data/pricing.json`.

---

## 1. Pengujian Sistem Modular & Lisensi Platform UI (`TC-MOD`)

| ID Kasus Uji | Rujukan | Skenario & Langkah Uji | Hasil yang Diharapkan |
| :--- | :--- | :--- | :--- |
| **TC-MOD-01** | `BR-MOD-01`, `FR-MOD-01` | Pada ruang kerja baru yang belum memasang modul SDM apa pun, Admin membuka menu **Apps** lalu mengklik `Pasang` pada modul `Payroll`. | Pemasangan ditolak `MODULE_DEPENDENCY_MISSING` dengan daftar prasyarat (`Employees`, dst.); setelah prasyarat dipasang, `Payroll` dapat diaktifkan. |
| **TC-MOD-02** | `BR-MOD-02`, `NFR-SEC-02` | Admin mencoba menonaktifkan modul `Employees` saat `Payroll` masih aktif; kemudian setelah `Payroll` dimatikan dan `Employees` dimatikan, klien mencoba memanggil `GET /api/v1/employees`. | Percobaan pertama ditolak karena `Payroll` masih bergantung pada `Employees`. Setelah keduanya dinonaktifkan, endpoint mengembalikan `403 MODULE_NOT_ENABLED`, sementara data historis di database tetap utuh. |
| **TC-MOD-03** | `BR-MOD-03`, `BR-MOD-04` | Ruang kerja tanpa langganan apa pun. Pengguna login via web (`X-Client-Platform: web`), lalu dengan akun yang sama di aplikasi Android resmi (`X-Client-Platform: android`, tanpa `X-Brand-App-Id`). | Kedua login berhasil penuh tanpa biaya dan tanpa gerbang langganan (K-67; `MOBILE_SUBSCRIPTION_REQUIRED` sudah dicabut). |
| **TC-MOD-05** | `BR-MOD-02` | Admin mencoba mencopot modul `Library` yang sudah punya data peminjaman, lalu mencopot modul `Courses` yang belum punya data. | `Library` ditolak `409 MODULE_HAS_DATA` dengan jumlah data, tetapi tetap dapat dinonaktifkan; `Courses` tercopot dan dapat dipasang ulang. Kode `MODULE_HAS_DATA` masih target (F2.01). |
| **TC-MOD-04** | `BR-MOD-05` | Aplikasi *Custom Branding* milik Yayasan Al-Hikmah (`X-Brand-App-Id: al-hikmah`) digunakan oleh pengguna untuk mencoba beralih konteks ke Lembaga Mandiri lain di luar Yayasan Al-Hikmah. | Backend menolak perpindahan konteks dengan `403 BRAND_TENANT_MISMATCH`; aplikasi *white-label* hanya mengizinkan ruang kerja milik Yayasan Al-Hikmah. |

---

## 2. Pengujian HR Suite, *Approvals*, & *Sign* (`TC-HR` & `TC-GOV`)

| ID Kasus Uji | Rujukan | Skenario & Langkah Uji | Hasil yang Diharapkan |
| :--- | :--- | :--- | :--- |
| **TC-HR-01** | `US-201`, `BR-HR-01` | Pelamar di modul `Recruitment` dipindah ke tahap *Hired* lalu diklik `Jadikan GTK`. Admin mencoba menyimpan tanpa melampirkan ijazah SD, lalu melengkapi ijazah SD + S1 pada Lembaga `MANAGED`. | Tanpa ijazah SD ditolak (`422`). Setelah lengkap, profil masuk ke `Employees` dan otomatis membuat tiket permohonan SK Yayasan di modul `Approvals`. |
| **TC-HR-02** | `BR-HR-03`, `BR-HR-04` | Pegawai dengan sisa kuota Cuti Tahunan 3 hari mengajukan 5 hari di `Time Off` (ditolak), lalu merevisi menjadi 2 hari dan disetujui. Bulan berakhir dan `Payroll` dijalankan. | Pengajuan 2 hari lolos; tanggal tersebut berstatus `Cuti Resmi` di `Attendance` (tidak memotong tunjangan alpa), dan `Payroll` menghasilkan slip gaji + jurnal *employer costs* (BPJS) yang akurat. |
| **TC-GOV-01** | `BR-GOV-01` | Permohonan pengadaan laptop senilai Rp25.000.000 diajukan di `Approvals` (kategori mewajibkan persetujuan Kepala Lembaga -> Bendahara Yayasan -> Ketua Yayasan secara berurutan). | Ketua Yayasan belum dapat menyetujui sebelum Kepala Lembaga dan Bendahara Yayasan memberikan persetujuan pada urutan sebelumnya. |
| **TC-GOV-02** | `BR-GOV-02`, `US-302` | Dokumen SK Yayasan ditandatangani elektronik oleh seluruh pihak di modul `Sign`. Pihak ketiga memindai QR Code pada PDF hasil unduhan, lalu diuji pula modifikasi 1 byte pada file PDF. | Halaman verifikasi QR menampilkan status `SAH & TERSEGEL` beserta hash SHA-256 dan log waktu/IP penanda tangan; file yang diubah 1 byte tidak cocok lagi dengan hash resmi yang tercatat. |

---

## 3. Pengujian Finance & Operations: *Invoicing*, *Expenses*, *POS*, *Inventory*, & *Accounting* (`TC-FIN` & `TC-OPS`)

| ID Kasus Uji | Rujukan | Skenario & Langkah Uji | Hasil yang Diharapkan |
| :--- | :--- | :--- | :--- |
| **TC-OPS-01** | `BR-OPS-01`, `FR-OPS-04` | Gudang Koperasi memiliki stok 10 pcs Seragam Batik. Kasir `POS` menjual 3 pcs dibayar menggunakan tap kartu RFID Santri (dengan modul `Inventory` & `Accounting` aktif). | Saldo dompet santri terpotong sesuai harga (patuh limit harian), stok di `Inventory` langsung berkurang menjadi 7 pcs, dan saat sesi kasir ditutup jurnal penjualan & HPP terbentuk seimbang di `Accounting`. |
| **TC-OPS-02** | `System Arch Hook` | Lembaga kecil hanya memasang modul `POS` tanpa memasang modul `Inventory` maupun `Accounting`, lalu memproses penjualan menu kantin. | Transaksi `POS` berhasil selesai bersih tanpa error ketergantungan ke tabel stok maupun buku besar. |
| **TC-FIN-01** | `BR-FIN-03`, `NFR-INT-02` | Dua kasir kantin men-tap transaksi Rp15.000 pada milidetik yang sama untuk santri yang sisa kuota jajan hariannya tinggal Rp20.000 (atau stok barang tinggal 1 unit). | Penguncian baris `FOR UPDATE` meloloskan tepat 1 transaksi dan menolak transaksi kedua tanpa pernah menghasilkan stok minus atau pelanggaran limit harian. |
| **TC-FIN-02** | `BR-FIN-04`, `US-401` | Guru mengunggah foto struk pembelian spidol yang sama dua kali dalam minggu yang sama pada modul `Expenses`. | Sistem mendeteksi kesamaan hash berkas/detail nota dan memunculkan peringatan klaim duplikat kepada pemeriksa sebelum disetujui. |
| **TC-FIN-03** | `BR-FIN-02`, `BR-FIN-05` | Wali membayar *Single Invoice* lintas unit (Pondok + SMP) melalui Virtual Account, lalu Bendahara menarik laporan keuangan konsolidasi **ISAK 35** di `Accounting`. | Pelunasan terpecah presisi ke buku kas Pondok dan SMP; Laporan Posisi Keuangan dan Laporan Aktivitas konsolidasi Yayasan tampil seimbang ($\sum \text{Debit} = \sum \text{Kredit}$). |
| **TC-FIN-04** | `BR-FIN-03`, `FR-FIN-06` | (a) Siswa lupa membawa kartu RFID lalu membayar di `POS` menggunakan **Sidik Jari** (saldo Dompet Rp20.000, saldo Tabungan Rp500.000); (b) Siswa mencoba belanja Rp30.000 di kantin; (c) Wali mengaktifkan *Auto-Debit* SPP Rp250.000 dari Rekening Tabungan saat jatuh tempo. | (a) Otorisasi sidik jari cocok dan memotong hanya kantong `SPENDING_WALLET`; (b) Belanja Rp30.000 ditolak karena tidak boleh mengambil saldo `SAVINGS_ACCOUNT`; (c) Pada tanggal jatuh tempo, *Auto-Debit* melunasi tagihan `Invoicing` dan mencatat jurnal kas otomatis. |

---

## 4. Pengujian *Website*, *Blog*, *E-Learning*, & Pendidikan 4 Rumpun (`TC-WEB` & `TC-EDU`)

| ID Kasus Uji | Rujukan | Skenario & Langkah Uji | Hasil yang Diharapkan |
| :--- | :--- | :--- | :--- |
| **TC-WEB-01** | `US-501`, `NFR-PERF-02` | Admin menerbitkan halaman beranda baru di `Website` dan artikel berita di `Blog`, serta membuka lowongan guru di `Recruitment`. | Halaman publik ter-render cepat via SSR lengkap dengan meta tag SEO, dan daftar lowongan aktif otomatis muncul pada halaman `/karir` situs lembaga. |
| **TC-WEB-02** | `BR-ACA-03`, `US-502` | Peserta menyelesaikan 100% modul video di `E-Learning`, mengerjakan kuis akhir dengan skor 85 (batas lulus 75), lalu mengklik unduh sertifikat. | Sistem menerbitkan E-Sertifikat PDF ber-QR verifikasi publik; peserta lain yang baru menyelesaikan 80% materi belum diizinkan mencetak sertifikat. |
| **TC-EDU-01** | `BR-PPDB-01`, `FR-EDU-02` | Pada gelombang **PPDB Tersentral Yayasan**, kandidat memilih Pilihan 1 (SMK Jurusan RPL) dan Pilihan 2 (SMA Reguler). Panitia SMK menetapkan status `NOT_ACCEPTED` untuk Pilihan 1. | Berkas kandidat otomatis berpindah ke antrean evaluasi Pilihan 2 (SMA Reguler) tanpa isi formulir ulang, sementara lembaga lain pada Yayasan yang memakai gelombang terpisah tetap berjalan independen. |
| **TC-EDU-02** | `BR-CUR-01`, `BR-GRD-01` | Satu SMP mengaktifkan Kurikulum Merdeka di Rombel 7A dan K13 di Rombel 9A secara bersamaan. Nilai kuis `E-Learning` siswa A adalah `60` (di bawah KKTP `75`); guru menugaskan kuis remedial `E-Learning` (siswa mendapat `88`, kebijakan lembaga `CAPPED_KKM`). | Kedua kurikulum beroperasi normal tanpa konflik; nilai asli `60` dan nilai remedial `88` tersimpan di riwayat audit, sedangkan nilai akhir komponen di buku nilai tercatat otomatis menjadi `75`. |
| **TC-EDU-03** | `BR-BK-01`, `FR-EDU-08` | Siswa mencatat 3 kali Alpa berturut-turut di `Attendance`; sistem memicu peringatan dini di modul `Counseling (BK)` dan Guru BK mencatat hasil sesi konseling (`share_with_guardian = false`). | Kepala Lembaga dan Wali Kelas dapat membaca catatan konseling secara kolaboratif; Guru Mapel umum tidak dapat mengaksesnya; Portal Orang Tua tidak menampilkan catatan tersebut sampai ditandai `Bagikan ke Orang Tua`. |
| **TC-EDU-04** | `BR-RPT-01`, `FR-EDU-06` | Lembaga mengaktifkan syarat akses rapor digital (cek tunggakan `Invoicing`), lalu Kepala Lembaga memberikan **Dispensasi Manual** bagi siswa penerima cicilan. Siswa yang sama memiliki Rapor Akademik + Rapor P5 + Rapor Tahfidz. | Ketiga format rapor tersegel QR/`Sign` langsung terbuka di Portal Web & Mobile Wali siswa yang mendapat dispensasi, sementara siswa lain yang belum memenuhi syarat tanpa dispensasi menampilkan status penundaan akses. |
| **TC-EDU-05** | `BR-SCH-01`, `BR-SCH-02` | Pak Hendra sudah dijadwalkan di SMP Yayasan Senin 08.00-09.30; Admin SMA mencoba menjadwalkan jam 09.00-10.30 (ditolak bentrok). Lalu Pak Hendra mengajukan cuti (`Time Off`) dan digantikan oleh Guru Pengganti. | Bentrok lintas unit ditolak (`409`); saat Guru Pengganti disetujui dan mengisi jurnal, jam mengajar valid di `Payroll` otomatis berpindah ke Guru Pengganti. |
| **TC-EDU-06** | `BR-CBT-01`, `FR-WEB-04` | Ujian CBT dijalankan menggunakan **Mode Lokal LAN** saat internet ruang lab sengaja diputus; peserta keluar tab browser 2 kali (tercatat *anti-cheat*), lalu Berita Acara ditandatangani pengawas (`Sign`) dan disinkronkan saat internet pulih. | Ujian berjalan lancar tanpa internet; log anti-curang dan jawaban tersinkron sempurna; setelah Berita Acara disegel `Sign`, lembar jawaban terkunci permanen. |
| **TC-EDU-07** | `BR-ATT-FACE-01`, `BR-VOTE-01` | (a) Guru mengambil 1 foto kelas (*group photo*) pada jam pelajaran; (b) Siswa memilih Ketua OSIS pada modul `Kesiswaan (E-Vote)` lalu mencoba memilih ulang; (c) Bendahara menginput pengeluaran BOS melebihi pagu RAPBS. | (a) Wajah cocok ditandai `Hadir` & skor ragu masuk konfirmasi guru; (b) Percobaan pilih kedua ditolak & kotak suara anonim tidak menyimpan ID siswa; (c) Pengeluaran BOS melebihi pagu RAPBS ditolak (`BR-BOS-01`). |
| **TC-EDU-08** | `BR-LIB-01`, `FR-OPS-05`, `FR-EDU-09` | (a) Dua staf meminjam Proyektor QR yang sama di jam beririsan pada modul `Assets`; (b) Siswa memiliki pinjaman buku terlambat di `e-Perpus`; (c) Siswa SMK mengirim Jurnal Harian PKL berfoto+GPS lalu pembimbing DU/DI memvalidasi via tautan ringan. | (a) Reservasi bentrok ditolak; (b) Status Bebas Pustaka otomatis `BELUM_BEBAS` dan denda terhitung; (c) Jurnal PKL terverifikasi langsung tanpa pembimbing industri perlu membuat akun internal. |
| **TC-EDU-09** | `BR-CUR-01`, `BR-CARD-01`, `BR-CARD-02` | (a) Siswa SMA Fase F ditempatkan ke 1 Rombel Induk (`XI-A`) + 2 kelas *Moving Class* peminatan (Informatika & Biologi), lalu dicoba dimasukkan ke Rombel Induk kedua (`XI-B`); (b) Kartu Santri dicetak ulang dari ID Card Studio akibat hilang, lalu kartu lama di-tap di POS Kantin & QR kartu baru dipindai publik. | (a) Keanggotaan 1 Rombel Induk + 2 *Moving Class* berhasil, sedangkan Rombel Induk kedua ditolak; (b) Kartu versi lama otomatis berstatus `REVOKED` (ditolak POS/gerbang), sedangkan halaman verifikasi QR kartu baru menampilkan status `AKTIF` tanpa membocorkan NIK/alamat. |
| **TC-PT-01** | `BR-PT-01`, `BR-PT-02` | (a) Kaprodi Teknik Informatika mencoba mengubah kurikulum Prodi Hukum pada Fakultas lain; (b) Operator PDDikti menjalankan `pre-flight-validate` lalu `sync/push` 200 KRS ke Neo Feeder (diuji pula pengiriman ulang). | (a) Ditolak dengan `403 Forbidden`; (b) Baris tanpa NIK/kode Prodi ditandai sebelum kirim, push pertama menyimpan `pddikti_uuid`, dan push ulang bersifat idempoten tanpa menduplikasi data (serta tersedia ekspor Excel fallback). |
| **TC-PT-02** | `BR-PT-03`, `FR-PT-05` | Mahasiswa dinyatakan lulus yudisium setelah mengunggah naskah final Skripsi (Bab 2-5 berstatus embargo internal); sementara seorang reviewer membuka naskah jurnal pada tahap *double-blind peer review*. | Skripsi otomatis terbit di `Repository` (terindeks via `/public/oai-pmh` Dublin Core) dengan hanya Bab 1 & Abstrak yang publik; reviewer jurnal hanya melihat naskah tanpa nama/afiliasi penulis. |
| **TC-PT-03** | `BR-PT-04`, `FR-PT-06..08` | (a) Auditee mencoba menutup temuan `KTS` pada AMI tanpa mengunggah bukti PTK; (b) Tim akreditasi menjalankan `auto-populate-lkps` Prodi S1; (c) Mahasiswa KKN mengirim logbook harian berfoto+GPS dan unit Prodi mengunggah LPJ kegiatan. | (a) Penutupan `KTS` ditolak sampai bukti PTK diverifikasi auditor; (b) Tabel LKPS terisi otomatis dari SIAKAD, HR Dosen/NIDN, LPPM, & Accounting lengkap dengan *snapshot* audit; (c) Logbook KKN & LPJ kegiatan langsung tertaut sebagai bukti fisik SPMI. |

---

## 5. Status Otomasi

Setiap kasus uji memiliki satu status: **Sebagian** (ada berkas uji yang menutup sebagian langkah) atau **Belum
diotomasi** (tugas penutup disebut). Tidak ada kasus yang berstatus lulus otomatis penuh saat dokumen ini ditulis.
Berkas uji yang disebut ada di `backend/tests/tenant/tests/`.

| ID | Status | Berkas uji atau tugas penutup |
|---|---|---|
| TC-MOD-01 | Belum diotomasi | F3.04 (dependensi saat pasang) |
| TC-MOD-02 | Sebagian | `crud_module_gate.rs` (403 `MODULE_NOT_ENABLED`); larangan copot modul berdependensi belum diuji |
| TC-MOD-03 | Belum diotomasi | F2.10 |
| TC-MOD-04 | Belum diotomasi | F2.10 (`BRAND_TENANT_MISMATCH` belum punya uji) |
| TC-MOD-05 | Belum diotomasi | F2.01 |
| TC-HR-01 | Belum diotomasi | F4.06 |
| TC-HR-02 | Sebagian | `time_off_scope.rs`, `payroll.rs`; langkah per langkah belum dipetakan |
| TC-GOV-01 | Sebagian | `crud_approval.rs`; urutan tahap belum diverifikasi |
| TC-GOV-02 | Belum diotomasi | F4.08 |
| TC-OPS-01 | Belum diotomasi | F4.07 |
| TC-OPS-02 | Belum diotomasi | F3.04 |
| TC-FIN-01 | Belum diotomasi | F4.07 (uji konkurensi belum ada) |
| TC-FIN-02 | Belum diotomasi | F4.07 (deteksi duplikat; `wp102_finance.rs` belum diverifikasi cakupannya) |
| TC-FIN-03 | Belum diotomasi | F4.07 |
| TC-FIN-04 | Sebagian | `billing.rs` (auto-debit); sidik jari dan pemisahan kantong belum diuji |
| TC-WEB-01 | Belum diotomasi | F5.02 |
| TC-WEB-02 | Belum diotomasi | F4.03 |
| TC-EDU-01 | Belum diotomasi | F4.04 (PPDB) |
| TC-EDU-02 | Belum diotomasi | F4.03 |
| TC-EDU-03 | Belum diotomasi | F4.04 |
| TC-EDU-04 | Belum diotomasi | F4.03 |
| TC-EDU-05 | Belum diotomasi | F4.02 |
| TC-EDU-06 | Belum diotomasi | F4.03 (CBT) |
| TC-EDU-07 | Belum diotomasi | F4.04 |
| TC-EDU-08 | Belum diotomasi | belum ditugaskan (perpustakaan) |
| TC-EDU-09 | Belum diotomasi | F4.02 |
| TC-PT-01 | Belum diotomasi | F4.09 |
| TC-PT-02 | Belum diotomasi | F4.09 |
| TC-PT-03 | Belum diotomasi | F4.09 |

