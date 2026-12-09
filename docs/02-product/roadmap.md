# Peta Jalan Produk (Product Roadmap) - Postren

Peta jalan ini menyusun tahapan rilis Postren sebagai platform **Modular ERP + Pendidikan (ala Odoo)** di atas Desktop Web Browser (SvelteKit) serta Aplikasi Mobile Native Android & iOS (React Native / Expo).

---

## Diagram Tahapan Rilis

```mermaid
flowchart LR
    P1["Fase 1: Core Engine & Modul Fondasi Web\n(App Registry, Org, Employees, Students, Attendance, Invoicing, Approvals)"] --> P2["Fase 2: Finance, Operations, Pesantren, & Mobile App\n(Accounting, POS, Inventory, Expenses, Boarding, Postren Mobile iOS/Android)"]
    P2 --> P3["Fase 3: Full HR, Sign, Web/CMS, E-Learning, & PT\n(Recruitment, Time Off, Payroll, Appraisals, Sign, Website, Blog, E-Learning, KRS)"]
    P3 --> P4["Fase 4: White-Label Mobile Pipeline & Enterprise Scale\n(Otomasi EAS Custom Branding App, Ekspor Dapodik/EMIS/PDDIKTI, Analitik Lintas Tahun)"]
```

---

## Rincian Ruang Lingkup per Fase

### Fase 1: Core Modular Engine & Modul Fondasi (Desktop Web v0.1)
**Sasaran Utama:** Menghadirkan pondasi arsitektur pasang-lepas modul (*Apps Registry*) di Desktop Web Browser secara gratis (*Freemium / One-App-Free* & Community Self-Hosted) beserta modul operasional hari pertama.

- **Platform Core & Modular Engine:**
  - Autentikasi *Single Account*, *Context Switcher*, RBAC per modul, dan katalog **Apps** dengan resolusi dependensi otomatis.
  - Manajemen Yayasan & Lembaga (`STANDALONE`, `MANAGED`, `AFFILIATED`) serta preset 4 rumpun lembaga.
- **Modul Tahap 1:**
  - `Employees` : Profil Induk NIK, validasi pendidikan & ijazah, penugasan lintas unit, dan SK dasar.
  - `Approvals` : Mesin alur persetujuan dinamis (langsung dipakai untuk persetujuan SK GTK Yayasan & permohonan internal).
  - `Students & Admissions` : Buku induk peserta didik, impor Excel, dan PPDB/PSB dasar.
  - `Attendance` : Presensi harian manual, scan QR/RFID, dan jurnal sesi mengajar.
  - `Invoicing` : Tagihan biaya pendidikan/faktur, pembayaran loket, dan integrasi awal Payment Gateway (VA/QRIS).

---

### Fase 2: Ritel Logistik, Akuntansi, Kepesantrenan, & Peluncuran Mobile App (Android/iOS)
**Sasaran Utama:** Melengkapi putaran uang & stok di lingkungan sekolah/pondok serta membuka monetisasi **Postren Mobile App (Berbayar)**.

- **Modul Baru:**
  - `Accounting` : Buku besar *double-entry*, COA nirlaba **ISAK 35** & unit usaha, RAB, rekonsiliasi bank, dan konsolidasi Yayasan.
  - `Point of Sale (POS)` : Kasir kantin/koperasi dengan pembayaran tunai, QRIS, dan kartu RFID Dompet Santri (limit harian + *offline queue*).
  - `Inventory` : Manajemen stok multi-gudang (koperasi, dapur asrama, sarpras), stok opname, dan integrasi potong stok otomatis dari `POS`.
  - `Expenses` : Klaim pengeluaran & *reimbursement* pegawai lengkap dengan unggah foto nota dan pencairan ke `Accounting`.
  - `Boarding & Pesantren` + `Academic` (Formal & Kursus) : Asrama, setoran Tahfidz, izin pulang QR gerbang, E-Rapor sekolah, dan *Batch* kursus.
- **Peluncuran Aplikasi Mobile Resmi (`frontend/apps/mobile`):**
  - Aplikasi **React Native / Expo** untuk Android & iOS (berlangganan): Portal Wali Multi-Anak + *Single Invoice*, presensi kamera GPS pengajar, scan struk `Expenses`, klik `Approvals`, dan input Tahfidz/kamar asrama.

---

### Fase 3: Ekosistem SDM Lengkap, *Sign*, *Website/Blog*, *E-Learning*, & Perguruan Tinggi
**Sasaran Utama:** Menjadikan Postren suite ERP penuh setara pengalaman ekosistem Odoo bagi yayasan pendidikan, lembaga pelatihan, dan perguruan tinggi.

- **Modul Baru:**
  - `Recruitment` : Papan kanban rekrutmen kandidat hingga konversi 1-klik ke `Employees`.
  - `Time Off` : Alokasi jatah cuti tahunan (PTO), izin sakit/dinas, dan sinkronisasi kalender kehadiran.
  - `Payroll` : Kalkulasi otomatis slip gaji, jam mengajar, komponen *Expenses*, dan biaya pemberi kerja (*BPJS/PPh21*) ke jurnal `Accounting`.
  - `Appraisals` : Siklus evaluasi kinerja pegawai dan supervisi akademik pengajar.
  - `Sign` : Tanda tangan elektronik dokumen PDF (SK, kontrak kerja, MoU) bersegel SHA-256 & QR verifikasi.
  - `Website` & `Blog` : Pembuat situs web publik institusi tanpa koding (menyatu dengan PPDB & karir `Recruitment`) beserta publikasi berita/artikel ber-SEO.
  - `E-Learning` : LMS video, modul bacaan, kuis ujian, pelacakan progres, dan E-Sertifikat otomatis.
  - `Academic` (Perguruan Tinggi / Ma'had Aly) : Kurikulum SKS, bimbingan Dosen PA, KRS online, KHS, dan transkrip IPK.

---

### Fase 4: Pipeline *Custom Branding Mobile App* & Skala Enterprise
**Sasaran Utama:** Mengotomasi pengiriman aplikasi mobile beridentitas merek institusi (*White-Label*) dan kepatuhan pelaporan pemerintah skala besar.

- **Otomasi *Custom Branding Mobile App* (Add-on Berbayar Tambahan):**
  - Pipeline mandiri berbasis **Expo Config Plugins & EAS Build / Fastlane** yang membangkitkan aplikasi Android (`.aab`) dan iOS (`.ipa`) kustom per Yayasan/Lembaga (ikon, nama, warna tema, *push notification credentials*, dan penguncian domain tenant) untuk dipublikasikan ke Play Store & App Store milik institusi.
- **Kepatuhan Regulasi & Layanan Asrama Lanjut:**
  - Generator ekspor/impor tervalidasi untuk **Dapodik**, **EMIS Kemenag**, dan **Neo Feeder PDDIKTI**.
  - Modul Poskestren/UKS lanjutan dan analitik eksekutif lintas tahun ajaran Yayasan.
