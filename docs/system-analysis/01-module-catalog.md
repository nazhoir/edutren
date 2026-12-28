# 01 — Module Catalog

> **Digantikan sebagian (2026-12-11).** Ketentuan per modul (fitur, halaman, form, tombol, operasi massal, CRUD,
> status, aturan, hak akses) kini ada di [`docs/modules/`](../modules/README.md), satu berkas per modul, dengan
> lampiran yang dibangkitkan dari kode dan diperiksa CI (`python tools/analysis/gen_module_specs.py --check`).
> Bagian A–E di bawah adalah potret audit 2026-12-09 dan tidak lagi diperbarui; bila berbeda, ikuti `docs/modules/`.

Katalog ini memetakan **34 `ModuleCode`** (`backend/crates/edutren-shared/src/modules.rs`) ke crate, route, tabel, dan UI. Untuk setiap modul: **A** overview, **B** menu & navigasi, **C** halaman & UI, **D** form, **E** aksi.

Legenda:
- `r` = jumlah deklarasi `.route(` di `lib.rs` crate; `q` = jumlah query SQL. Ukuran ini dipakai sebagai indikator kedalaman, bukan bukti fungsi.
- **Status**: Existing (backend + konfigurasi UI generik), Partial (backend saja).
- Nilai dalam tanda kurung `[F]` adalah fakta dari kode. Tanpa tanda itu berarti rancangan/rekomendasi, atau **Perlu Klarifikasi**.

Ringkasan cepat:

| # | ModuleCode | Crate | Prefix API | r | q | Lines | Status | UI web | Mobile |
|---|---|---|---|--:|--:|--:|---|---|---|
| 1 | invoicing | mod-invoicing | /invoicing | 3 | 5 | 337 | Existing | ya | — |
| 2 | accounting | mod-accounting | /accounting | 5 | 9 | 378 | Existing | ya | — |
| 3 | expenses | mod-expenses | /expenses | 2 | 6 | 220 | Existing | ya | expenses.tsx |
| 4 | wallet | mod-wallet | /wallet | 11 | 19 | 987 | Existing | ya | wallet.tsx |
| 5 | pos | mod-pos | /pos | 1 | 3 | 257 | Existing | ya | — |
| 6 | inventory | mod-inventory | /inventory | 4 | 8 | 310 | Existing | ya | — |
| 7 | assets | mod-assets | /assets | 5 | 5 | 282 | Existing | ya | — |
| 8 | employees | mod-employees | /employees | 3 | 5 | 598 | Existing | ya | — |
| 9 | recruitment | mod-recruitment | /recruitment | 3 | 6 | 471 | Existing | ya | — |
| 10 | time_off | mod-time-off | /time_off | 4 | 9 | 390 | Existing | ya | — |
| 11 | payroll | mod-payroll | /payroll | 3 | 6 | 285 | Existing | ya | — |
| 12 | appraisals | mod-appraisals | /appraisals | 3 | 4 | 214 | Existing | ya | — |
| 13 | approvals | mod-approvals | /approvals | 4 | 8 | 698 | Existing | ya | approvals.tsx |
| 14 | sign | mod-sign | /sign | 5 | 3 | 350 | Existing | ya | sign.tsx |
| 15 | letters | mod-letters | /letters | 2 | 3 | 159 | Existing | ya | — |
| 16 | id_cards | mod-id-cards | /id_cards | 3 | 5 | 241 | Existing | ya | ecard.tsx |
| 17 | website | mod-website | /website, /blog | 12 | 11 | 987 | Partial | — | — |
| 18 | blog | mod-website (blog_router) | /blog | — | — | — | Partial | — | — |
| 19 | elearning | mod-elearning | /elearning | 6 | 7 | 734 | Partial | — | — |
| 20 | cbt | mod-cbt | /cbt | 9 | 12 | 913 | Partial | — | — |
| 21 | library | mod-library | /library | 6 | 9 | 638 | Partial | — | — |
| 22 | students | mod-students | /students | 2 | 6 | 245 | Existing | ya | — |
| 23 | attendance | mod-attendance | /attendance | 2 | 2 | 239 | Existing | ya | absen.tsx |
| 24 | academic | mod-academic | /academic | 15 | 32 | 2132 | Partial | — | — |
| 25 | teaching_modules | mod-teaching-modules | /teaching_modules | 4 | 8 | 341 | Partial | — | — |
| 26 | counseling | mod-counseling | /counseling | 6 | 8 | 641 | Partial | — | — |
| 27 | student_affairs | mod-student-affairs | /student_affairs | 9 | 11 | 816 | Partial | — | — |
| 28 | industry | mod-industry | /industry | 5 | 6 | 594 | Partial | — | — |
| 29 | boarding | mod-boarding | /boarding | 7 | 11 | 715 | Partial | — | — |
| 30 | pddikti_connector | mod-pddikti | /pddikti | 6 | 7 | 766 | Partial | — | — |
| 31 | repository | mod-repository | /repository | 6 | 7 | 638 | Partial | — | — |
| 32 | journal | mod-journal | /journal | 7 | 9 | 766 | Partial | — | — |
| 33 | quality_assurance | mod-qa | /qa | 17 | 17 | 1504 | Partial | — | — |
| 34 | lppm_activities | mod-qa (lppm_router) | /lppm | — | — | — | Partial | — | — |

Catatan: modul `higher_ed` (`mod-higher-ed`, `/higher_ed`, 14 route, 17 query, 1.533 baris) juga digerbang `ModuleCode::Academic` (lihat SYSTEM_ANALYSIS §19 no. 2). Ia **tidak** termasuk 34 kode di atas tetapi dihitung sebagai bagian `academic` pada UI/route. Dalam inventaris, dianggap bagian dari modul 24.

Catatan jumlah: 18 Existing + 16 Partial = 34 ✓.

---

## Modul Keuangan

### 1. Invoicing — `invoicing`

**A. Overview**
- Tujuan: tagihan siswa (SPP, syahriah, UKT) dengan pembayaran dan ledger. Sesuai rencana Fase 1: *Single Invoice + Split Ledger*, Payment Gateway VA/QRIS (`docs/01 Task.md`).
- Pengguna: bendahara/finance (`FINANCE_ROLES`), siswa/wali (lihat gap, role-scoped view belum diverifikasi).
- Hubungan: `students` (sumber `student_id`), `wallet` (auto-debit), `accounting` (jurnal), `approvals` (`module_code` = invoicing), `expenses` menyebut invoicing sebagai sumber persetujuan.
- Status: **Existing** (backend `mod_invoices`, `mod_invoice_ledgers` [F]; UI generik [F]). VA/QRIS belum terintegrasi [F].

**B. Menu & navigasi**
- Keuangan → Tagihan. Breadcrumb: Beranda › Keuangan › Tagihan › {nomor tagihan}. Halaman detail belum ada (generik).

**C. Halaman**
- Daftar tagihan (List) + modal buat tagihan. Kolom: Nomor, Total (sen), Dibayar (sen), Status. Tidak ada filter/pencarian/sorting/pagination di konfigurasi [F]; **Perlu Klarifikasi** apakah tersedia di komponen generik.
- Status indikator: teks (sesuai DESIGN §Komposisi). Status tagihan: lihat workflow (`ACTIVE`, `PAID` ditemukan di kode).
- Empty/loading/error: memakai `EmptyState`, `LoadingState`, `ErrorState` [F].

**D. Form**
| Field | Tipe | Wajib | Catatan |
|---|---|---|---|
| student_id | text (UUID) | ya | "UUID dari modul students" [F] |
| item_label | text | ya | contoh "SPP" [F] |
| amount_minor | number (sen) | ya | integer, `i64` [F] |

- Validasi backend: nilai > 0, `student_id` ada di scope aktif [R] (**Perlu Klarifikasi** di handler).
- Aksi pembayaran (`pay`): channel `CASH | VA | QRIS`, amount_minor [F].

**E. Aksi**
| Aksi | Siapa | Prasyarat | Perubahan data | Status sebelum → sesudah |
|---|---|---|---|---|
| Buat tagihan | FINANCE (rekomendasi; **kode: tanpa guard**) | siswa ada di scope | insert `mod_invoices` + item di `mod_invoice_ledgers`; nomor dari `SequenceNumberEngine` | — → `UNPAID` [F: CHECK `UNPAID/PARTIAL/PAID`] |
| Bayar (CASH/VA/QRIS/WALLET) | FINANCE (rekomendasi; **kode: tanpa guard**) | sisa tagihan > 0, jumlah ≤ sisa | update `paid_minor`, `status`, `channel`; audit `PAYMENT_RECORDED` | `UNPAID/PARTIAL` → `PARTIAL` atau `PAID`. **Issue**: baca-lalu-tulis tanpa kunci (lost update) dan tanpa riwayat pembayaran (C-06) |
| Auto-debit dari dompet | via `wallet` (`FINANCE_WRITE`, mandat aktif `mod_wallet_mandates`) | saldo cukup, dalam batas periode mandat | satu transaksi: debit wallet + `mod_invoice_payments` + `paid_minor` | — (C-06 sebagian, tugas F4.07) |

Notifikasi kepada wali setelah pembayaran: **Missing** (tidak ada notification service).

### 2. Accounting — `accounting`

**A. Overview**
- Tujuan: buku besar, jurnal, dan akun (ISAK 35, SAK EP, RAPBS/RKAS, SPJ BOS dalam dokumen produk [F: `docs/README.md`]). Kode yang ada baru mencakup akun dan jurnal dasar.
- Pengguna: finance/akuntansi.
- Hubungan: `invoicing`, `expenses`, `pos`, `wallet` (liabilitas dana titipan), `assets` (penyusutan, belum diverifikasi).
- Status: **Existing** (dasar). Tabel `mod_budgets` ada di migrasi [F]. RAPBS/RKAS, SPJ BOS, dan laporan keuangan: **Perlu Klarifikasi** (belum diinspeksi per handler).

**B. Menu:** Keuangan → Akuntansi → {Bagan Akun, Jurnal, Anggaran}. Halaman Bagan Akun dan Jurnal baru tersedia sebagai daftar generik.

**C. Halaman:** List akun (kolom Kode, Akun, Kategori). Jurnal: daftar (`journal_number`, `description`, `created_at`) — endpoint `list_journals` memakai `LIMIT 200` tanpa keyset [F].

**D. Form Akun**
| Field | Tipe | Wajib | Validasi |
|---|---|---|---|
| code | text | ya | unik per scope [R] |
| name | text | ya | — |
| category | select | ya | backend: `ASSET, LIABILITY, EQUITY, REVENUE, EXPENSE` [F] |

Catatan: UI memberi opsi kategori yang sama, tetapi konfigurasi UI memuat `category` `select` yang dipotong pada pembacaan (**Perlu Klarifikasi** daftar lengkapnya).

**E. Aksi:** Buat akun (`create_account`), baca daftar akun/jurnal. Buat jurnal manual: **Perlu Klarifikasi**. Prinsip double-entry (debit = kredit) dan period lock: **Missing** [R].

### 3. Expenses — `expenses`

**A. Overview:** klaim biaya pegawai (nota) → persetujuan → pembayaran dari kas/payroll (`docs/07-…`, roadmap Fase 2). Status: **Existing** (`mod_expense_claims` [F]).

**B. Menu:** Keuangan → Klaim Biaya. Mobile: `expenses.tsx` (foto nota).

**C. Halaman:** List klaim (Pegawai, Jumlah, Status, Persetujuan) + aksi Bayar.

**D. Form:** employee_id (UUID), amount_minor (sen), receipt_key (kunci nota di storage), note. Validasi: jumlah > 0 [R].

**E. Aksi**
| Aksi | Siapa | Prasyarat | Perubahan | Status |
|---|---|---|---|---|
| Ajukan klaim | Pegawai (diri sendiri) | nota terunggah | insert + approval request | — → `SUBMITTED` |
| Setujui / tolak | via `approvals` (request dibuat **tanpa kategori**, sehingga peran approver tidak diperiksa; pengaju dapat menyetujui sendiri) | approval `PENDING` | update `mod_approval_requests` | approval `PENDING` → `APPROVED/REJECTED`. **Status klaim tidak ikut berubah** (C-03) |
| Bayar | siapa pun di scope (**kode: tanpa guard**) | approval `APPROVED` (dibaca dari tabel approval) | `status = 'PAID'`; audit `CLAIM_PAID`; tanpa jurnal dan tanpa catatan kas | `PENDING` → `PAID` (status `APPROVED` tidak pernah ditulis) |

Catatan: `approval_id` menghubungkan klaim ke `approvals`. Status klaim hanya pernah `PENDING` lalu `PAID`; payroll menjumlahkan klaim berstatus `APPROVED`, sehingga reimburse selalu 0 (temuan H-11; belum diverifikasi ulang, tugas F4.06). Deteksi nota ganda hanya memakai `receipt_key`; kolom hash dan nomor nota belum dipakai (BR-FIN-04).

### 4. Wallet — `wallet`

**A. Overview:** dompet cashless (kartu RFID/QR, sidik jari), tabungan, dan top-up/debit. Tabel `mod_wallets`, `mod_wallet_transactions`, `mod_savings`, `mod_savings_withdrawals` [F]. Crate terbesar di keuangan (11 route, 19 query).

**B. Menu:** Keuangan → Dompet. Halaman daftar dompet + aksi.

**C. Halaman:** List dompet (Pemegang, Saldo sen, Kartu, Status). Halaman transaksi per dompet: **Partial** (tabel ada, UI belum terlihat).

**D. Form Dompet**
| Field | Tipe | Wajib | Catatan |
|---|---|---|---|
| person_id | UUID | ya | |
| person_type | select GTK/STUDENT | ya | |
| card_uid | text | tidak | kartu RFID |
| fingerprint_template | text | tidak | template biometrik (sensitif, **R**: enkripsi at-rest) |

Form Top-up: amount_minor (sen). Form Debit: amount_minor, card_uid. Bayar tagihan: invoice_id.

**E. Aksi**
| Aksi | Siapa | Prasyarat | Perubahan | Status |
|---|---|---|---|---|
| Buat dompet | FINANCE | person ada, belum punya dompet aktif | insert wallet | — → ACTIVE [F: status ACTIVE ditemukan] |
| Top-up | FINANCE/KASIR | dompet aktif | ledger kredit, saldo naik | — |
| Debit | KASIR (via POS) | saldo ≥ jumlah | ledger debit, saldo turun | — |
| Auto-debit tagihan | sistem/FINANCE | saldo cukup, tagihan belum lunas | debit + tandai tagihan lunas | — |

Business rule: saldo tidak boleh negatif dan operasi harus atomik [F: `GUIDELINE`/NFR `presisi atomik dompet`]. Idempotency wajib untuk debit [F: router transaksi].

### 5. POS — `pos`

**A. Overview:** kasir offline-first (tunai, QRIS, kartu/sidik jari via `wallet`). Sidecar `pos-hardware-bridge` untuk perangkat [F: `backend/services/pos-hardware-bridge`]. Status: **Existing** (1 route, 257 baris) namun alurnya lengkap dan atomik: debit dompet, potong stok, dan catat penjualan dalam satu transaksi; tetap berjalan saat Inventory nonaktif (BR-OPS-01); idempoten lewat `client_nonce` unik [F].

**B. Menu:** Keuangan → Kasir. Halaman kasir (form transaksi).

**C. Halaman:** Kasir (form cepat), riwayat penjualan (List: Nomor, Metode, Total, Nonce).

**D. Form Transaksi**
| Field | Tipe | Wajib | Catatan |
|---|---|---|---|
| item_id | UUID | ya | barang di `mod_inventory_items` |
| quantity | number | ya | > 0 [R] |
| price_minor | number (sen) | ya | integer [F] |
| payment_method | select CASH/QRIS/WALLET_CARD | ya | [F] |
| client_nonce | text | ya | idempotency perangkat [F] |
| wallet_id / card_uid | UUID / text | kondisional | wajib bila WALLET_CARD [R] |

**E. Aksi:** Buat penjualan (izin `FinanceWrite` di `create_sale`; harga dari klien: H-13, belum diverifikasi ulang). Potong stok otomatis ke `inventory`: **sudah ada** dan atomik dengan debit dompet [F: `deduct_stock_tx`]. Batal/retur (void): **Missing** (H-13; belum diverifikasi ulang, tugas F4.07). Jurnal penjualan ke `accounting`: **Missing** (belum diverifikasi ulang). **Issue**: `price_minor` dikirim klien (inventory tidak punya kolom harga) (H-13, T-046).

### 6. Inventory — `inventory`

**A. Overview:** multi-gudang, stok, stok opname. Tabel `mod_inventory_warehouses`, `mod_inventory_items`, `mod_inventory_stock` [F]. Status: **Existing**.

**B. Menu:** Operasional → Inventori → {Gudang, Barang, Stok}.

**C. Halaman:** List barang (SKU, Nama, Gudang, Stok). Filter per gudang: **Perlu Klarifikasi**.

**D. Form Barang:** warehouse_id (select dari gudang), sku (unik per scope [R]), name, unit. **Penyesuaian stok:** quantity_delta (number, boleh negatif; hasil stok tidak boleh < 0 [R]).

**E. Aksi:** Buat barang, sesuaikan stok (`adjust`). Stok opname (sesi, berita acara): **Missing** [F: tidak terlihat]. Transfer antargudang: **Missing**.

### 7. Assets — `assets`

**A. Overview:** inventaris aset ber-QR, penyusutan, tiket kerusakan, peminjaman [F: `mod_assets`, `mod_asset_loans`, `mod_asset_tickets`]. Status: **Existing**.

**B. Menu:** Operasional → Aset → {Daftar Aset, Tiket Kerusakan, Peminjaman}.

**C. Halaman:** List aset (Kode, Aset, Nilai sen, Status). Aksi per baris: Tiket Rusak, Pinjamkan.

**D. Form Aset**
| Field | Tipe | Wajib |
|---|---|---|
| asset_code | text | ya (unik per scope [R]) |
| name | text | ya |
| purchase_minor | number (sen) | ya |
| useful_life_months | number | ya |
| acquired_at | date | ya |

Form Tiket Rusak: note. Form Pinjam: borrower, due_at (date).

**E. Aksi:** Buat aset; buat tiket rusak (`tickets`); pinjamkan (`loans`). Penyusutan otomatis: **Missing** (butuh scheduler). Kembalikan pinjaman: **Perlu Klarifikasi**.

---

## Modul SDM

### 8. Employees — `employees`

**A. Overview:** profil induk pegawai (GTK) dengan NIK, pendidikan, validasi ijazah, dan alur SK [F: `docs/00 REFERENCE/01-Alur Tambah GTK.md`]. Tabel `mod_employees`, `mod_employee_educations`. Status: **Existing**.

**B. Menu:** SDM → Pegawai. Halaman detail pegawai: **Missing** (daftar generik saja).

**C. Halaman:** List (NIK, Nama, Jabatan, Status). Aksi per baris: Buat SK.

**D. Form Pegawai**
| Field | Tipe | Wajib | Validasi |
|---|---|---|---|
| nik | text | ya | 16 digit [F placeholder; validasi kode **Perlu Klarifikasi**] |
| full_name | text | ya | — |
| birth_date | date | ya | ISO |
| education | text | ya | pendidikan terakhir; ijazah tervalidasi di alur docs [R] |
| position | text | ya | — |

**E. Aksi**
| Aksi | Siapa | Prasyarat | Perubahan | Status |
|---|---|---|---|---|
| Tambah pegawai | HR (`HR_ROLES`) | NIK unik | insert | — → ACTIVE |
| Buat SK | HR | pegawai aktif | buat surat via `letters`, kirim ke `sign` | — |
| Nonaktifkan | HR | — | update status | ACTIVE → INACTIVE [R] |

Catatan: `HR_ROLES` tidak terpanggil di `create_*` handler yang dibaca (lihat C-01 pada `05-gap-and-recommendations.md`).

### 9. Recruitment — `recruitment`

**A. Overview:** kanban pelamar → konversi 1-klik ke pegawai (roadmap Fase 3). Tabel `mod_applicants` [F]. Status: **Existing** (UI config ada, rinci belum diinspeksi).

**B. Menu:** SDM → Rekrutmen (kanban **Missing**; saat ini daftar).

**C. Halaman:** List pelamar. Kanban board: **Missing**.

**D. Form:** Konfigurasi `recruitment` ada di `/modules/[code]` [F], rincian field **Perlu Klarifikasi**.

**E. Aksi:** Tambah pelamar, ubah tahap, konversi ke pegawai (`employees`). Konversi: **Perlu Klarifikasi** (dugaan belum ada endpoint terpisah).

### 10. Time Off — `time_off`

**A. Overview:** kuota PTO/cuti, sinkron attendance, dan pemicu guru pengganti (`substitute_triggers`) [F: `mod_leave_requests`, `mod_time_off_balances`, `mod_substitute_triggers`].

**B. Menu:** SDM → Cuti & Izin.

**C. Halaman:** List pengajuan (Pegawai, Jenis, Mulai, Selesai, Status) + aksi Putuskan. Saldo kuota: **Perlu Klarifikasi** tampilannya.

**D. Form:** employee_id (text), leave_type (default `PTO`), start_date, end_date (date), reason. Validasi: end_date ≥ start_date, saldo cukup [R].

**E. Aksi**
| Aksi | Siapa | Prasyarat | Perubahan | Status |
|---|---|---|---|---|
| Ajukan cuti | izin `SelfService` (`create_request`); pengikatan user↔pegawai belum diverifikasi (H-12) | tidak bentrok dengan presensi, kuota cukup bila ada baris kuota | insert `mod_leave_requests` | — → `PENDING` [F: CHECK `PENDING/APPROVED/REJECTED`] |
| Putuskan | izin `Approve` atau `HrWrite` (`decide`); larangan keputusan oleh pemohon belum diverifikasi | status `PENDING` (dibaca di luar transaksi; `UPDATE` tanpa `AND status='PENDING'`) | potong `used_days` (bila `APPROVED`), buat `substitute_triggers`, isi presensi `LEAVE` | `PENDING` → `APPROVED/REJECTED`. Pegawai dapat memutuskan cutinya sendiri; keputusan ganda dapat memotong saldo dua kali (temuan lama; belum diverifikasi ulang, tugas F4.06) |

### 11. Payroll — `payroll`

**A. Overview:** slip gaji, jam mengajar/guru pengganti, klaim expenses, BPJS dan PPh21 [F: roadmap; tabel `mod_payroll_runs`, `mod_payslips`]. Status: **Existing** (dasar). BPJS/PPh21: **Perlu Klarifikasi**.

**B. Menu:** SDM → Penggajian → {Periode, Slip}.

**C. Halaman:** List periode (run). Detail slip: **Missing** sebagai halaman khusus.

**D. Form:** konfigurasi `payroll` ada di `/modules/[code]`; rincian field **Perlu Klarifikasi**.

**E. Aksi:** Jalankan penggajian (run), kunci periode, cetak slip. Kunci periode dan penomoran slip: **Perlu Klarifikasi**. Dampak ke `accounting` (beban gaji): **Missing** [R].

### 12. Appraisals — `appraisals`

**A. Overview:** KPI dan supervisi akademik. Tabel `mod_appraisal_cycles`, `mod_appraisals` [F]. Status: **Existing** (dasar).

**B. Menu:** SDM → Penilaian Kinerja.

**C. Halaman:** List siklus penilaian dan penilaian per pegawai.

**D. Form:** konfigurasi di `/modules/[code]`; rincian **Perlu Klarifikasi**.

**E. Aksi:** Buat siklus, isi penilaian, finalisasi. Finalisasi & kunci: **Perlu Klarifikasi**.

---

## Modul Governance

### 13. Approvals — `approvals`

**A. Overview:** mesin persetujuan dinamis lintas modul (Fase 1). Tabel `mod_approval_categories`, `mod_approval_requests`, `mod_approval_steps` [F]. Bridge: `ApprovalBridge` di `edutren-shared` menulis outbox [F]. Status: **Existing**. **Issue**: outbox tanpa konsumen (C-03).

**B. Menu:** Persetujuan (beranda pengguna). Mobile: `approvals.tsx`.

**C. Halaman:** List permintaan (Modul, Tahap, Status). Badge tahap dan status sesuai DESIGN (teks, bukan warna saja).

**D. Form Permintaan**
| Field | Tipe | Wajib | Opsi |
|---|---|---|---|
| module_code | select | ya | employees, letters, invoicing, expenses |
| entity_id | UUID | ya | |
| stage | text | ya | placeholder `REVIEW` |

Form Keputusan: decision (APPROVED/REJECTED), note (wajib bila REJECTED [R]).

**E. Aksi**
| Aksi | Siapa | Prasyarat | Perubahan | Status |
|---|---|---|---|---|
| Ajukan | pengaju | entitas dalam status siap | insert request + step | — → PENDING |
| Putuskan (`APPROVED`/`REJECTED`/`REVISE`) | peran sesuai langkah (`role_matches_step`) bila request punya kategori; **tanpa pemeriksaan peran bila tanpa kategori** | status `PENDING` (`FOR UPDATE`) | update status/`current_step`; audit `DECIDE` | `PENDING` → `PENDING` (langkah berikut) / `APPROVED` / `REJECTED` / `REVISION_REQUESTED` |
| Kirim ulang (`resubmit`) | hanya pemohon | status `REVISION_REQUESTED` | reset ke langkah 1 | `REVISION_REQUESTED` → `PENDING` |
| Batalkan | — | — | **Missing**: tidak ada endpoint; `CANCELLED` bukan nilai CHECK (M-14, tugas F4.07) | — |

Notifikasi ke approver dan pengaju: **Missing** (H-02).

### 14. Sign — `sign`

**A. Overview:** tanda tangan elektronik PDF bersegel SHA-256 + QR verifikasi [F]. Tabel `mod_sign_documents`. Status: **Existing**.

**B. Menu:** Governance → Tanda Tangan. Mobile: `sign.tsx`.

**C. Halaman:** List dokumen (Judul, SHA-256, Ditandatangani). Halaman verifikasi publik via QR: **Perlu Klarifikasi** (`pdf_qr.rs` menyediakan kemampuan QR).

**D. Form:** title (text, wajib), content (textarea, wajib).

**E. Aksi:** Terbitkan (menghasilkan PDF, hash, QR). Verifikasi ulang hash: **Perlu Klarifikasi**. Dokumen yang sudah bersegel tidak boleh diubah [R].

### 15. Letters — `letters`

**A. Overview:** pembuat surat, SK, dan perizinan dengan nomor surat otomatis dari `SequenceNumberEngine` [F]. Tabel `mod_letters`. Status: **Existing**.

**B. Menu:** Governance → Surat & SK.

**C. Halaman:** List surat (Nomor, Judul, Status tanda tangan).

**D. Form:** title (wajib), body (textarea, wajib). Nomor surat: dibuat sistem (`letter_number`).

**E. Aksi:** Buat surat, ajukan approval, tanda tangani (`sign`). Nomor surat hanya terbentuk saat terbit [R]; **Perlu Klarifikasi** kapan nomor dikunci.

### 16. ID Cards — `id_cards`

**A. Overview:** editor kartu 2 sisi (CR80/kustom), cetak massal, E-Card, siklus RFID/QR [F: `mod_id_card_templates`, `mod_id_cards`]. Status: **Existing** (data), editor visual **Missing** [F: UI hanya daftar].

**B. Menu:** Identitas → Kartu Identitas. Mobile: `ecard.tsx`.

**C. Halaman:** List kartu (Pemegang, UID, QR, Status) + aksi Cabut.

**D. Form:** person_id (UUID), holder_name, card_uid (opsional).

**E. Aksi:** Terbitkan kartu, cabut (`revoke`). Cetak massal: **Missing**. Rotasi QR: **Perlu Klarifikasi**.

---

## Modul Akademik & Kesiswaan

### 17. Students — `students`

**A. Overview:** Buku Induk (NIK) dan impor siswa dari Excel (`TabularStreamEngine`) [F]. Tabel `mod_students`. Endpoint `/import` [F]. Status: **Existing**.

**B. Menu:** Kesiswaan → Peserta Didik.

**C. Halaman:** List siswa (NIK, Nama, Kelas, Status). Impor: tombol unggah (**Perlu Klarifikasi** UI).

**D. Form Siswa**
| Field | Tipe | Wajib | Validasi |
|---|---|---|---|
| nik | text | ya | 16 digit (placeholder [F]) |
| full_name | text | ya | — |
| birth_date | date | ya | ISO |
| grade | text | ya | kelas (sumber dropdown belum jelas: **Perlu Klarifikasi**; seharusnya dari `edu_grade_levels`) |

**E. Aksi:** Tambah siswa, impor (Excel), ubah status. Pendaftaran PPDB: endpoint publik `/api/v1/auth/ppdb-register` sudah ada [F: `edutren-identity/src/auth/mod.rs:106`], tetapi alur seleksi, kuota, dan PPDB Hibrida (bundling & pilihan cadangan) **Perlu Klarifikasi**.

### 18. Attendance — `attendance`

**A. Overview:** presensi harian, sesi mengajar, QR/RFID, GPS, webhook sidik jari [F]. Haversine untuk GPS [F: `distance_meters`]. Tabel `mod_attendance`. Status: **Existing** tipis (2 route, 2 query).

**B. Menu:** Kesiswaan → Presensi. Mobile: `absen.tsx`.

**C. Halaman:** List presensi per tanggal (ID Orang, Jenis, Metode, Check-in).

**D. Form**
| Field | Tipe | Wajib | Catatan |
|---|---|---|---|
| person_id | UUID | ya | |
| person_type | select GTK/STUDENT | ya | |
| attendance_date | date | ya | |
| method | select MANUAL/QR/RFID/GPS/FINGERPRINT | ya | |
| latitude, longitude | number | kondisional | wajib bila GPS [R] |

**E. Aksi:** Catat presensi (manual, QR, RFID, GPS, webhook). Geofence GPS memakai koordinat dan `geofence_radius_m` institusi (default 100 m) [F]. Presensi ganda pada hari yang sama dicegah `UNIQUE (scope_id, person_id, attendance_date)` [F]. Metode `LEAVE` diisi otomatis dari cuti disetujui [F].

### 19. Academic — `academic`

**A. Overview:** inti akademik adaptif 4 rumpun (Multi-level, peminatan, rombel, moving class, multi-kurikulum, jadwal, penilaian, multi-rapor, dispensasi) [F: `docs/00 REFERENCE/03`]. Tabel `edu_*`, `grd_*`, `rpt_*`, `cur_*`. Crate terbesar (2.132 baris, 32 query, 15 route). Status: **Partial** (backend kuat, UI belum ada).

**B. Menu (rekomendasi):** Akademik → {Periode, Tingkat, Peminatan, Rombel, Kurikulum, Jadwal, Penilaian, Rapor}. Lihat SYSTEM_ANALYSIS §8.

**C. Halaman (rekomendasi):** Periode akademik (satu aktif, invarian `is_active`), Rombel & anggota (`PRIMARY_HOMEROOM` maksimal satu per periode [F: `uq_edu_study_group_primary`]), Jadwal (deteksi bentrok), Penilaian (input nilai), Rapor.

**D. Form (ringkas, dari glosarium [F])**
- Periode akademik: nama, tanggal mulai/selesai, is_active (hanya satu aktif per workspace).
- Rombel: nama, tingkat, periode, wali kelas. Membership: jenis `PRIMARY_HOMEROOM` / `ELECTIVE_MOVING_CLASS`.
- Kurikulum: nama (unik per workspace), kerangka.
- Penilaian: `score` (f64 — lihat L-01), komponen nilai, remedial otomatis.
Rincian field: **Perlu Klarifikasi** (tidak diinspeksi per handler).

**E. Aksi:** Buat periode, aktifkan periode (satu saja, dua langkah: nonaktifkan semua lalu aktifkan target [F: GUIDELINE §4.6]), buat rombel, tambah anggota, input nilai, cetak rapor. Jadwal anti-bentrok: **Perlu Klarifikasi**.

### 20. Teaching Modules — `teaching_modules`

**A. Overview:** modul ajar 1-klik + generator AI, lalu terbit ke LMS dan CBT [F: roadmap; tabel `cur_teaching_modules`]. Status: **Partial**. Generator AI: **Missing** (tidak ditemukan integrasi LLM di backend).

**B. Menu:** Akademik → Modul Ajar.

**C. Halaman:** Daftar modul ajar (Judul, Mapel, Status terbit).

**D. Form:** Judul, mapel, tingkat, isi (**Perlu Klarifikasi**).

**E. Aksi:** Buat, edit, terbitkan ke LMS/CBT. Terbit: **Perlu Klarifikasi** (endpoint lintas modul).

### 21. E-Learning (LMS) — `elearning`

**A. Overview:** ruang kelas harian, materi, tugas, kuis, remedial otomatis [F: `lms_courses`, `lms_lessons`, `lms_assignments`, `lms_quizzes`, `lms_enrollments`, `lms_class_announcements`]. Status: **Partial** (6 route, 7 query, 734 baris; UI belum ada).

**B. Menu (rekomendasi):** Pembelajaran → Kelas Saya / Kelola Kelas.

**C. Halaman (rekomendasi):** Daftar kelas, detail kelas (materi, tugas, kuis, pengumuman), pengumpulan tugas, hasil kuis.

**D. Form:** Kelas (judul, mapel, rombel), Materi (judul, konten, lampiran via storage), Tugas (judul, deadline, bobot), Kuis (soal, batas waktu), Pengumuman (judul, isi). Rincian: **Perlu Klarifikasi**.

**E. Aksi:** Buat/terbitkan kelas, enroll siswa (`lms_enrollments`), kumpulkan tugas, nilai kuis, buat remedial otomatis (`grd_remedial_logs`). Notifikasi tugas: **Missing**.

### 22. CBT — `cbt`

**A. Overview:** bank soal lintas unit, ujian, sesi, anti-curang (SEB/mobile), Mode Lokal LAN (sidecar `cbt-lan-node`), berita acara ber-tanda-tangan [F: `cbt_*` 7 tabel]. Status: **Partial** (9 route, 12 query, 913 baris).

**B. Menu (rekomendasi):** Ujian → {Bank Soal, Ujian, Sesi, Berita Acara}.

**C. Halaman (rekomendasi):** Bank soal, editor soal, jadwal ujian, monitoring sesi, hasil & berita acara. Halaman ujian untuk siswa: **Missing** di web (mobile/SEB).

**D. Form:** Soal (teks, pilihan, kunci, bobot), Ujian (judul, mapel, durasi, jendela waktu, aturan anti-curang), Sesi (ruang, pengawas). Rincian: **Perlu Klarifikasi**.

**E. Aksi:** Buat soal, buat ujian, mulai sesi, catat pelanggaran (`cbt_anti_cheat_events`), tutup & buat berita acara (tanda tangan via `sign`). Penilaian otomatis: **Perlu Klarifikasi**.

### 23. Library (e-Perpus) — `library`

**A. Overview:** katalog ISBN/DDC, sirkulasi, denda, bebas pustaka, e-book reader [F: `lib_*` 5 tabel]. Status: **Partial** (6 route, 9 query).

**B. Menu:** Perpustakaan → {Katalog, Sirkulasi, Denda, E-Book}.

**C. Halaman:** Katalog (judul, ISBN, stok eksemplar), sirkulasi (pinjam/kembali), daftar denda.

**D. Form Buku:** judul, ISBN, DDC, pengarang, jumlah eksemplar. Form Sirkulasi: anggota, eksemplar, tanggal pinjam/jatuh tempo.

**E. Aksi:** Tambah buku/eksemplar, pinjam, kembali, hitung denda, cetak bebas pustaka. Denda: kolom DB `NUMERIC(12,2)` (tepat) tetapi DTO Rust memakai **f64** dan SELECT `::float8` (M-16; belum ditugaskan, lihat 05 §4.3).

### 24. Counseling (BK) — `counseling`

**A. Overview:** BK kolaboratif, early warning, minat-bakat, home visit, panggilan wali [F: `bk_*` 5 tabel]. Status: **Partial**.

**B. Menu:** Kesiswaan → Bimbingan Konseling → {Kasus, Sesi, Kunjungan, Panggilan Wali}.

**C. Halaman:** Daftar kasus (rahasia, akses terbatas), sesi konseling, kunjungan rumah.

**D. Form Kasus:** siswa, kategori, deskripsi (**sensitif**), tingkat kerahasiaan [R]. Rincian: **Perlu Klarifikasi**.

**E. Aksi:** Buka kasus, catat sesi, minat-bakat (asesmen), kunjungan rumah, panggil wali (`bk_parent_summons`). Akses rahasia per guru BK: **Missing** [R: perlu pembatasan khusus, lihat matriks].

### 25. Student Affairs (Kesiswaan) — `student_affairs`

**A. Overview:** poin pelanggaran, SP, ekskul, OSIS/BEM, E-Vote anonim [F: `saf_*` 7 tabel]. Status: **Partial** (9 route, 11 query).

**B. Menu:** Kesiswaan → {Poin, Surat Peringatan, Ekskul, Organisasi, E-Vote}.

**C. Halaman:** Daftar poin per siswa, surat peringatan, ekskul, pemilihan (E-Vote).

**D. Form:** Poin (siswa, jenis, jumlah poin, tanggal, catatan), SP (siswa, tingkat, tanggal), Ekskul (nama, pembina), E-Vote (kandidat, periode).

**E. Aksi:** Catat poin, terbitkan SP (surat dengan `sign`), daftarkan ekskul, buka E-Vote, rekam suara anonim (`saf_evote_ballots`, dipisah dari `saf_evote_voter_roll` [R]). Pemisahan voter roll dan ballot untuk anonimitas harus diverifikasi [**Perlu Klarifikasi**].

### 26. Industry (DU/DI, PKL) — `industry`

**A. Overview:** mitra DU/DI, MoU, PKL, jurnal harian SMK + validasi mentor, BKK [F: `ind_*` 4 tabel].

**B. Menu:** Industri → {Mitra, Penempatan PKL, Jurnal Harian, Lowongan BKK}.

**C. Halaman:** Daftar mitra, penempatan, jurnal harian per siswa.

**D. Form:** Mitra (nama, alamat, kontak, MoU), Penempatan (siswa, mitra, periode, mentor), Jurnal (tanggal, kegiatan, lampiran).

**E. Aksi:** Buat mitra, tempatkan PKL, isi jurnal, validasi mentor. Validasi mentor atas jurnal: **Perlu Klarifikasi**.

### 27. Boarding (Asrama & Pesantren) — `boarding`

**A. Overview:** asrama putra/putri, tahfidz, kitab, izin QR gerbang, poskestren [F: `edu_dormitories`, `edu_dorm_placements`, `edu_tahfidz_logs`, `edu_leave_permits`, `edu_health_visits`]. Status: **Partial** (7 route, 11 query).

**B. Menu:** Asrama → {Gedung & Kamar, Penempatan, Tahfidz, Izin Keluar, Kesehatan}.

**C. Halaman:** Daftar asrama, penempatan, log tahfidz, izin, kunjungan poskestren.

**D. Form:** Asrama (nama, kapasitas), Penempatan (siswa, asrama, kamar), Tahfidz (siswa, surah/juz, tanggal), Izin (siswa, alasan, jadwal keluar/masuk).

**E. Aksi:** Tempatkan siswa, buat izin, verifikasi QR gerbang (**Perlu Klarifikasi**), catat kunjungan kesehatan.

---

## Modul Industri, Perpustakaan, dan PT

### 28. PDDIKTI Connector — `pddikti_connector`

**A. Overview:** sinkronisasi dua arah Neo Feeder/EMIS Pendis dengan pre-flight dan fallback Excel [F: `pddikti_sync_configs`, `pddikti_sync_jobs`, `pddikti_entity_mappings`; transport di `docs/`]. Status: **Partial** (6 route, 7 query). Crate memanggil layanan eksternal (`reqwest`) [F].

**B. Menu:** Perguruan Tinggi → PDDIKTI → {Konfigurasi, Sinkronisasi, Pemetaan, Pre-Flight}.

**C. Halaman:** Konfigurasi koneksi, daftar job sinkron (status, waktu, hasil), tabel pemetaan entitas.

**D. Form:** Konfigurasi (URL, kredensial pengguna Feeder, scope), Pemetaan (entitas lokal ↔ ID PDDIKTI). Kredensial harus disimpan terenkripsi [R].

**E. Aksi:** Uji koneksi, pre-flight, jalankan sinkron, impor/ekspor Excel, lihat galat per baris. Sinkron terjadwal: **Missing** (tanpa scheduler).

### 29. Repository — `repository`

**A. Overview:** institutional repository OAI-PMH / Dublin Core, auto-ingest TA [F: `repo_items`, `repo_item_files`].

**B. Menu:** Perguruan Tinggi → Repository.

**C. Halaman:** Daftar item (judul, penulis, tahun, status akses), halaman publik OAI-PMH endpoint.

**D. Form:** Item (judul, penulis, abstrak, Dublin Core fields, berkas PDF, status akses).

**E. Aksi:** Tambah item, unggah berkas, publikasikan, ingest TA otomatis (**Missing** / Perlu Klarifikasi). Endpoint OAI-PMH: **Perlu Klarifikasi**.

### 30. Journal (OJS-style) — `journal`

**A. Overview:** portal jurnal dengan double-blind peer review, DOI, sinkron OJS [F: `jrn_journals`, `jrn_submissions`, `jrn_peer_reviews`, `jrn_issues`].

**B. Menu:** Perguruan Tinggi → Jurnal → {Jurnal, Naskah, Review, Terbitan}.

**C. Halaman:** Daftar naskah per status, tugas review (reviewer tidak melihat penulis, double-blind [R]), terbitan.

**D. Form:** Naskah (judul, abstrak, penulis, berkas), Review (skor, komentar, rekomendasi), Terbitan (volume, nomor, tanggal).

**E. Aksi:** Kirim naskah, tugaskan reviewer, kirim review, keputusan editor (terima/revisi/tolak), terbitkan. Pendaftaran DOI ke Crossref dan sinkron OJS: **Perlu Klarifikasi** (tidak ditemukan pada pemeriksaan dependensi crate; verifikasi per handler).

### 31. Quality Assurance (SPMI/SPME) — `quality_assurance`

**A. Overview:** SPMI PPEPP (AMI, PTK, RTM), SPME auto-populasi LKPS [F: `qa_spmi_standards`, `qa_ami_cycles`, `qa_ami_findings`, `qa_ptk_actions`, `qa_rtm_minutes`, `qa_spme_accreditations`, `qa_lkps_snapshots`]. Crate 1.504 baris, 17 route, 17 query. Status: **Partial**.

**B. Menu:** Perguruan Tinggi → Penjaminan Mutu → {Standar, Audit Mutu Internal (AMI), Tindakan (PTK), Rapat Tinjauan (RTM), Akreditasi (SPME/LKPS)}.

**C. Halaman:** Daftar standar, siklus AMI & temuan, tindakan korektif (PTK), notulen RTM, snapshot LKPS.

**D. Form:** Standar (kode, deskripsi), Siklus AMI (tahun, lingkup), Temuan (standar, deskripsi, tingkat), Tindakan (temuan, rencana, tenggat, status), RTM (tanggal, notulen).

**E. Aksi:** Buat siklus AMI, catat temuan, buat tindakan, tutup tindakan, buat RTM, buat snapshot LKPS (auto-populasi dari modul lain). Auto-populasi lintas modul: **Perlu Klarifikasi**.

### 32. LPPM Activities — `lppm_activities`

**A. Overview:** hibah, HKI, BKD, kegiatan kampus [F: `lppm_grants`, `lppm_outputs_hki`, `lppm_bkd_summaries`, `lppm_campus_activities`]. Berbagi crate `mod-qa` (`lppm_router`).

**B. Menu:** Perguruan Tinggi → LPPM → {Hibah, HKI, BKD, Kegiatan}.

**C. Halaman:** Daftar hibah, HKI, ringkasan BKD, kegiatan.

**D. Form:** Hibah (judul, dosen, skema, nilai_minor, periode), HKI (judul, nomor, tanggal), Kegiatan (judul, tanggal, lampiran). Nilai hibah harus integer `*_minor` [R].

**E. Aksi:** Ajukan hibah, catat HKI, ringkas BKD, unggah bukti kegiatan, kirim LPJ ke SPMI (roadmap; **Perlu Klarifikasi**).

### 33. Website — `website`

**A. Overview:** page builder publik (blok), custom domain, SEO SSR, integrasi PPDB/karir [F: `cms_websites`, `cms_pages`, `cms_page_blocks`]. Route publik `/public/websites/{slug}` dikonsumsi `apps/web/src/lib/server/public-api.ts` [F]. Status: **Partial** (12 route, 11 query, 987 baris) — UI editor belum ada.

**B. Menu:** Publik → Website → {Halaman, Blok, Domain, SEO}.

**C. Halaman:** Editor halaman (blok), daftar halaman, pengaturan domain. Situs publik: `situs/[slug]` (sudah ada, 58 baris) [F].

**D. Form:** Website (nama, slug, domain), Halaman (judul, slug, status), Blok (tipe, konten, urutan).

**E. Aksi:** Buat/publikasikan halaman, atur blok, pasang domain, ubah urutan. Pratinjau: **Missing**. Verifikasi SSL custom domain: **Perlu Klarifikasi**.

### 34. Blog — `blog` (berbagi `mod-website`)

**A. Overview:** artikel publik di bawah website [F: `cms_blog_categories`, `cms_blog_posts`]. Route `blog_router` [F]. Status: **Partial**.

**B. Menu:** Publik → Website → Blog → {Artikel, Kategori}.

**C. Halaman:** Daftar artikel (judul, kategori, status terbit), editor artikel: **Missing**. Halaman publik `situs/[slug]/[post]` [F].

**D. Form:** Artikel (judul, slug, kategori, isi, status: DRAFT/PUBLISHED [R]), Kategori (nama, slug).

**E. Aksi:** Buat, terbitkan, arsipkan artikel; buat kategori. Pencarian/SEO metadata: **Perlu Klarifikasi**.

---

## Ringkasan Modul yang Belum Memiliki UI

Modul Partial yang tidak memiliki konfigurasi di `/modules/[code]`: website, blog, elearning, cbt, library, academic, teaching_modules, counseling, student_affairs, industry, boarding, pddikti_connector, repository, journal, quality_assurance, lppm_activities (16 modul). Prioritas pembuatan UI berdasarkan dampak operasional: `academic`, `cbt`, `elearning`, `library`, `counseling`, `student_affairs`.
