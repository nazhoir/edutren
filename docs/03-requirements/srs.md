# Software Requirements Specification (SRS) - Edutren

**Versi:** 2.0  
**Rujukan Dokumen:** [brd.md](../01-business/brd.md), [business-rules.md](../01-business/business-rules.md), [prd.md](../02-product/prd.md), [functional-requirements.md](./functional-requirements.md), [non-functional-requirements.md](./non-functional-requirements.md)  

---

## 1. Gambaran Konteks Ekosistem Sistem

Edutren melayani pengguna melalui dua saluran antarmuka utama di atas satu mesin API modular: **Web Browser (Gratis)** berbasis SvelteKit dan **Aplikasi Mobile Native Android/iOS** berbasis React Native / Expo (aplikasi resmi gratis; *Custom Branding* berbayar, K-67).

```mermaid
flowchart TB
    subgraph Clients["Saluran Antarmuka Pengguna"]
        WebUI["Desktop & Mobile Web Browser (GRATIS)\nSvelteKit 5: Seluruh 36 kode modul + SSR Website/Blog"]
        MobStd["Edutren Mobile App: Android & iOS (GRATIS)\nReact Native / Expo Resmi"]
        MobWL["Custom Branding Mobile App (BERBAYAR)\nExpo White-Label per Yayasan/Lembaga"]
    end

    subgraph Hardware["Perangkat Lapangan"]
        RFID["USB / NFC RFID Reader\n(POS Kantin & Kios Absen)"]
        FP["Mesin Biometrik Fingerprint"]
        Print["Printer Struk Termal Kasir"]
    end

    subgraph Core["Edutren Modular Platform"]
        API["Edutren Rust API & Worker (Axum)\nModule Guard + Brand Lock (white-label)"]
        DB[("PostgreSQL 17 (RLS)")]
        S3[("S3 / MinIO Storage (TARGET, belum ada di kode)")]
    end

    subgraph Ext["Gerbang Layanan Eksternal"]
        PG["Payment Gateway (VA / QRIS)"]
        Push["Push Notification (FCM & APNs / Expo Push)"]
        WA["WhatsApp & SMTP Email Gateway"]
    end

    WebUI <-->|"HTTPS JSON"| API
    MobStd <-->|"HTTPS JSON"| API
    MobWL <-->|"HTTPS JSON + Brand Lock"| API
    RFID --> WebUI
    WebUI --> Print
    FP -->|"Webhook"| API
    API <--> DB
    API <--> S3
    API <--> PG
    API --> Push
    API --> WA
```

---

## 2. Spesifikasi Antarmuka Sistem

### 2.1 Antarmuka Pengguna (UI Channels)
1. **Aplikasi Web (`frontend/apps/web` - SvelteKit 5):**
   - Menyediakan **App Home Switcher** (tampilan kisi ikon aplikasi terpasang ala Odoo), ruang kerja penuh untuk seluruh 36 kode modul, mode layar penuh kasir `POS`, serta halaman publik SSR untuk `Website`, `Blog`, PPDB, dan `E-Learning`.
2. **Aplikasi Mobile (`frontend/apps/mobile` - React Native / Expo):**
   - Fokus pada mobilitas harian: *Push Notification* instan, presensi kamera GPS Geofencing, pemindaian struk kamera untuk `Expenses`, pengajuan `Time Off`, ketuk setuju `Approvals`, goresan tanda tangan `Sign`, pencatatan Tahfidz/asrama, serta Portal Wali/Siswa/Mahasiswa.
   - Mendukung kompilasi ganda: satu rilis aplikasi resmi gratis (*Edutren Mobile*, dapat terhubung ke instalasi mana pun) dan pipeline rilis *Custom Branding* khusus institusi (berbayar).

### 2.2 Antarmuka Perangkat Keras & Layanan Pihak Ketiga
- **RFID Reader & Barcode Scanner:** Terhubung melalui *HID Keyboard Emulation* pada kasir `POS`, `Inventory` (stok opname), dan terminal `Attendance`.
- **Push Notification Service:** Integrasi **Expo Push Service / Firebase Cloud Messaging (FCM) / Apple Push Notification service (APNs)** untuk mengirim pemberitahuan real-time ke aplikasi Android dan iOS.
- **Payment Gateway & Messaging:** Abstraksi *trait* untuk VA/QRIS serta WhatsApp/SMTP.

---

## 3. Matriks Hak Akses Lintas Rumpun Modul (RBAC Matrix)

| Rumpun / Modul | Admin Yayasan | Admin Lembaga | Kepala / Pimpinan | Manajer SDM | Bendahara / Akuntan | Staf Logistik / Kasir | Pengajar / Musyrif | Wali / Peserta / Publik |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Apps Manager & Lisensi** | Yayasan | Lembaga | Baca | - | Lihat Tagihan | - | - | - |
| **Employees & Recruitment** | Penuh* | Unit | Tinjau | Penuh | Baca Gaji | - | Profil Sendiri | Lamar Kerja |
| **Time Off & Appraisals** | Pantau* | Kelola | Setujui & Nilai | Penuh | Rekap | Ajukan | Ajukan & Nilai Diri | - |
| **Payroll** | Setujui* | - | Setujui Unit | Siapkan | Penuh & Cairkan | Slip Sendiri | Slip Sendiri | - |
| **Approvals & Sign** | Konfigurasi & TTD | Konfigurasi Unit | Setujui & TTD | Ajukan & TTD | Validasi Dana | Ajukan | Ajukan & TTD Kontrak | Verifikasi QR |
| **Invoicing, Expenses, Accounting** | Konsolidasi* | - | Pantau & RAB | - | Penuh | Klaim Expenses | Klaim Expenses | Bayar Invoice |
| **Inventory, POS, & Aset (`assets`)** | Pantau* | Kelola | Pantau | - | Rekonsiliasi & Penyusutan | Gudang, Kasir, Teknisi | Pinjam & Tiket Rusak | Belanja RFID |
| **Website, Blog, LMS, CBT, & e-Perpus** | Bank Soal* | Penuh Unit | Tinjau | Pos Karir | Denda Pustaka | Pustakawan | Kelola Kelas, CBT, Modul Ajar | Ujian, E-Book, Belajar |
| **Students, PPDB, Academic, & Rapor** | PPDB Pusat* | Penuh Unit | Sah & Dispensasi | - | Status Tagihan | - | Nilai, Guru Pengganti, Skripsi | Daftar, Rapor, KRS |
| **BK, Kesiswaan (OSIS/E-Vote), & Industri** | - | Kelola | Baca & Tindak | - | Proposal OSIS | - | Guru BK, Pembina, Pembimbing PKL | Booking, E-Vote, Jurnal PKL |
| **Perguruan Tinggi (SIAKAD, Neo Feeder, Repository/Jurnal, SPMI/SPME, LPPM)** | Konsolidasi* | BAAK / Operator PDDikti | Rektor, Dekan, Kaprodi, LPM/Auditor | Data NIDN/Jafung | Anggaran LPPM & LKPS | Editor Jurnal / Pustakawan | Dosen PA, DPL KKN, Reviewer, Peneliti | KRS, Bimbingan, KKN, Baca Repository |
| **Attendance & Boarding Pesantren** | Pantau* | Penuh Unit | Pantau | - | Dompet Santri | - | Kelas / Kamar / Tahfidz | Pantau Anak / Izin |

*\*Keterangan: Akses tingkat Yayasan ke operasional internal Lembaga mengikuti mode `MANAGED` (`BR-ORG-02`). Mode `AFFILIATED` ditiadakan (K-67).*

---

## 4. Siklus Status Objek Baru (State Machines)

### 4.1 Siklus Pendaftaran PPDB Hibrida (Termasuk Pilihan Cadangan)
`REGISTERED` -> `DOCS_VERIFIED` -> `TESTING` (termasuk ujian CBT `E-Learning`) -> `ACCEPTED_PRIMARY` (lulus Pilihan 1 / Paket) ATAU `REASSIGNED_CHOICE_2` (otomatis pindah evaluasi ke Pilihan 2) -> `RE_REGISTERED` -> `ENROLLED_ACTIVE`.

### 4.2 Siklus Kasus Bimbingan Konseling (BK)
`TRIGGERED_OR_BOOKED` -> `COUNSELING_IN_PROGRESS` -> `FOLLOW_UP_HOME_VISIT` (opsional, termasuk SP / Panggilan Orang Tua) -> `MONITORING` -> `RESOLVED_CLOSED` (atau `REFERRED_EXTERNAL` ke psikolog/klinis).

### 4.3 Siklus Permohonan Persetujuan (`Approvals`)
`DRAFT` -> `SUBMITTED` -> `IN_REVIEW` (berjalan melewati tahapan *approver* 1..N) -> `APPROVED` (memicu aksi hilir seperti terbit draf SK, siap bayar `Expenses`, atau buat transfer `Inventory`) atau `REJECTED` / `CANCELLED`.

### 4.2 Siklus Dokumen Tanda Tangan Elektronik (`Sign`)
```mermaid
stateDiagram-v2
    [*] --> TEMPLATE_READY: PDF diunggah & kolom tanda tangan dipetakan
    TEMPLATE_READY --> SENT: Dikirim ke daftar penanda tangan
    SENT --> PARTIALLY_SIGNED: Sebagian pihak sudah tanda tangan
    PARTIALLY_SIGNED --> COMPLETED_SEALED: Seluruh pihak selesai -> Hash SHA-256 & QR aktif
    SENT --> DECLINED: Salah satu pihak menolak menandatangani
    SENT --> EXPIRED: Melewati tenggat waktu
    COMPLETED_SEALED --> REVOKED: Dicabut resmi dengan berita acara audit
```

### 4.3 Siklus Klaim Pengeluaran (`Expenses`)
`DRAFT` (unggah struk) -> `SUBMITTED` -> `APPROVED_BY_MANAGER` -> `POSTED_TO_ACCOUNTING` -> `REIMBURSED` (lunas via kas atau masuk slip `Payroll`).

---

## 5. Matriks Ketertelusuran Kebutuhan (Traceability Matrix)

| Kelompok Modul | Aturan Bisnis | User Stories | Kebutuhan Fungsional | Kebutuhan Non-Fungsional |
| :--- | :--- | :--- | :--- | :--- |
| **Modular Core, Org, & Lisensi UI** | `BR-ORG-01..05`, `BR-MOD-01..05` | `US-101` s/d `US-104` | `FR-CORE-01..02`, `FR-MOD-01..04` | `NFR-SEC-01..02`, `NFR-PORT-01..03` |
| **HR Suite (5 Modul)** | `BR-IDN-01..02`, `BR-HR-01..04` | `US-201` s/d `US-204` | `FR-HR-01` s/d `FR-HR-05` | `NFR-SEC-03..04`, `NFR-INT-04` |
| **Governance (`Approvals` & `Sign`)** | `BR-GOV-01..02` | `US-301`, `US-302` | `FR-GOV-01`, `FR-GOV-02` | `NFR-SEC-03`, `NFR-INT-04` |
| **Finance & Ops (`Invoicing`, `Accounting`, `Expenses`, `POS`, `Inventory`)** | `BR-FIN-01..05`, `BR-OPS-01` | `US-401` s/d `US-403` | `FR-FIN-01..05`, `FR-OPS-01..04` | `NFR-INT-01..04`, `NFR-PERF-01` |
| **Web, Blog, & E-Learning** | `BR-MOD-01`, `BR-ACA-03` | `US-501`, `US-502` | `FR-WEB-01` s/d `FR-WEB-03` | `NFR-PERF-02`, `NFR-SEC-04` |
| **Education & Pesantren (4 Modul)** | `BR-ACA-01..02` | `US-503` | `FR-EDU-01` s/d `FR-EDU-04` | `NFR-PERF-03`, `NFR-SEC-01` |
