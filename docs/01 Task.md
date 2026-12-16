# Rencana Pembangunan per Fase (status 2026-12-09)

Status aktual terverifikasi: Fase 0-5 SELESAI (33 crate modul, 36 migrasi, gateway + web + mobile berjalan), Fase 6 BERJALAN (pemasang, bundel offline, white-label). Rincian bukti ada di task file `docs/1796*_*.md` dan `docs/implementation-plan/PROGRESS.md`. Teks di bawah adalah rencana awal, bukan status.
Fase 0: Pondasi Infra, Core Engine, & Shared Packages
Siapkan infra/docker-compose.dev.yml (PostgreSQL 17 + pgvector, Redis, MinIO) dan .github/workflows/ci.yml.
Ubah backend/ menjadi Cargo Workspace (mimalloc, Moka L1, sqlx, utoipa):
edutren-core: Migrasi inti + RLS, Auth JWT, Context Switcher, Yayasan/Lembaga (STANDALONE/MANAGED/AFFILIATED), ModuleRegistry, ClientEntitlementGuard.
edutren-shared: SequenceNumberEngine, DocumentPdfQrEngine, TabularStreamEngine, ApprovalBridge, AuditRecorder, driver profil lite & scale.
Siapkan frontend/packages/* (@edutren/api-client, @edutren/schemas, @edutren/i18n-terms, @edutren/ui) + shell apps/web (Login, Onboarding, Context Switcher, layar Apps).
Fase 1: Operasional Inti — MVP Web Gratis (7 Modul)
mod-approvals -> mesin persetujuan dinamis lintas modul.
mod-sign -> tanda tangan online PDF SHA-256 & QR.
mod-letters -> pembuat surat, SK, perizinan (1-klik ke sign).
mod-employees -> Profil Induk NIK, validasi pendidikan/ijazah, alur SK.
mod-students -> Buku Induk NIK, impor Excel, PPDB Hibrida.
mod-attendance -> presensi harian, sesi mengajar, QR/RFID, GPS, webhook fingerprint.
mod-invoicing -> SPP/Syahriah/UKT, Single Invoice + Split Ledger, Payment Gateway VA/QRIS.
Fase 2: Keuangan Penuh, Cashless, Ritel, & Aset (7 Modul)
mod-id-cards -> editor kartu 2 sisi CR80, cetak massal, E-Card, siklus RFID/QR.
mod-wallet + services/pos-hardware-bridge -> Dompet Cashless + Tabungan, otorisasi Kartu & Sidik Jari USB, bayar/auto-debit tagihan.
mod-pos -> kasir offline-first (Tunai, QRIS, Wallet Kartu/Sidik Jari).
mod-inventory -> multi-gudang, stok opname, potong stok otomatis dari pos.
mod-expenses -> klaim nota pegawai -> approvals -> kas/payroll.
mod-accounting -> buku besar ISAK 35 & SAK EP, Liabilitas Dana Titipan wallet, RAPBS/RKAS, & toggle SPJ BOS (ARKAS/ERKAM).
mod-assets -> inventaris QR, penyusutan, tiket kerusakan, peminjaman ruang/aset.
Fase 3: HR Lengkap & Aplikasi Mobile Native (4 Modul + Mobile)
mod-time-off -> kuota PTO/cuti, sinkron attendance & pemicu Guru Pengganti.
mod-payroll -> slip gaji, jam mengajar/guru pengganti, expenses, employer costs BPJS/PPh21.
mod-recruitment -> kanban pelamar -> konversi 1-klik ke employees.
mod-appraisals -> KPI & supervisi akademik.
Bangun frontend/apps/mobile (React Native / Expo — Berbayar): Portal Wali/Siswa/GTK, Push FCM/APNs, GPS absen, foto nota expenses, approvals/sign, E-Card, wallet.
Fase 4: Akademik 4 Rumpun, LMS, CBT, BK, Kesiswaan, Industri, Perpus, & Pesantren (9 Modul + 2 Sidecar)
mod-academic -> Multi-Level/Peminatan/Rombel/Moving Class, Multi-Kurikulum, Jadwal Anti-Bentrok & Guru Pengganti, Penilaian, Multi-Rapor/Dispensasi, + mode SIAKAD PT (Fakultas/Prodi/KRS/BAP/Yudisium/TA/KKN).
mod-teaching-modules -> Modul Ajar 1-klik + AI Generator -> terbit ke LMS & CBT.
mod-elearning -> LMS ruang kelas harian, materi, tugas, remedial otomatis.
mod-cbt + services/cbt-lan-node -> Bank soal lintas unit, anti-curang SEB/Mobile, Mode Lokal LAN, Berita Acara sign.
mod-counseling -> BK kolaboratif, early warning, minat-bakat, home visit, panggilan wali.
mod-student-affairs -> Poin, SP, Ekskul/SKPI, OSIS/OPPM/BEM, E-Voting anonim.
mod-industry -> DU/DI, MoU, PKL, Jurnal Harian SMK + validasi mentor, BKK.
mod-library -> e-Perpus (ISBN/DDC, sirkulasi/denda, bebas pustaka, E-Book Reader).
mod-boarding -> Asrama putra/putri, Tahfidz, Kitab, Izin QR Gerbang, Poskestren.
services/face-recognition -> sidecar Python/ONNX untuk Absensi Wajah AI group photo per jam pelajaran.
Fase 5: Web Publik & Ekstensi Perguruan Tinggi (7 Modul + 1 Bridge)
mod-website & mod-blog -> page builder publik, custom domain SSL, SEO, integrasi PPDB/Karir.
mod-pddikti + services/neofeeder-bridge -> sinkronisasi API dua arah Neo Feeder/EMIS Pendis + Pre-Flight + Excel fallback.
mod-repository -> Institutional Repository OAI-PMH/Dublin Core, auto-ingest TA.
mod-journal -> Portal Jurnal OJS-style double-blind peer review, DOI Crossref, sync OJS.
mod-qa-spmi & mod-lppm -> SPMI PPEPP (AMI/PTK/RTM), SPME Auto-Populasi LKPS, LPPM Hibah/HKI/BKD SISTER, & LPJ Kegiatan ke SPMI.
Fase 6: Rilis Produksi & White-Label Factory
Aktifkan whitelabel-mobile-factory.yml (EAS Build Custom Branding Android/iOS).
Jalankan load test k6, verifikasi anggaran RAM < 350 MB (lite), 0 N+1, dan rilis bundel Docker Self-Hosted + Cloud SaaS.
