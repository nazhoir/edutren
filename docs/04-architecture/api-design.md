# Desain API (API Design) - Postren

Dokumen ini menetapkan kontrak komunikasi RESTful JSON API (`/api/v1`) antara **Desktop Web Browser (`apps/web`)**, **Aplikasi Mobile Android & iOS (`apps/mobile`)**, dan **Postren API Server (`Rust Axum + Utoipa OpenAPI 3.1`)**.

> **Catatan aktualisasi (2026-12-09):** dokumen ini adalah rancangan. Kontrak aktual terverifikasi ada di [`docs/system-analysis/07-endpoint-inventory.md`](../system-analysis/07-endpoint-inventory.md) dan [`04-roles-permissions-api.md`](../system-analysis/04-roles-permissions-api.md): 303 endpoint-method pada 34 kode modul. Header `X-Client-Platform`/`X-Brand-App-Id` belum dipakai sebagai gerbang berbayar; entitlement modul diperiksa `module_guard`. Bila bertentangan, ikuti kode.

---

## 1. Header Standar, Konteks, & Identifikasi Platform UI

| Header | Kewajiban | Keterangan |
| :--- | :---: | :--- |
| `Authorization` | Wajib (kecuali publik) | `Bearer <access_token_jwt>` memuat `user_id`, konteks aktif (`ctx_type`, `ctx_id`), dan peran RBAC. |
| `X-Client-Platform` | Wajib | Bernilai `web`, `android`, atau `ios`. Digunakan oleh *ClientEntitlementGuard* untuk menggratiskan akses `web` dan memvalidasi langganan berbayar pada `android` / `ios`. |
| `X-Brand-App-Id` | Opsional (Khusus White-Label) | Slug merek pada aplikasi *Custom Branding Mobile App* untuk memverifikasi penguncian tenant institusi pemesan. |
| `Idempotency-Key` | Wajib pada mutasi kritis | UUIDv4 unik per aksi pembayaran, transaksi kasir `POS`, klaim `Expenses`, dan presensi. |

---

## 2. Kode Galat Standar Modular & Lisensi

Selain validasi domain (`422`), API mengembalikan kode terstruktur berikut agar Web dan Mobile menampilkan layar informasi yang tepat:
- `403 MODULE_NOT_ENABLED` : Modul tujuan belum dipasang pada ruang kerja Yayasan/Lembaga aktif.
- `402 MODULE_QUOTA_EXCEEDED` : Pemasangan modul tambahan melampaui kuota *One-App-Free* dan memerlukan aktivasi paket Cloud Modular.
- `403 MOBILE_SUBSCRIPTION_REQUIRED` : Pengguna login melalui aplikasi native Android/iOS tetapi organisasi belum berlangganan add-on Mobile App (pengguna diarahkan membuka via Desktop Web Browser yang gratis).
- `403 BRAND_TENANT_MISMATCH` : Akun mencoba mengakses ruang kerja di luar institusi pemilik aplikasi *Custom Branding*.

---

## 3. Katalog Endpoint Utama per Rumpun Modul (`/api/v1`)

### 3.1 Core, Organisasi, Apps Manager, & Branding Mobile
- **Auth & Context:** `POST /auth/login`, `POST /auth/refresh`, `POST /auth/switch-context`, `GET /auth/me` (mengembalikan daftar modul aktif, kamus istilah rumpun, & status lisensi mobile), `POST /auth/push-devices` (registrasi token FCM/APNs).
- **Yayasan & Lembaga:** `POST /foundations`, `POST /institutions`, `POST /organization-links/invite`, `POST /organization-links/{id}/respond`, `PATCH /organization-links/{id}/policy`, `POST /organization-links/{id}/detach`.
- **Apps Manager (Ala Odoo):**
  - `GET /apps` : Menampilkan katalog seluruh 34 kode modul, status pasang pada ruang kerja aktif, serta pohon dependensinya.
  - `POST /apps/{module_code}/install` : Mengaktifkan modul beserta prasyaratnya.
  - `POST /apps/{module_code}/disable` : Menonaktifkan modul (menolak jika masih menjadi prasyarat modul aktif lain).
- **Custom Branding Mobile:**
  - `GET /public/mobile-brand/{brand_slug}` : Mengambil tema warna, logo, dan nama institusi untuk layar login aplikasi *white-label*.
  - `PUT /settings/mobile-branding` : Memperbarui aset merek dan memicu permintaan pembaruan aplikasi *Custom Branding*.

### 3.2 Finance Suite (`invoicing`, `accounting`, `expenses`)
- **Invoicing:** `POST /invoicing/invoices/generate`, `POST /invoicing/invoices/{id}/pay-manual`, `GET /guardian/billing-summary`, `POST /guardian/checkouts` (*Single Invoice* VA/QRIS), `POST /webhooks/payments/{provider}`.
- **Accounting (ISAK 35, RAPBS, & SPJ BOS):** `GET /accounting/coa`, `POST /accounting/journals`, `POST /accounting/bank-statements/reconcile`, `GET /accounting/rapbs`, `POST /accounting/bos-spj/generate` (BKU, buku pembantu pajak, & bundel kuitansi `Sign`), `GET /accounting/bos-spj/export?format=arkas|erkam`, `GET /accounting/reports/isak35`.
- **Expenses:** `POST /expenses/claims`, `POST /expenses/claims/{id}/submit`, `POST /expenses/claims/{id}/reimburse`.
- **Wallet (Cashless Kartu + Sidik Jari, Tabungan, & Bayar Tagihan):** `GET /wallet/accounts` (saldo Dompet Belanja & Tabungan multi-tujuan), `POST /wallet/topup`, `POST /wallet/savings/deposit` & `withdraw`, `POST /wallet/internal-transfer` (pindah saldo Dompet <-> Tabungan), `POST /wallet/biometric/enroll` (daftarkan template sidik jari ISO terenkripsi), `POST /wallet/authorize` (otorisasi via `RFID_CARD` / `QR_CARD` / `FINGERPRINT`), `POST /wallet/pay-invoices`, & `PUT /wallet/auto-debit-mandates`.

### 3.3 Operations & Facilities Suite (`pos`, `inventory`, `assets`)
- **Point of Sale:** `POST /pos/sessions/open`, `POST /pos/orders`, `POST /pos/sessions/{id}/close`, `POST /pos/settlements`.
- **Inventory:** `GET /inventory/products`, `GET /inventory/warehouses`, `POST /inventory/moves`, `POST /inventory/stock-takes`, `GET /inventory/stock-quants`.
- **Assets:** `GET /assets`, `POST /assets/{id}/qr-label`, `POST /assets/maintenance-tickets` (tiket kerusakan dengan foto), `POST /assets/loans` (peminjaman aset/ruang anti-bentrok).

### 3.4 Human Resources Suite (`employees`, `recruitment`, `time_off`, `payroll`, `appraisals`)
- **Employees:** `GET /persons/lookup-nik`, `GET /employees`, `POST /employees` (validasi biodata + pendidikan SD & terakhir + alur SK sesuai mode lembaga), `POST /employees/{person_id}/assignments`.
- **Recruitment:** `GET /recruitment/jobs`, `POST /public/recruitment/jobs/{slug}/apply`, `PATCH /recruitment/applicants/{id}/stage`, `POST /recruitment/applicants/{id}/hire` (konversi 1-klik ke draf `Employees`).
- **Time Off:** `GET /time-off/balances`, `POST /time-off/allocations`, `POST /time-off/requests`, `GET /time-off/calendar`.
- **Payroll:** `GET /payroll/structures`, `POST /payroll/runs/calculate` (tarik otomatis kehadiran, cuti, klaim `Expenses`, & hitung *employer costs*), `POST /payroll/runs/{id}/finalize`, `GET /payroll/payslips/{id}/pdf`.
- **Appraisals:** `POST /appraisals/cycles`, `PUT /appraisals/reviews/{id}/self-evaluation`, `PUT /appraisals/reviews/{id}/manager-review`.

### 3.5 Governance Suite (`approvals`, `sign`)
- **Approvals:** `GET /approvals/categories`, `POST /approvals/requests`, `GET /approvals/inbox`, `POST /approvals/requests/{id}/decide` (`APPROVE` / `REJECT` / `REVISE`).
- **Sign:** `POST /sign/documents` (unggah PDF & simpan peta koordinat kolom tanda tangan), `POST /sign/documents/{id}/send`, `POST /sign/signer/{token}/execute` (bubuhkan tanda tangan & segel SHA-256), `GET /public/sign/verify/{code}`.

### 3.6 Web, LMS, CBT, & e-Perpus Suite (`website`, `blog`, `elearning`, `cbt`, `library`)
- **Website & Blog:** `GET /public/sites/{domain_or_slug}/pages/{path}`, `PUT /website/pages/{id}`, `GET /public/sites/{slug}/blog`, `POST /blog/posts`.
- **LMS / E-Learning:** `GET /lms/classrooms/{group_id}/stream` (pengumuman, materi, tugas kelas), `POST /lms/courses/{id}/enroll`, `POST /lms/assignments/{id}/submit`, `GET /lms/enrollments/{id}/certificate`.
- **CBT:** `GET /cbt/question-banks`, `POST /cbt/exams/{id}/release-token`, `POST /cbt/lan-node/sync-package` & `POST /cbt/lan-node/upload-results` (sinkronisasi **Mode CBT Lokal LAN**), `POST /cbt/sessions/{id}/anti-cheat-event`, `POST /cbt/sessions/{id}/proctor-report` (Berita Acara Ujian ke `Sign`), `GET /cbt/exams/{id}/item-analysis`.
- **e-Perpus:** `GET /library/books`, `POST /library/circulations/borrow` & `return`, `GET /library/clearance/{enrollment_id}` (status bebas pustaka), `GET /library/ebooks/{id}/stream` (reader terproteksi).

### 3.7 Education, Absensi Wajah AI, Modul Ajar, BK, Kesiswaan, Industri, & Pesantren Suite
- **Students, PPDB Hibrida, & ID Card Studio:** `GET /students`, `POST /students`, `POST /students/import/preview` & `commit`, `POST /admissions/waves`, `POST /public/admissions/apply`, `POST /admissions/applications/{id}/decide`; **ID Card Studio:** `GET /cards/templates`, `PUT /cards/templates/{id}` (simpan kanvas 2 sisi), `POST /cards/batch-print` (generate PDF siap potong/PVC per rombel/unit), `POST /cards/bulk-bind-rfid` (penautan massal UID RFID), `POST /cards/{id}/reissue` (cetak ulang + blokir otomatis versi lama), `GET /me/ecards` (Kartu Digital di Web & Mobile), dan `GET /public/cards/verify/{qr_token}` (verifikasi publik tanpa bocor NIK/alamat).
- **Attendance & Face AI:** `POST /attendance/sessions`, `POST /attendance/sessions/{id}/face-group-checkin` (kirim 1 foto kelas ke *Face Recognition Service* untuk absensi per jam pelajaran), `POST /attendance/tap`, `POST /attendance/selfie-checkin`, `POST /webhooks/attendance/{device_token}`.
- **Multi-Level/Peminatan/Rombel, Kurikulum, Modul Ajar, Jadwal/Guru Pengganti, & Penilaian (`academic`):**
  - `/academic/grade-levels`, `/academic/specializations` (multi peminatan/jurusan/program), `/academic/study-groups` (`PRIMARY_HOMEROOM` & `ELECTIVE_MOVING_CLASS`), `GET /academic/curricula`, `POST /academic/teaching-modules` (clone 1-klik / `POST .../ai-generate-draft` opsional BYOK / `POST .../publish-to-lms`).
  - `POST /academic/schedules` (anti-bentrok lintas unit Yayasan) & `POST /academic/schedules/{id}/substitute` (rekomendasi & penetapan **Guru Pengganti** -> sinkron ke `Payroll`).
  - `PUT /academic/gradebook/{component_id}/scores`, `POST .../sync-cbt-or-lms`, `POST .../assign-remedial-elearning`, `POST /academic/reports/generate-batch`, `POST /academic/reports/{enrollment_id}/dispensation`, `/academic/theses`.
- **Bimbingan Konseling (`counseling`):** `GET /counseling/early-warnings`, `POST /counseling/sessions`, `GET /counseling/cases`, `POST /counseling/cases/{id}/home-visits`, `POST /counseling/cases/{id}/parent-summons`.
- **Kesiswaan (`student_affairs`):** `/student-affairs/points`, `/student-affairs/warning-letters`, `/student-affairs/extracurriculars`, `/student-affairs/osis`, `POST /student-affairs/evote/{election_id}/cast-ballot` (kotak suara anonim) & `GET .../live-tally`.
- **Industri / DU-DI (`industry`):** `/industry/partners`, `/industry/pkl/placements`, `POST /industry/pkl/journals` (jurnal harian + foto + GPS), `POST /public/industry/mentor-verify/{token}` (validasi pembimbing DU/DI tanpa akun rumit), `/industry/bkk`.
- **Boarding & Pesantren:** `/boarding/dormitories`, `/boarding/tahfidz-logs`, `/boarding/permits` & `gate-scan`, `/boarding/health-visits`, `PATCH /guardian/wallets/{id}/limit`, `POST /exports/regulatory`.

### 3.8 Higher Education Suite (`siakad`, `pddikti_connector`, `repository_journal`, `quality_assurance`, `lppm_activities`)
- **SIAKAD, Bimbingan TA, & KKN (`siakad`):** `/siakad/org-tree` (Fakultas -> Jurusan -> Prodi -> Konsentrasi), `/siakad/krs` & `/siakad/bap`, `/siakad/yudisium` & `/siakad/skpi/{enrollment_id}`, `/siakad/theses` (Sempro, bimbingan, sidang -> auto-ingest Repository), serta `/siakad/kkn/batches`, `/siakad/kkn/groups`, & `POST /siakad/kkn/daily-logs` (foto + GPS).
- **Konektor Neo Feeder PDDIKTI & EMIS Pendis (`pddikti_connector`):** `POST /pddikti/pre-flight-validate`, `POST /pddikti/sync/pull` & `POST /pddikti/sync/push` (via WebService API atau *Local Bridge*), `GET /pddikti/sync-jobs/{id}/logs`, serta `POST /pddikti/export-excel` & `import-excel` (fallback file).
- **Website Repository & Jurnal Ilmiah (`repository_journal`):**
  - **Publik & Standar Indeksasi:** `GET /public/oai-pmh` (endpoint standar **OAI-PMH 2.0** untuk GARUDA/Google Scholar), `GET /public/repository/items`, `GET /public/journals/{slug}/issues`.
  - **Manajemen Jurnal (OJS-Style):** `POST /journals/{id}/submissions`, `POST /journals/submissions/{id}/assign-reviewers` (*double-blind*), `POST /journals/issues/{id}/export-crossref-xml`, `POST /journals/ojs-external/sync`.
- **Penjaminan Mutu SPMI & SPME (`quality_assurance`):**
  - **SPMI (PPEPP):** `/qa/spmi/standards`, `/qa/ami/cycles`, `POST /qa/ami/findings` (KTS/OB), `POST /qa/ptk/{id}/submit-evidence` & `verify-close`, `/qa/rtm/minutes`.
  - **SPME (Akreditasi BAN-PT / LAM):** `POST /qa/spme/{id}/auto-populate-lkps` (tarik otomatis dari SIAKAD, HR, LPPM, & Accounting), `GET /qa/spme/{id}/score-simulation`, `POST /qa/spme/{id}/export-dossier`.
- **LPPM, BKD, & Pelaporan Kegiatan (`lppm_activities`):** `/lppm/grants` (hibah penelitian/PkM), `/lppm/outputs-hki`, `GET /lppm/bkd/{staff_id}/summary` (ekspor bantu SISTER), serta `POST /lppm/activities/proposals` & `POST /lppm/activities/{id}/submit-lpj` (otomatis tertaut sebagai bukti SPMI).
