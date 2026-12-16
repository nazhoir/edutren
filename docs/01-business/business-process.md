# Proses Bisnis Utama (Business Process) - Edutren

Dokumen ini memetakan alur proses bisnis lintas modul pada platform Edutren, menunjukkan bagaimana modul-modul bergaya Odoo bekerja saling menyambung dengan modul pendidikan dan kepesantrenan pada konteks Yayasan maupun Lembaga.

---

## 1. Proses Aktivasi Modul & Onboarding Organisasi

1. **Pembuatan Ruang Kerja:** Pengguna mendaftarkan **Yayasan** atau **Lembaga Mandiri (`STANDALONE`)**, lalu memilih rumpun lembaga (`FORMAL`, `PESANTREN`, `NON_FORMAL`, atau `HIGHER_ED`).
2. **Pemilihan Modul di Katalog Aplikasi (*App Store Internal*):**
   - Sistem menyarankan paket modul sesuai rumpun, atau pengguna memilih sendiri modul yang diinginkan (contoh: LKP Kursus cukup memasang `Website`, `E-Learning`, dan `Invoicing`).
   - Jika suatu modul membutuhkan modul dasar lain (misal memasang `Payroll` membutuhkan `Employees`), sistem otomatis mengaktifkan modul prasyaratnya.
3. **Koneksi Yayasan-Lembaga Fleksibel:** Lembaga Mandiri yang sudah berjalan dapat dihubungkan ke Yayasan dengan persetujuan dua arah menggunakan mode `MANAGED` (terkelola pusat) atau `AFFILIATED` (otonom, Yayasan sebagai penghubung jejaring), maupun dilepas kembali.

---

## 2. Alur Siklus SDM Terpadu: *Recruitment* -> *Employees* -> *Approvals* -> *Sign* -> *Appraisals*

```mermaid
flowchart LR
    Web["Website Karir\n(Lowongan Publik)"] --> Rec["Recruitment\n(Seleksi & Microteaching)"]
    Rec -- "1-Klik Hired" --> Emp["Employees\n(Biodata NIK & Pendidikan)"]
    Emp -- "Mode MANAGED" --> App["Approvals\n(Validasi Jabatan Yayasan)"]
    App --> Sign["Sign\n(E-Signature SK & Kontrak)"]
    Emp -- "STANDALONE / AFFILIATED" --> Sign
    Sign --> Active["GTK / Staf Aktif"]
    Active --> TO["Time Off & Attendance"]
    Active --> Eva["Appraisals (KPI & Supervisi)"]
    TO --> Pay["Payroll (Slip Gaji & Biaya Kerja)"]
```

1. **Rekrutmen (*Recruitment* & *Website*):** Bagian SDM membuka lowongan Guru/Ustadz/Dosen/Staf yang tayang otomatis di halaman karir modul `Website`. Lamaran masuk ke papan tahapan seleksi hingga tahap *Diterima*.
2. **Konversi ke *Employees* & Validasi SK (*Approvals* + *Sign*):**
   - Kandidat terpilih dikonversi ke modul `Employees` lengkap dengan validasi biodata NIK dan minimal 2 jenjang pendidikan (SD + pendidikan terakhir beserta ijazah).
   - Pada Lembaga `MANAGED`, usulan jabatan/tugas masuk ke alur `Approvals` Yayasan. Setelah disetujui, draf SK dikirim melalui modul `Sign` untuk ditandatangani secara elektronik oleh pimpinan dan pegawai.
3. **Operasional SDM (*Time Off*, *Attendance*, *Appraisals*, *Expenses*, *Payroll*):**
   - Pegawai mengajukan izin/cuti melalui `Time Off` dan klaim biaya dinas/operasional melalui `Expenses` (divalidasi lewat alur `Approvals`).
   - Pimpinan melakukan evaluasi kinerja semesteran dan supervisi mengajar di modul `Appraisals`.
   - Setiap akhir periode, `Payroll` menarik rekap kehadiran `Attendance`, potongan/jatah `Time Off`, serta *reimbursement* `Expenses` yang disetujui untuk menerbitkan slip gaji dan menjurnal beban gaji + biaya pemberi kerja ke `Accounting`.

---

## 3. Alur Publikasi, PPDB Hibrida, Kurikulum, Penilaian, BK, & Rapor

### 3.1 PPDB Hibrida (Tersentral Yayasan vs Terpisah Lembaga)
1. **Pemasaran & Edukasi Publik (*Website* & *Blog*):** Lembaga membangun halaman profil, memublikasikan artikel prestasi/kajian di `Blog`, serta menampilkan daftar gelombang pendaftaran aktif.
2. **Pendaftaran Fleksibel (*Admissions*):**
   - **Mode Tersentral Yayasan:** Calon peserta mengisi 1 formulir induk NIK di portal Yayasan, dapat memilih **Paket Bundling** (contoh: Pondok Pesantren + SMP) atau **Pilihan 1 & Pilihan 2 Cadangan** lintas unit/jurusan. Jika tidak lolos Pilihan 1, berkas otomatis dialihkan ke antrean seleksi Pilihan 2.
   - **Mode Terpisah per Lembaga:** Setiap Lembaga (Mandiri, Afiliasi, maupun Terkelola yang diberi otonomi) membuka gelombang, kuota jalur (Zonasi/Prestasi/Afirmasi/Reguler/Batch), tes seleksi (dapat terhubung ke ujian CBT di `E-Learning`), dan daftar ulang secara independen.

### 3.2 Siklus Kurikulum, Penilaian <-> *E-Learning*, BK, & Rapor
```mermaid
flowchart LR
    Cur["1. Kurikulum Adaptif\n(Multi-Kurikulum per Rombel/Program)"] --> Sch["2. Penjadwalan\n(Anti-Bentrok Lintas Unit Yayasan)"]
    Sch --> Grd["3. Penilaian (Gradebook)\n<-> Sinkron Kuis & Remedial E-Learning"]
    Grd --> Rpt["4. Mesin Rapor Multi-Format\n(Akademik, P5, Tahfidz, PAUD, KHS)"]
    Ext["Ekskul/SKPI, PKL/Khidmah,\n& Sidang Skripsi/Risalah"] --> Rpt
    Rpt --> SignRpt["5. Pengesahan Sign (QR/SHA-256)\n& Rilis Portal Wali (+ Opsi Dispensasi)"]
    
    Att["Attendance & Disiplin/Ta'zir"] -. "Early Warning" .-> BK["Modul Bimbingan Konseling (BK)\n(Kolaborasi Guru BK, Wali Kelas, & Kepsek)"]
    Grd -. "Nilai Turun Drastis" .-> BK
```

- **Penilaian & Remedial Terintegrasi *E-Learning*:** Pengajar menautkan komponen nilai di buku nilai ke kuis/tugas `E-Learning`. Nilai yang berada di bawah KKTP/KKM dapat langsung memicu penugasan modul & kuis remedial di `E-Learning` khusus bagi peserta belum tuntas, lalu menyinkronkan nilai hasil remedial sesuai kebijakan lembaga.
- **Layanan Bimbingan Konseling (BK):** Menangani booking konseling mandiri peserta didik, peringatan dini otomatis dari absensi/disiplin/nilai, pemetaan minat-bakat & penjurusan, *home visit*, dan panggilan orang tua. Catatan konseling terbuka untuk kolaborasi internal antara Guru BK, Wali Kelas/Musyrif/Dosen PA, dan Kepala Lembaga.
- **Pengesahan & Rilis Rapor:** Satu peserta dapat menerima multi-rapor (Akademik + P5/P5RA + Kepesantrenan/Tahfidz) yang disahkan secara digital melalui modul `Sign` dan dirilis ke Portal Web/Mobile Wali mengikuti kebijakan syarat akses & dispensasi lembaga.

---

## 4. Alur Ritel, Logistik, & Cashless Asrama: *Inventory* <-> *POS* <-> *Accounting*

```mermaid
sequenceDiagram
    actor Gudang as Staf Logistik / Koperasi
    participant Inv as Modul Inventory
    participant POS as Modul Point of Sale
    participant Wallet as Dompet Santri / Pembayaran
    participant Acc as Modul Accounting

    Gudang->>Inv: Terima stok barang dari pemasok ke Gudang Koperasi / Kantin
    Inv->>Acc: Catat nilai persediaan masuk (jika valuasi otomatis aktif)
    Note over POS: Jam istirahat santri / siswa berbelanja
    POS->>Wallet: Tap Kartu RFID Santri (cek saldo & limit harian) / Bayar QRIS / Tunai
    Wallet-->>POS: Otorisasi pembayaran berhasil
    POS->>Inv: Potong stok barang secara otomatis dari lokasi toko terkait
    POS->>Acc: Rekap penutupan sesi kasir (Closing Session) -> Jurnal penjualan & HPP otomatis
```

Selain mendukung ritel koperasi/kantin, modul `Inventory` juga digunakan untuk mengelola stok bahan baku **Dapur Umum Pondok Pesantren** dan stok barang habis pakai/ATK sekolah yang pengeluarannya diminta staf melalui modul `Approvals`.

---

## 5. Alur Keuangan & Pelaporan Terpadu: *Invoicing*, *Expenses*, & *Accounting*

1. **Penagihan Terpadu (*Invoicing*):** Bendahara menerbitkan tagihan SPP/Syahriah/UKT. Bagi Wali yang memiliki beberapa anak di unit berbeda dalam Yayasan `MANAGED`, seluruh tagihan dapat dibayar dalam 1 transaksi **Single Invoice** (VA/QRIS), lalu sistem memecah alokasi kas ke unit masing-masing.
2. **Klaim Pengeluaran (*Expenses*):** Guru atau staf yang mengeluarkan dana talangan untuk kegiatan lembaga mengunggah foto struk di `Expenses` (melalui Web atau aplikasi Mobile). Setelah disetujui atasan dan bendahara, penggantian dana dicairkan dan otomatis terjurnal.
3. **Pembukuan & Konsolidasi (*Accounting*):** Seluruh transaksi dari `Invoicing`, `POS`, `Inventory`, `Expenses`, dan `Payroll` bermuara ke buku besar `Accounting` untuk menghasilkan laporan keuangan sesuai **ISAK 35** (untuk entitas pendidikan/yayasan nirlaba) maupun laporan laba-rugi unit usaha koperasi, lengkap dengan rekonsiliasi mutasi rekening bank.
