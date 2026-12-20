# Persona Pengguna (User Personas) - Edutren

Dokumen ini mendefinisikan sembilan profil pengguna utama Edutren yang mencerminkan penggunaan ekosistem modul ERP bergaya Odoo dan vertikal pendidikan/kepesantrenan, baik melalui **Desktop Web Browser (Gratis)** maupun **Aplikasi Mobile Android & iOS** (resmi gratis; *Custom Branding* berbayar).

---

## 1. H. Fauzan (52 Tahun) - Ketua / Sekretaris Umum Yayasan Terpadu
- **Konteks:** Yayasan menaungi Pondok Pesantren, MTs, MA, dan Ma'had Aly; membeli *Custom Branding Mobile App* (white-label, berbayar) atas nama Yayasan.
- **Modul Utama:** `Approvals`, `Sign`, `Accounting` (Konsolidasi), `Employees`, `Appraisals`.
- **Perangkat:** Smartphone iOS (aplikasi mobile berlogo Yayasan) & Laptop.
- **Kebutuhan Utama:** Menyetujui permohonan anggaran/pengadaan di `Approvals` dan membubuhkan tanda tangan elektronik pada SK pengangkatan guru di `Sign` langsung dari ponsel tanpa menunggu tumpukan map kertas di meja kantor.

---

## 2. Ibu Ratna (34 Tahun) - Manajer SDM & Kepala Tata Usaha
- **Konteks:** Mengelola rekrutmen guru/staf baru, administrasi kepegawaian, cuti, evaluasi kinerja, dan buku induk kesiswaan.
- **Modul Utama:** `Recruitment`, `Employees`, `Time Off`, `Appraisals`, `Students & Admissions`, `Sign`.
- **Perangkat:** Desktop Web Browser di ruang kantor (penggunaan intensif harian).
- **Kebutuhan Utama:** Memantau pelamar kerja dari situs karir di papan kanban `Recruitment`, mengubah kandidat lulus menjadi profil GTK di `Employees` tanpa ketik ulang, memantau kuota cuti tahunan di `Time Off`, dan menjadwalkan supervisi semesteran di `Appraisals`.

---

## 3. Ibu Nadia (38 Tahun) - Kepala Keuangan & Akuntan Yayasan/Lembaga
- **Konteks:** Bertanggung jawab atas penagihan biaya pendidikan, verifikasi klaim pengeluaran staf, penggajian ratusan GTK, dan audit laporan tahunan.
- **Modul Utama:** `Invoicing`, `Expenses`, `Payroll`, `Accounting`.
- **Perangkat:** Desktop Web Browser layar lebar.
- **Kebutuhan Utama:** Pembayaran *Single Invoice* dari wali otomatis terekonsiliasi; klaim nota bensin/perjalanan dinas staf di `Expenses` rapi terdokumentasi; `Payroll` otomatis menghitung gaji pokok, jam hadir, dan BPJS (*employer costs*); serta seluruh transaksi menghasilkan laporan **ISAK 35** yang seimbang di `Accounting`.

---

## 4. Pak Ridwan (36 Tahun) - Manajer Koperasi, Kantin, & Logistik Asrama
- **Konteks:** Mengelola 4 kantin pondok, toko seragam/kitab koperasi, serta gudang beras/bahan pangan dapur umum pesantren.
- **Modul Utama:** `Inventory`, `Point of Sale (POS)`, `Approvals`.
- **Perangkat:** Desktop Web Browser (manajemen gudang) & Tablet Kasir (mode POS).
- **Kebutuhan Utama:** Melayani transaksi cepat santri dengan tap kartu RFID di `POS` (patuh pada limit jajan harian), memotong stok barang dagangan otomatis di `Inventory`, serta mengontrol keluar-masuk stok bahan baku dapur agar tidak terjadi selisih barang.

---

## 5. Ustadz Zaki (29 Tahun) - Kepala Pengasuhan & Musyrif Pondok Pesantren
- **Konteks:** Mengawasi kamar asrama (*sakan*), halaqah tahfidz, kedisiplinan santri, dan perizinan keluar-masuk gerbang.
- **Modul Utama:** `Boarding & Pesantren`, `Attendance`.
- **Perangkat:** Aplikasi Mobile Android.
- **Kebutuhan Utama:** Menginput setoran hafalan (*ziyadah*/*muraja'ah*) seusai halaqah, mengabsen kamar malam hari, dan menyetujui surat izin pulang santri ber-QR Code dari genggaman tangan.

---

## 6. Mas Dimas (31 Tahun) - Direktur Lembaga Kursus Mandiri (`STANDALONE`)
- **Konteks:** Mengelola lembaga kursus pemrograman & bahasa asing independen tanpa yayasan; memulai dari skema *Desktop Web Freemium* sebelum bertumbuh.
- **Modul Utama:** `Website`, `Blog`, `E-Learning`, `Academic` (*Batch*), `Invoicing`.
- **Perangkat:** Desktop Web Browser.
- **Kebutuhan Utama:** Memasang hanya 5 modul yang relevan bagi bisnis kursusnya (tanpa menu asrama atau SKS kampus), menjual kelas tatap muka maupun video mandiri lewat `Website` + `E-Learning`, menulis artikel pemasaran di `Blog`, dan menerbitkan sertifikat digital ber-QR otomatis.

---

## 7. Pak Hendra (41 Tahun) - Dosen & Guru Lintas Unit
- **Konteks:** Mengajar di SMA dan Perguruan Tinggi milik Yayasan yang sama, sekaligus menjadi Wali Santri di unit Pesantren.
- **Modul Utama:** `Attendance`, `Academic` (Rapor & KRS/KHS), `E-Learning`, `Time Off`, `Expenses`.
- **Perangkat:** Aplikasi Mobile Android & Laptop.
- **Kebutuhan Utama:** Melakukan presensi datang via kamera GPS di aplikasi mobile, mengunggah materi kuliah di `E-Learning`, menyetujui KRS mahasiswa bimbingan, memotret struk pembelian alat praktikum untuk klaim `Expenses`, lalu berpindah konteks memantau anaknya lewat *Context Switcher*.

---

## 8. Mbak Tari (26 Tahun) - Staf Humas & Publikasi Digital Lembaga
- **Konteks:** Mengelola citra publik sekolah/kampus, publikasi berita prestasi siswa, dan halaman informasi PPDB/PMB.
- **Modul Utama:** `Website`, `Blog`, `Students & Admissions` (PPDB Publik).
- **Perangkat:** Desktop Web Browser.
- **Kebutuhan Utama:** Memperbarui halaman pendaratan PPDB di modul `Website` tanpa perlu mengerti koding, serta menerbitkan liputan kegiatan di `Blog` yang langsung tampil rapi dan terindeks Google.

---

## 9. Ibu Dewi (39 Tahun) - Wali Murid / Wali Santri Multi-Anak
- **Konteks:** Memiliki dua anak di unit berbeda dalam satu Yayasan yang telah menyediakan aplikasi *Custom Branding Mobile App* resmi sekolah/pondok.
- **Modul Utama:** Portal Wali (`Invoicing`, `Boarding`, `Academic`, `Attendance`).
- **Perangkat:** Aplikasi Mobile Android/iOS beridentitas Yayasan (atau Browser Web).
- **Kebutuhan Utama:** Menerima *push notification* langsung di ponsel saat tagihan terbit, anak tap kehadiran, atau saldo dompet kantin menipis; membayar tagihan gabungan lewat QRIS/VA; dan mengunduh rapor/KHS digital.
