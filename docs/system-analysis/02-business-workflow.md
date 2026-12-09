# 02 — Business Process & Workflow

Dokumen ini memetakan proses bisnis end-to-end, bukan urutan klik UI. Setiap proses memakai sepuluh poin wajib: **(1)** aktor, **(2)** trigger, **(3)** input, **(4)** tahapan, **(5)** keputusan, **(6)** approval/rejection, **(7)** perubahan status, **(8)** output, **(9)** notifikasi, **(10)** kegagalan dan penanganannya.

Penanda: **[AKTUAL]** = dapat ditelusuri di kode. **[REKOMENDASI]** = rancangan yang belum ada atau belum diverifikasi. Diagram visual ada di `SYSTEM_WORKFLOW.drawio` (halaman *End-to-End Business Workflow*, *Approval and Rejection Flow*, *Module Workflows*).

Catatan umum:
- **Notifikasi** di seluruh proses berstatus **Missing** [AKTUAL: tidak ada notification service di backend]. Hanya klien mobile yang memiliki `lib/push.ts`.
- **Scheduler** tidak ada [AKTUAL]. Setiap proses yang bergantung pada waktu (jatuh tempo, auto-debit, sinkron) belum berjalan otomatis.
- **Outbox** ditulis tetapi tidak dibaca [AKTUAL]. Event lintas modul berhenti di tabel.

---

## P1. Setup Instance & Onboarding Yayasan/Lembaga

1. **Aktor**: operator instalasi (pertama kali), lalu admin yayasan/lembaga.
2. **Trigger**: instance baru dijalankan (`/setup`), atau pengguna baru mendaftar workspace (`/onboarding`).
3. **Input**: data instance, mode organisasi (`STANDALONE` / `MANAGED` / `AFFILIATED`), nama lembaga, rumpun pendidikan, akun admin.
4. **Tahapan**: `GET /setup/status` → `POST /setup` (akun superadmin instance) → `POST /auth/activate` (aktivasi via token) → `POST /org/foundations` atau `POST /org/institutions` → `POST /auth/switch-context` → pilih modul di `/apps?setup=1`.
5. **Keputusan**: mode organisasi menentukan apakah lembaga berdiri sendiri, di bawah yayasan, atau berafiliasi. Lembaga `MANAGED` tidak dapat mengubah induk tanpa `respond_link`.
6. **Persetujuan**: afiliasi dua arah (`invite_link` → `respond_link`) memerlukan respons pihak lain.
7. **Status**: `core_foundations`, `core_institutions`, `core_foundation_institution_links` (status link), `core_activation_tokens` (pemakaian sekali).
8. **Output**: workspace aktif dengan konteks (scope), modul terpasang.
9. **Notifikasi**: undangan dan aktivasi ditampilkan lewat tautan/token; email **Missing**.
10. **Kegagalan**: setup dua kali → `ACCOUNT_ALREADY_EXISTS` [AKTUAL]. Token kedaluwarsa → `reissue_activation` [AKTUAL]. Domain tidak valid → `DOMAIN_INVALID` [AKTUAL].

---

## P2. Undang & Aktivasi Pengguna

1. **Aktor**: ADMIN (`ADMIN_ROLES`).
2. **Trigger**: admin menambah pengguna di `/pengguna`.
3. **Input**: email, nama, role per konteks (`core_context_memberships`).
4. **Tahapan**: `POST /auth/invite` → token aktivasi dibuat → pengguna membuka `/activate` → set password → login → `/auth/me`.
5. **Keputusan**: role harus termasuk daftar yang valid (`ROLE_INVALID` [AKTUAL]). Peran `PPDB_APPLICANT` dibatasi `module_guard` ke layanan PPDB saja [AKTUAL].
6. **Approval**: tidak ada. Pemberian role tinggi (ADMIN) tidak memerlukan persetujuan kedua [REKOMENDASI].
7. **Status**: membership `ACTIVE`/pending [Perlu Klarifikasi nama status pasti].
8. **Output**: akun dengan membership.
9. **Notifikasi**: tidak ada email; token dibagikan manual [AKTUAL].
10. **Kegagalan**: email sudah ada → `ACCOUNT_ALREADY_EXISTS`; password pendek → `PASSWORD_TOO_SHORT`; ganti role oleh bukan admin → `ROLE_NOT_ALLOWED`.

---

## P3. Pemasangan & Nonaktifkan Modul (Apps Manager)

1. **Aktor**: ADMIN / SUPERADMIN.
2. **Trigger**: admin memilih modul di `/apps`.
3. **Input**: `module_code`, scope (FOUNDATION/INSTITUTION).
4. **Tahapan (pasang)**: `POST /apps/install` → `resolve_install_order` → insert/upsert `core_workspace_modules` untuk modul dan seluruh dependensinya dalam satu statement `UNNEST` → invalidasi cache.
5. **Tahapan (nonaktifkan)**: `POST /apps/disable` → `find_active_dependents`: jika ada dependent aktif, blokir.
6. **Keputusan**: dependensi belum aktif → pasang otomatis (BR-MOD-01). Dependent aktif → blokir (BR-MOD-02).
7. **Status**: `is_enabled` TRUE/FALSE per (scope, module).
8. **Output**: modul tersedia; route modul ter-mount (sidecar atau embedded).
9. **Notifikasi**: tidak ada. Pengguna perlu merefresh.
10. **Kegagalan**: modul tidak dikenal → `MODULE_NOT_FOUND`. Dependensi gagal → transaksi batal. Restart server diperlukan untuk binary sidecar (`restart_server`) dan ditandai di UI [AKTUAL: `restartNeeded`].

**Issue**: `module_guard` juga memanggil `install_module` saat request baca bila dependensi belum aktif (`middleware.rs:377+`). Pemasangan terjadi tanpa aksi admin dan tanpa audit eksplisit (H-04).

---

## P4. Persetujuan Lintas Modul (Approvals)

Diagram: halaman *Approval and Rejection Flow*.

1. **Aktor**: pengaju (pegawai, bendahara, admin, sistem), approver per tahap (HEAD/KEPALA/HR/FINANCE, sesuai kategori).
2. **Trigger** [AKTUAL]: hanya dua pemanggil kode yang membuat request: `employees.create_sk` (institusi `MANAGED`) dan `expenses.create_claim`. Pengguna juga dapat membuat request manual lewat `POST /approvals` (form UI: `module_code` ∈ employees/letters/invoicing/expenses, `entity_id`, `stage`). `letters`, `invoicing`, dan `time_off` **tidak** memakai engine approvals.
3. **Input**: `module_code`, `entity_id` (UUID), `stage`, dan `category_code` opsional (`mod_approval_categories`, langkah di `mod_approval_steps` dengan `approver_role`). Form UI tidak mengirim kategori.
4. **Tahapan**:
   - Pengaju membuat `mod_approval_requests` lewat `ApprovalBridge` (menulis juga `core_integration_outbox`) [AKTUAL: `approval.rs:39`].
   - Step dibuat dari `mod_approval_steps`.
   - Approver memutuskan `APPROVED`, `REJECTED`, atau `REVISE` (`decide`, transaksi dengan `FOR UPDATE`, ber-scope).
   - Bila request punya kategori: peran pemanggil harus cocok dengan `approver_role` langkah aktif (`role_matches_step`, `APPROVAL_STEP_ORDER`, BR-GOV-01); `APPROVED` memajukan `current_step`; langkah terakhir → status `APPROVED`.
   - Bila request **tanpa kategori**: pemeriksaan peran dilewati dan satu keputusan `APPROVED` langsung final.
   - **Modul sumber tidak diperbarui**: tidak ada hook atau konsumen outbox (C-03).
5. **Keputusan**: (a) apakah request punya kategori? (b) apakah peran pemanggil sama dengan peran langkah? (c) apakah masih ada langkah berikut? **Tidak ada** pemeriksaan pemohon ≠ approver dan tidak ada kewajiban catatan saat `REJECTED`.
6. **Rejection/Revisi**: keputusan `REJECTED` mengakhiri request (tidak ada jalur kembali). Keputusan `REVISE` menghasilkan `REVISION_REQUESTED`; pemohon memanggil `resubmit` dan alur mulai lagi dari langkah 1 [AKTUAL: `decide`, `resubmit`].
7. **Status** (CHECK constraint): `PENDING`, `APPROVED`, `REJECTED`, `REVISION_REQUESTED`. Tidak ada `CANCELLED` [AKTUAL].
8. **Output**: keputusan final + jejak step. Audit lewat `AuditRecorder`.
9. **Notifikasi**: **Missing**. Approver tidak diberi tahu.
10. **Kegagalan**: request bukan `PENDING` → `APPROVAL_NOT_PENDING`; bukan giliran peran → `APPROVAL_STEP_ORDER` (403); outbox tidak diproses → modul sumber tidak pernah berubah (**Critical C-03**); pengaju dapat menyetujui request tanpa kategori miliknya sendiri (pemisahan tugas gagal). Pembatalan oleh pemohon: **Missing**.

**Gap utama**: sumber dan approval memiliki dua status yang bisa tidak sinkron (contoh: `mod_expense_claims.status` dan `approval_id`). Lihat DM-03 di `03-data-model.md`.

---

## P5. Surat & SK dengan Tanda Tangan Elektronik

1. **Aktor**: pembuat surat (ADMIN/STAFF/HR), penandatangan (KEPALA/HEAD), pemeriksa (approver).
2. **Trigger**: pembuatan surat (`letters`) atau pembuatan SK pegawai (`employees` → aksi `sk`).
3. **Input**: title, body, opsional lampiran.
4. **Tahapan**: buat surat (`mod_letters`) → ajukan approval (opsional, P4) → tanda tangan (`sign`): render PDF → SHA-256 → QR verifikasi → simpan `mod_sign_documents` → tautkan `sign_document_id` ke surat.
5. **Keputusan**: surat wajib lewat approval? (aturan per kategori, **Perlu Klarifikasi**).
6. **Penolakan**: penandatangan tidak menandatangani; surat kembali ke draft [REKOMENDASI].
7. **Status**: `mod_letters` tidak punya kolom status; surat dianggap tertandatangani bila `sign_document_id` terisi. Dokumen `mod_sign_documents`: `SEALED`/`REVOKED` (CHECK). Letters tidak memakai engine approvals dalam kode.
8. **Output**: PDF bersegel SHA-256 dan QR; nomor surat dari `SequenceNumberEngine` (`core_sequences`).
9. **Notifikasi**: **Missing**.
10. **Kegagalan**: gagal render PDF → operasi dijalankan di `spawn_blocking` (GUIDELINE §3.6) [AKTUAL pada kebijakan; per-handler **Perlu Klarifikasi**]. Dokumen yang sudah bersegel tidak boleh diubah; perubahan harus membuat versi baru [REKOMENDASI].

---

## P6. Pendaftaran Siswa (PPDB) dan Buku Induk

1. **Aktor**: calon siswa/wali (`PPDB_APPLICANT`), panitia PPDB (ADMIN/STAFF).
2. **Trigger**: pendaftaran publik (`POST /auth/ppdb-register`).
3. **Input**: data calon siswa, NIK, tanggal lahir, kelas tujuan; untuk PPDB Hibrida: pilihan 1 dan pilihan 2 (cadangan) [Perlu Klarifikasi di kode].
4. **Tahapan**: akun pendaftar dibuat (role `PPDB_APPLICANT`, akses dibatasi `module_guard`) → pendaftar mengisi formulir → panitia meninjau → diterima → buat data `mod_students` (Buku Induk) → penempatan rombel (`edu_study_group_memberships`).
5. **Keputusan**: kuota penuh? NIK valid 16 digit? Pilihan cadangan dipakai bila pilihan 1 penuh [REKOMENDASI].
6. **Approval**: keputusan penerimaan oleh panitia (satu tahap). Jika memakai `approvals`, berlaku P4.
7. **Status**: hanya akun `PPDB_APPLICANT` yang dibuat [AKTUAL]; status seleksi/penerimaan tidak ada di skema; `mod_students.status` default `ACTIVE`.
8. **Output**: data siswa aktif dengan NIK dan kelas.
9. **Notifikasi**: **Missing** (pendaftar tidak diberi tahu hasil).
10. **Kegagalan**: NIK duplikat → harus ditolak oleh unique constraint [Perlu Klarifikasi]. Impor Excel gagal sebagian → laporan galat per baris (`TabularStreamEngine`) [AKTUAL pada kebijakan].

---

## P7. Penerimaan & Penerbitan SK Pegawai (Rekrutmen → Pegawai)

1. **Aktor**: HR (`HR_ROLES`), pelamar, kepala unit.
2. **Trigger**: lowongan dibuka dan pelamar masuk.
3. **Input**: data pelamar (`mod_applicants`), ijazah, dokumen.
4. **Tahapan** [AKTUAL]: pelamar bergerak melalui tahap (`move_stage`) → `convert` memakai `issue_employee` (validasi NIK 16 digit, ≥ 2 riwayat pendidikan, ijazah untuk SLTA+, pembuatan/penautan `core_persons` lewat `postren_ensure_person`) dalam satu transaksi → pegawai langsung `ACTIVE` → `create_sk`: pada institusi `STANDALONE`/`AFFILIATED` terbit surat via `letters`; pada `MANAGED` dibuat approval `SK_REVIEW` (**tanpa kategori**) lalu respons `PENDING`.
5. **Keputusan**: NIK sudah terdaftar di scope? Mode tata kelola institusi (`MANAGED` atau bukan)?
6. **Approval**: hanya `MANAGED`. Approver tidak ditentukan (tanpa kategori), sehingga siapa pun dapat memutuskan, termasuk pengaju (C-03).
7. **Status** (CHECK constraint): pelamar `APPLIED → SCREENING → INTERVIEW → OFFER → HIRED` atau `REJECTED`; pegawai `ACTIVE` (default sejak dibuat); approval `PENDING/APPROVED/REJECTED/REVISION_REQUESTED`.
8. **Output**: pegawai `ACTIVE` dengan profil terhubung; surat SK untuk non-`MANAGED`.
9. **Notifikasi**: **Missing**.
10. **Kegagalan**: NIK ganda → `NIK_ALREADY_USED` (409) [AKTUAL]. **Putus alur**: setelah approval `SK_REVIEW` berstatus `APPROVED`, **tidak ada kode yang menerbitkan SK**; BR-HR-02 menuntut pegawai baru berstatus `ACTIVE` setelah SK terbit, tetapi di kode pegawai sudah `ACTIVE` (T-030, T-031). Kanban: **Missing**.

---

## P8. Tagihan & Pembayaran (SPP / UKT)

1. **Aktor**: FINANCE/BENDAHARA/CASHIER (`FINANCE_ROLES`), wali (pembayar), sistem (auto-debit).
2. **Trigger**: periode tagihan dibuat (manual) atau jatuh tempo (**Missing**: scheduler).
3. **Input**: `student_id`, daftar item (`label`, `amount_minor > 0`); pembayaran: `channel` (`CASH`/`VA`/`QRIS`/`WALLET`), `amount_minor`, header `Idempotency-Key` (diwajibkan middleware pada `POST …/pay`).
4. **Tahapan** [AKTUAL]: `create` memeriksa siswa di scope → satu transaksi: nomor dari `SequenceNumberEngine`, insert `mod_invoices` (total = jumlah item), insert item ke `mod_invoice_ledgers` → `pay`/`record_payment`: baca invoice, tolak bila lunas atau `paid + amount > total`, hitung `new_paid`, `UPDATE paid_minor = new_paid, status, channel`, audit `PAYMENT_RECORDED`. VA/QRIS **tidak** memanggil gateway; hanya nilai `channel`.
5. **Keputusan**: pembayaran melebihi sisa → `OVERPAYMENT`; sudah lunas → `ALREADY_PAID`. Single Invoice/split ledger (BR-FIN-02): **belum ada**.
5a. **Catatan integritas**: baca-lalu-tulis tanpa kunci (dua pembayaran dengan `Idempotency-Key` berbeda dapat saling menimpa) dan tidak ada tabel riwayat pembayaran; `mod_invoice_ledgers` hanya berisi item tagihan (C-06, T-040).
6. **Approval**: pembatalan atau koreksi tagihan lunas → approval [REKOMENDASI].
7. **Status** (CHECK constraint): `UNPAID` → `PARTIAL` → `PAID`. Tidak ada status batal/credit note (BR-FIN-01, T-043).
8. **Output**: invoice dengan `paid_minor`/`status` baru. Jurnal ke `accounting`: **tidak dibuat** [AKTUAL].
9. **Notifikasi**: **Missing** (kwitansi/pengingat ke wali).
10. **Kegagalan**: webhook gateway: **Missing**. Retry dengan `Idempotency-Key` sama mengembalikan hasil awal [AKTUAL: `core_idempotency_keys`]. Endpoint `create`/`pay` tanpa guard peran (C-01): wali dapat menandai tagihan anak `PAID` dengan channel `CASH`.

---

## P9. Dompet Cashless & Kasir POS

1. **Aktor**: KASIR/CASHIER, FINANCE (top-up), siswa/GTK (pemegang dompet).
2. **Trigger**: top-up tunai/transfer, atau transaksi di kasir.
3. **Input**: `person_id`, `card_uid` atau sidik jari, jumlah (sen), barang & jumlah (POS), `client_nonce`.
4. **Tahapan**:
   - Buat dompet → aktif (`ACTIVE`).
   - Top-up → ledger kredit → saldo naik.
   - Kasir [AKTUAL: `create_sale`]: validasi item (qty > 0, harga ≥ 0) dan metode (`CASH`/`QRIS`/`WALLET_CARD`/`WALLET_FINGERPRINT`), cek `client_nonce` ganda → **satu transaksi**: bila metode dompet, `pos_debit_tx` (kartu + PIN bila terdaftar, atau sidik jari; batas harian; saldo cukup) → nomor penjualan → insert `mod_pos_sales` (`ON CONFLICT (scope_id, client_nonce) DO NOTHING`) → bila Inventory aktif, `deduct_stock_tx` per item (kunci baris, stok tidak boleh negatif), bila tidak aktif wajib `item_name` → insert `mod_pos_sale_items` → commit. Gagal pada langkah mana pun membatalkan debit dompet.
   - Jurnal ke `accounting`: **tidak ada** [AKTUAL].
5. **Keputusan**: saldo ≥ total? Kartu aktif? Nonce belum dipakai?
6. **Approval**: koreksi/refund transaksi kasir: **Missing** [REKOMENDASI: approval untuk void].
7. **Status** (CHECK constraint): dompet `ACTIVE`/`FROZEN`; penjualan tidak punya kolom status.
8. **Output**: nomor penjualan, saldo baru, stok berkurang.
9. **Notifikasi**: **Missing** (saldo menipis, top-up berhasil).
10. **Kegagalan**: konflik nonce → `DUPLICATE_SALE` (409). Saldo tidak cukup/batas harian terlampaui → ditolak tanpa debit. Stok kurang → seluruh transaksi (termasuk debit dompet) dibatalkan. **Issue**: harga item dikirim klien (inventory tidak punya kolom harga); tidak ada void/refund (H-13, T-046).

---

## P10. Klaim Biaya Pegawai (Expenses)

1. **Aktor**: pegawai (pengaju), approver (HEAD/KEPALA), FINANCE (bayar).
2. **Trigger**: pegawai mengunggah nota dari mobile (`expenses.tsx`) atau web.
3. **Input**: `employee_id`, `amount_minor`, `receipt_key` (kunci nota di storage), catatan.
4. **Tahapan** [AKTUAL]: `create_claim` memeriksa pegawai di scope dan duplikat `receipt_key` (status ≠ `REJECTED`) → insert klaim + `issue_request("expenses", id, "REVIEW")` (**tanpa kategori**) → keputusan di `approvals` → `pay` membaca status approval dari tabel approval (harus `APPROVED`), lalu `UPDATE status = 'PAID'` dan audit `CLAIM_PAID`.
5. **Keputusan**: nota ganda (`DUPLICATE_RECEIPT`)? approval sudah `APPROVED`? klaim belum `PAID`?
6. **Approval**: wajib, tetapi karena tanpa kategori tidak ada pemeriksaan peran dan tidak ada larangan pengaju menyetujui sendiri (C-03).
7. **Status** (CHECK constraint): `PENDING` → `PAID` atau `REJECTED`. Nilai `APPROVED` ada pada CHECK tetapi **tidak pernah ditulis** kode; status klaim tidak mengikuti keputusan approval.
8. **Output**: klaim `PAID`. Tidak ada catatan kas atau jurnal. Payroll menjumlahkan klaim berstatus `APPROVED` sehingga reimburse selalu 0 (T-033).
9. **Notifikasi**: **Missing**.
10. **Kegagalan**: `receipt_key` kosong → `CLAIM_INCOMPLETE`. Pembayaran ganda → `ALREADY_PAID` dan `Idempotency-Key` (wajib pada `POST …/expenses`). Status approval dan status klaim tidak sinkron → DM-03, C-03.

---

## P11. Cuti & Izin (Time Off)

1. **Aktor**: pegawai (pengaju), HEAD/KEPALA/HR (approver), sistem (saldo, guru pengganti).
2. **Trigger**: pegawai mengajukan cuti.
3. **Input**: `employee_id`, `leave_type` (default PTO), `start_date`, `end_date`, `reason`.
4. **Tahapan** [AKTUAL]: `create_request` menolak bila sudah ada presensi pada rentang (`ATTENDANCE_EXISTS`) atau `used_days + hari > quota_days` bila baris kuota ada (`QUOTA_EXCEEDED`, BR-HR-03) → insert `mod_leave_requests` `PENDING` → `decide` **di modul yang sama** (bukan engine `approvals`): bila `APPROVED`, satu transaksi memotong `used_days` (`... AND used_days + $1 <= quota_days`), membuat `mod_substitute_triggers`, dan mengisi `mod_attendance` metode `LEAVE` per hari (`ON CONFLICT DO NOTHING`).
5. **Keputusan**: kuota cukup? bentrok presensi? Jenis cuti tanpa baris kuota dapat diajukan tetapi **gagal disetujui** (`rows_affected = 0` → `QUOTA_EXCEEDED`), padahal BR-HR-03 mengizinkan jenis tanpa kuota.
6. **Approval**: keputusan oleh siapa pun di scope (tanpa guard, tanpa pengikatan user ↔ pegawai); status dibaca di luar transaksi dan `UPDATE` tanpa `AND status = 'PENDING'` (keputusan ganda dapat memotong saldo dua kali) (C-01, T-035).
7. **Status** (CHECK constraint): `PENDING` → `APPROVED`/`REJECTED`.
8. **Output**: saldo baru, pemicu guru pengganti, presensi `LEAVE`.
9. **Notifikasi**: **Missing**.
10. **Kegagalan**: saldo kurang → tolak. Pembatalan cuti yang sudah APPROVED: **Perlu Klarifikasi** (kembalikan saldo).

---

## P12. Presensi (Attendance)

1. **Aktor**: GTK/siswa (ditandai), petugas (manual), perangkat (QR/RFID/fingerprint), pengguna mobile (GPS).
2. **Trigger**: sesi mengajar dimulai, check-in, webhook sidik jari.
3. **Input**: `person_id`, `person_type`, `attendance_date`, `method`, `latitude`, `longitude` (untuk GPS).
4. **Tahapan**: validasi metode → (GPS) hitung jarak Haversine ke titik lembaga → catat presensi (`mod_attendance`) → sinkron ke `time_off` bila relevan.
5. **Keputusan**: jarak > radius → tolak. Sudah presensi hari itu → tolak/ubah [Perlu Klarifikasi].
6. **Approval**: koreksi presensi oleh petugas [REKOMENDASI].
7. **Status** (CHECK constraint `mod_attendance.status`): `PRESENT`, `CUTI_RESMI`, `ALPA`; metode `MANUAL/QR/RFID/GPS/FINGERPRINT/LEAVE`.
8. **Output**: data presensi harian, rekap.
9. **Notifikasi**: **Missing** (wali diberi tahu saat siswa tidak hadir).
10. **Kegagalan**: GPS tidak akurat → tolak dan minta metode lain. Webhook duplikat → idempoten [R].

---

## P13. Ujian Berbasis Komputer (CBT)

1. **Aktor**: guru (penyusun soal), admin ujian, siswa (peserta), pengawas.
2. **Trigger**: jadwal ujian dibuka.
3. **Input**: bank soal, ujian (durasi, jendela waktu), peserta.
4. **Tahapan**: susun soal (`cbt_questions`) → buat ujian (`cbt_exams`) → sesi (`cbt_exam_sessions`) → siswa mengerjakan (SEB/mobile/LAN) → pelanggaran dicatat (`cbt_anti_cheat_events`) → selesai → penilaian → berita acara (`cbt_proctor_reports`) → tanda tangan (P5).
5. **Keputusan**: waktu habis? pelanggaran melewati ambang? soal esai perlu penilaian manual?
6. **Approval**: pembatalan sesi atau nilai ulang diajukan ke approver [REKOMENDASI].
7. **Status** (CHECK constraint): sesi `SCHEDULED` → `OPEN` → `CLOSED`; attempt `IN_PROGRESS` → `SUBMITTED` → `GRADED`; mode `ONLINE`/`LAN_SYNC`. **Issue**: `submit_attempt` menerima skor dari klien dan `list_questions` membuka `answer_key` (C-05).
8. **Output**: nilai, berita acara bertanda tangan.
9. **Notifikasi**: **Missing**.
10. **Kegagalan**: koneksi terputus → Mode Lokal LAN (`cbt-lan-node`) [Perlu Klarifikasi: status sidecar]. Pengumpulan ganda → harus idempoten.

---

## P14. Penjaminan Mutu & Akreditasi (SPMI/SPME)

1. **Aktor**: Penjamin mutu (ADMIN/STAFF), auditor internal, pimpinan (RTM).
2. **Trigger**: siklus AMI dibuka, atau periode LKPS.
3. **Input**: standar, temuan, tindakan, notulen RTM, data dari modul lain untuk auto-populasi.
4. **Tahapan**: buat siklus AMI → temuan → tindakan korektif (PTK) → rapat tinjauan (RTM) → snapshot LKPS (auto-populasi dari modul akademik, dosen, dan kegiatan LPPM).
5. **Keputusan**: temuan ditutup bila tindakan selesai dan terverifikasi.
6. **Approval**: penutupan temuan oleh pimpinan [REKOMENDASI].
7. **Status** (CHECK constraint): siklus AMI `PLANNED/RUNNING/CLOSED`; temuan `OPEN/IN_PROGRESS/CLOSED` (tipe `KTS`/`OB`); akreditasi `DRAFT/SUBMITTED/ASSESSED`; hibah LPPM `PROPOSED/REVIEWED/APPROVED/CONTRACTED/MONEV/CLOSED/REJECTED`.
8. **Output**: laporan, snapshot LKPS.
9. **Notifikasi**: **Missing**.
10. **Kegagalan**: data sumber belum lengkap → snapshot tetap dibuat dengan penanda kekurangan [R].

---

## P15. Sinkronisasi PDDIKTI / Neo Feeder

1. **Aktor**: operator PT (admin), sistem (job sinkron).
2. **Trigger**: operator menjalankan sinkron (manual). Jadwal: **Missing**.
3. **Input**: konfigurasi (`pddikti_sync_configs`), data entitas lokal.
4. **Tahapan**: pre-flight (validasi data) → pemetaan entitas (`pddikti_entity_mappings`) → kirim ke Neo Feeder → simpan hasil job (`pddikti_sync_jobs`) → galat per baris → fallback Excel bila API gagal.
5. **Keputusan**: pre-flight gagal → hentikan. Galat sebagian → laporan, bukan batal total [R].
6. **Approval**: tidak ada.
7. **Status** (CHECK constraint): job `QUEUED` → `RUNNING` → `SUCCESS`/`FAILED` (tidak ada `PARTIAL`); arah `PUSH`/`PULL`; mode `NEO_FEEDER`/`EMIS_PENDIS`; transport memiliki `transport_status` dan `transport_attempts`.
8. **Output**: laporan job, data tersinkron.
9. **Notifikasi**: **Missing**.
10. **Kegagalan**: API tidak tersedia → fallback Excel. Kredensial salah → galat terklasifikasi (kode galat PDDIKTI **Perlu Klarifikasi**). Retry otomatis: **Missing** (tanpa scheduler).

---

## P16. Jurnal Ilmiah (Double-Blind Peer Review)

1. **Aktor**: penulis, editor, reviewer.
2. **Trigger**: penulis mengirim naskah.
3. **Input**: judul, abstrak, penulis, berkas.
4. **Tahapan**: naskah `SUBMITTED` → editor menugaskan reviewer (identitas penulis disembunyikan) → review (`jrn_peer_reviews`) → keputusan editor → revisi (bila perlu) → terima → terbitkan ke `jrn_issues`.
5. **Keputusan**: dua review setuju? Perlu revisi?
6. **Approval**: keputusan final oleh editor.
7. **Status** (CHECK constraint `jrn_submissions`): `SUBMITTED` → `UNDER_REVIEW` → `ACCEPTED`/`REJECTED` → `PUBLISHED` (tidak ada status `REVISION`; rekomendasi review: `ACCEPT/MINOR_REVISION/MAJOR_REVISION/REJECT`).
8. **Output**: terbitan, artikel.
9. **Notifikasi**: **Missing**.
10. **Kegagalan**: reviewer tidak merespons → reassign [R]. DOI: **Perlu Klarifikasi**.

---

## Ringkasan Status Transition

| Entitas | Status yang ditemukan di kode [AKTUAL] | Transisi utama |
|---|---|---|
| Approval request | PENDING, APPROVED, REJECTED, REVISION_REQUESTED | PENDING → APPROVED (langkah terakhir) / REJECTED / REVISION_REQUESTED; REVISION_REQUESTED → PENDING (`resubmit`) |
| Wallet | ACTIVE | — → ACTIVE (status lain: **Perlu Klarifikasi**) |
| Invoice | UNPAID, PARTIAL, PAID | UNPAID → PARTIAL → PAID |
| Sign document | (tertanda saat terbit) | — → SIGNED |
| Leave request | SUBMITTED, APPROVED, REJECTED | SUBMITTED → APPROVED/REJECTED |
| Expense claim | SUBMITTED, APPROVED, PAID (**Perlu Klarifikasi** nama pasti) | SUBMITTED → APPROVED → PAID |

Status yang disebut dokumen tetapi belum terverifikasi di kode: `DRAFT` ditemukan pada 12 tempat (kemungkinan letters/CBT), lihat `05-gap-and-recommendations.md` bagian Perlu Klarifikasi.

---

## Exception & Alternate Flow Umum

| Kondisi | Penanganan yang diharapkan | Status di kode |
|---|---|---|
| Request duplikat | `Idempotency-Key` → balas hasil awal | Ada pada router transaksi |
| Tenant tidak cocok | Tolak (RLS + scope) | Ada |
| Modul belum aktif | `MODULE_NOT_ENABLED` | Ada |
| Dependensi belum aktif | Pasang otomatis (efek samping, H-04) | Ada, perlu dibatasi |
| Outbox macet | Retry + dead-letter | **Missing** (C-03) |
| Notifikasi gagal | Retry + log | **Missing** |
| Job terjadwal | Scheduler + lock | **Missing** |
