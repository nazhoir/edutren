# 05 — Gap Analysis, Temuan, dan Rekomendasi (revisi 2)

Revisi ini menggantikan versi pertama setelah pemeriksaan ulang yang lebih dalam: pembacaan skema dan seluruh migrasi, audit per endpoint dari tabel route, pembacaan alur uang (invoicing, wallet, POS, expenses, payroll), alur akademik (CBT, E-Vote, BK), dan autentikasi. Setiap temuan menyebut bukti (file dan fungsi), dampak, dan tugas di [TASKS.md](./TASKS.md).

Batasan: build, test, dan runtime **tidak dijalankan**. Temuan keamanan berasal dari pembacaan kode dan perlu dibuktikan dengan uji (T-015, T-023) sebelum dianggap final.

---

## 1. Maksud Aplikasi dan Ukuran Keberhasilannya

Postren dirancang agar yayasan atau lembaga pendidikan memperoleh **satu identitas, satu aliran persetujuan, dan satu buku besar** untuk operasional harian: SDM, keuangan (SPP, kantin/koperasi, dompet cashless, klaim, gaji), dan akademik empat rumpun hingga perguruan tinggi. Setiap modul dapat dinyalakan sesuai kebutuhan (model Odoo) dan dijual bertingkat (web gratis, mobile berbayar, white-label).

Artinya, aplikasi berhasil bila tiga hal terpenuhi:

1. **Siapa boleh melakukan apa** ditegakkan di server (otorisasi per aksi).
2. **Data satu lembaga tidak bocor ke lembaga lain** (isolasi tenant yang benar-benar efektif).
3. **Keputusan membawa akibat** (persetujuan menerbitkan SK, membayar klaim, mengubah status).

Pemeriksaan terhadap 45 aturan bisnis (`06-business-rule-conformance.md`) menunjukkan: **15 terpenuhi, 20 sebagian, 10 belum**. Fondasi data kuat; penegakan di lapisan aplikasi adalah kekurangan utama.

## 2. Ringkasan Kondisi

| Dimensi | Kondisi (terverifikasi dari kode) |
|---|---|
| Skema dan integritas DB | **Kuat**: constraint, partial unique index, EXCLUDE gist (jadwal), trigger append-only (jurnal, audit, dokumen tersegel), fungsi `postren_ensure_person` |
| Uang | Integer `*_minor` hampir seluruhnya; wallet sangat teliti (lihat §3); alur tagihan memiliki race dan celah otorisasi (C-06) |
| Otorisasi | **Sedang diperbaiki**: 178/179 endpoint tulis modul ber-guard izin (WP-1.2); audit 6/179 |
| Isolasi tenant | RLS aktif di 129 tabel dengan `FORCE`, koneksi aplikasi memakai role `postren_app` (non-owner); konteks tenant diisi per koneksi (WP-1.5). Sisa: 125 pembacaan ulang tanpa predikat scope dibekukan di `scope_debt.json` (C-04) |
| Persetujuan | Mesin langkah berurutan ada; **penyelesaiannya putus** (C-03) |
| Audit | Tabel kuat, pemakaian minim: 6 dari 179 endpoint tulis mencatat audit |
| Autentikasi | Argon2 untuk kata sandi dan PIN; token tanpa revokasi, tanpa rate limit |
| Event, notifikasi, job | Belum berjalan (outbox tanpa konsumen, tanpa scheduler, tanpa pengirim notifikasi) |
| UI web | 18 dari 34 modul punya UI generik; form masih memakai UUID manual |
| CI | Backend lengkap (fmt, clippy, test, migrasi); frontend hanya type check |

---

## 3. Kontrol yang Sudah Memadai (terverifikasi)

| Area | Bukti |
|---|---|
| Wallet (modul terbaik) | `require_roles(FINANCE_ROLES)` pada 7 endpoint tulis; scope di setiap `WHERE`; `FOR UPDATE` pada saldo; batas belanja harian; penarikan tabungan wajib diotorisasi pengguna login (`AUTHORIZER_MISMATCH`); PIN Argon2; kartu dicabut ditolak; transaksi atomik dengan ledger |
| POS | Debit dompet, potong stok, dan catatan penjualan dalam **satu transaksi** (`create_sale`); idempoten lewat `client_nonce` unik; tetap berjalan saat Inventory nonaktif |
| Inventory | `apply_delta` menolak stok negatif; `FOR UPDATE` pada baris stok |
| Approvals | Langkah berurutan, `role_matches_step` per peran, `FOR UPDATE`, `REVISE → REVISION_REQUESTED`, `resubmit` hanya oleh pemohon, audit pada keputusan |
| Akuntansi | Jurnal wajib seimbang; trigger append-only; `reverse_journal` membuat jurnal balik |
| Dokumen tersegel | Trigger menolak ubah isi, hash, penanda tangan, IP; status `SEALED/REVOKED`; verifikasi publik dan cek berkas |
| Audit | `core_audit_logs` append-only via trigger, dipartisi |
| Identitas SDM | NIK 16 digit, ≥ 2 riwayat pendidikan, ijazah wajib; `person_id` terhubung ke `core_persons` |
| Presensi | Unik per orang per hari; geofence dari koordinat dan radius lembaga; cuti disetujui menjadi presensi `LEAVE` |
| Kartu ID | Penerbitan baru mencabut kartu aktif lama; `qr_token` unik |
| Jadwal | `EXCLUDE USING gist` mencegah bentrok di tingkat DB |
| Lisensi | `ONE_APP_FREE`/`max_paid_modules` ditegakkan saat pasang modul; mobile berbayar dan kunci merek dicek pada tiap request mobile |
| Binary modul | Hanya `is_superadmin`, HTTPS wajib, batas ukuran, checksum SHA-256 |
| Idempotency | Tabel `core_idempotency_keys` dan middleware pada router transaksi |

---

## 4. Temuan

### 4.1 Critical

| ID | Temuan | Bukti | Dampak | Tugas |
|---|---|---|---|---|
| **C-01** | Otorisasi per aksi nyaris tidak ada. 169 dari 179 endpoint tulis modul tidak memanggil guard peran, termasuk yang memindahkan uang (`invoicing/create`, `invoicing/pay`, `expenses/pay`, `accounting/*`, `payroll/*`, `wallet/auto-debit`). Konteks wali/siswa hanya diblokir oleh `require_roles`; `module_guard` hanya menolak `PPDB_APPLICANT`, sehingga portal dapat menjangkau endpoint tanpa guard | `07-endpoint-inventory.md`; `middleware.rs` (`require_roles`, `module_guard`); `mod-invoicing::pay`; `mod-accounting::create_account` | Anggota mana pun yang punya modul aktif dapat membuat akun, tagihan, menandai tagihan lunas, atau membayar klaim; wali dapat melunasi tagihan anaknya secara "tunai" tanpa uang masuk | T-010…T-016 — **diperbaiki WP-1.2**: 178/179 endpoint tulis memakai `require_permission`; sisa satu endpoint publik verifikasi. Audit tulis (6/179) tetap WP-2.4; uji per endpoint menunggu T-023 |
| **C-02** | Rahasia tidak diabaikan Git: `.gitignore` root 0 byte; `backend/.gitignore` hanya `/target`; `backend/.env` dan `infra/.env` memuat JWT secret dan kredensial DB | file tersebut (nilai tidak ditampilkan) | Kebocoran bila repo dibagikan; GUIDELINE §6.3 | T-001 |
| **C-03** | Persetujuan tidak menghasilkan akibat dan dapat dilewati. (a) `issue_request` membuat request tanpa kategori, sehingga `decide` tidak memeriksa peran; pengaju dapat menyetujui sendiri. (b) Tidak ada kode yang bereaksi setelah `APPROVED`: outbox ditulis (`approval.rs:39`) tetapi tidak dibaca. Akibat nyata: SK pegawai `MANAGED` tidak pernah terbit; `mod_expense_claims.status` hanya pernah menjadi `PAID`, padahal payroll menjumlahkan klaim `APPROVED` sehingga reimburse selalu 0 | `mod-approvals::decide`, `issue_request`; `mod-employees::create_sk`; `mod-expenses`; `mod-payroll::create_payslip` | Pemisahan tugas gagal pada klaim biaya (pengaju menyetujui dan membayar sendiri); alur SDM dan keuangan berhenti di tengah | T-030…T-035 |
| **C-04** | Isolasi tenant. RLS kini aktif: role postren_app non-owner/NOBYPASSRLS, FORCE ROW LEVEL SECURITY pada 129 tabel, konteks tenant dari token per koneksi, dan rute publik memakai bypass eksplisit (WP-1.5). Sisa: 125 pembacaan ulang tanpa predikat scope dibekukan di scope_debt.json; uji lintas tenant baru mencakup 2 jalur (T-023) | db.rs, compose, installer.rs:provision_database, migrasi 20261210000011_rls_app_role.sql; ackend/tests/tenant | Sisa query tanpa predikat tetap berisiko bila bypass sistem dipakai; matriks uji per endpoint belum menyeluruh | selesai sebagian WP-1.4/WP-1.5; perluasan T-023 |
| **C-05** | Integritas ujian dan pemilihan. `cbt/list_questions` mengembalikan `answer_key` ke siapa pun di scope; `submit_attempt` menerima **skor dari klien**; `start_attempt` menerima `student_id` dari body; `cast_ballot` menerima `student_id` dari body | `mod-cbt` (`list_questions`, `start_attempt`, `submit_attempt`); `mod-student-affairs::cast_ballot` | Siswa dapat membaca kunci jawaban dan menulis nilai sendiri; pemilihan OSIS dapat dimanipulasi | T-050, T-051 |
| **C-06** | Integritas pembayaran SPP. `record_payment` membaca `paid_minor` tanpa kunci lalu menulis nilai absolut (pembayaran bersamaan saling menimpa); tidak ada tabel riwayat pembayaran (`mod_invoice_ledgers` adalah item tagihan; `channel` ditimpa); `auto_debit` tanpa guard, tanpa mandat wali, memakai `AuthorizationMethod::Card` tanpa verifikasi, dan mengambil invoice tanpa scope | `mod-invoicing::record_payment`; `mod-wallet::auto_debit` | Uang hilang/ganda, tidak dapat ditelusuri; dompet dapat dikuras oleh pengguna mana pun | T-040…T-043 — **diperbaiki WP-2.2**: baris tagihan dikunci `FOR UPDATE`, riwayat `mod_invoice_payments` unik per key, `auto_debit` wajib mandat aktif + `FINANCE_WRITE` + invoice ber-scope, debit dan pencatatan pembayaran satu transaksi |

### 4.2 High

| ID | Temuan | Bukti | Tugas |
|---|---|---|---|
| H-01 | Sesi: token di cookie yang dipasang JavaScript (tanpa `HttpOnly`) dengan fallback `localStorage`; tidak ada revokasi: `AuthContext` hanya decode JWT, `role_code` dan `is_active` tidak dicek ulang | `session.svelte.ts:37-45`; `middleware.rs` extractor | T-060, T-061 |
| H-02 | Tidak ada notification service (email/push/in-app) | tidak ada pengirim di backend | T-081 |
| H-03 | Tidak ada scheduler / job terjadwal | tidak ada runner | T-080, T-082 |
| H-04 | `module_guard` memanggil `install_module` saat request (efek tulis pada jalur baca, tanpa audit) | `middleware.rs:377+` | T-122 |
| H-05 | Gateway VA/QRIS belum ada (hanya nilai `channel`) | `record_payment` | T-045 |
| H-08 | Tidak ada rate limit atau lockout (login, PIN 4–6 digit) | pencarian `rate_limit|governor|lockout` kosong | T-062 |
| H-09 | Audit nyaris tidak dipakai (9 pemanggilan `AuditRecorder::record`; 6 endpoint tulis); `client_ip` dari `X-Forwarded-For` apa adanya sehingga IP pada audit dan tanda tangan dapat dipalsukan | `AuditRecorder`; `middleware.rs` | T-063, T-070 |
| H-10 | Konseling (BK): tidak ada guard peran dan `share_with_guardian` tidak dipakai saat membaca. Catatan konseling anak terbuka untuk semua anggota scope, termasuk konteks wali/siswa | `mod-counseling::list_cases` | T-052 |
| H-11 | Payroll: seluruh komponen slip dari body; tidak ada posting periode (`DRAFT`→`POSTED` tidak punya endpoint); tidak ada hitung BPJS/PPh21; tidak menarik presensi/jam mengajar; reimburse selalu 0 (C-03) | `mod-payroll` (3 route, `create_payslip`) | T-033, T-090, T-091 |
| H-12 | Tidak ada pengikatan user ↔ orang: `employee_id`, `student_id` dari body; pegawai dapat mengajukan/menyetujui atas nama orang lain | `time_off`, `expenses`, `cbt`, `student_affairs` | T-016 |
| H-13 | Harga POS dari klien; inventory tidak punya kolom harga; tidak ada jurnal penjualan; tidak ada void | `mod-pos::create_sale`; `mod_inventory_items` | T-046 |
| H-14 | **Sidecar mewarisi seluruh environment gateway** (tanpa `env_clear`), termasuk `DATABASE_URL` dan `JWT_*_SECRET`; satu modul yang disusupi dapat membaca seluruh database dan menandatangani token siapa pun | `module_host.rs:68-73`; `module-host/src/lib.rs` | T-290 |
| H-15 | Sidecar mendengarkan TCP loopback dan menerima JWT langsung; tanpa pengesahan asal dari gateway | `module_host.rs` | T-290 |
| H-16 | Tidak ada supervisor: tanpa restart, backoff, pemantauan kesehatan berkelanjutan, log per modul | `start_sidecars` | T-291 |
| H-17 | Satu kredensial DB untuk semua modul; 4 koneksi per sidecar (33 × 4 = 132) | `DATABASE_MAX_CONNECTIONS=4` | T-290, T-293 |
| H-18 | Unit `postren.service` tanpa direktif pengerasan (sandbox, batas sumber daya) dan kata sandi DB di berkas env yang dibaca seluruh proses gateway | `installer.rs: write_api_unit`, `write_env_file` | T-296 |
| H-19 | Perubahan modul memerlukan `systemctl restart postren` (`KillMode=control-group` mengikat sidecar ke gateway) | `installer.rs` | T-291, T-304 |

### 4.3 Medium

| ID | Temuan | Bukti | Tugas |
|---|---|---|---|
| H-06 → **M-16** | `fine_amount` memakai `f64` di Rust; kolom DB `NUMERIC(12,2)` (presisi tepat), jadi risiko ada pada konversi `::float8` dan DTO | `mod-library:67,325,331,418` | T-100 |
| M-01 | Dokumen: jumlah modul 19 vs 34 (GUIDELINE, BRD) | `GUIDELINE.md` §2 | T-104 |
| M-03 | Cache moka lokal 60 dtk; profil SaaS dua instance | `registry.rs` | T-121 |
| M-04 | Paginasi `LIMIT 200` tanpa keyset | `accounting.list_journals` | T-103 |
| M-05 | `core_tenants` disebut GLOSARIUM; berkas migrasi bernama itu tetapi membuat `core_foundations` dan `core_institutions` (tabel `core_tenants` tidak ada) | `GLOSARIUM.md` | T-104 |
| M-06 | `unwrap`/`expect` di kode produksi, mis. `.expect("validate() already parsed the date")` pada impor siswa | `mod-students::import_students` | T-103 (bersih-bersih) |
| M-09 | Pemasangan binary modul: sudah superadmin-only, HTTPS, batas ukuran, checksum; tetapi checksum diambil dari origin yang sama (tanpa tanda tangan) | `module_artifacts.rs` | T-125 |
| M-10 | Swagger UI publik di semua lingkungan; tidak ada header keamanan, batas body, timeout | `main.rs` | T-003 |
| M-11 | Sign: hanya satu penanda tangan; PDF disimpan `BYTEA` | `mod_sign_documents` | T-092 (usul epik) |
| M-12 | Sidik jari diverifikasi lewat hash persis (`fingerprint_hash`), bukan minutiae terenkripsi sesuai BR-FIN-03 | `HardwareBridge::authorize` | verifikasi, T-062 |
| M-13 | BR-CARD-02: tidak ada verifikasi QR kartu publik | `mod-id-cards` | usul tugas baru |
| M-14 | Tagihan tidak dapat dibatalkan/credit note; tidak ada split ledger | `mod_invoices` | T-043, T-044 |
| M-15 | Pembayaran tanpa riwayat | `mod_invoice_ledgers` | T-040 |
| A-01 | `ModuleCode::Academic` digerbang dua pohon route (`/academic`, `/higher_ed`) | `main.rs:350-354, 459-460` | T-120 |
| P-01 | CI frontend hanya type check | `ci.yml` | T-123 |
| P-02/P-03 | Artefak di root; bukan git repo | repo | T-002 |
| DM-01 | Identitas: sudah terhubung (`person_id`), salinan kolom masih ada; pencarian orang berdasarkan scope aktif, bukan yayasan | `postren_ensure_person` | T-102 |
| DM-02 | `mod_students.grade` teks bebas | skema | T-101 |
| U-01…U-04 | Form memakai UUID manual; tanpa halaman detail; 16 modul tanpa UI | `/modules/[code]` | T-110, T-111 |

### 4.4 Low

| ID | Temuan | Tugas |
|---|---|---|
| L-01 | `score: f64` pada penilaian akademik (bukan uang) | T-053 |
| L-02 | URL API default hardcoded di kode web | T-123 |
| L-03 | Dokumen task bernama timestamp tidak punya indeks | T-124 |
| U-07 | Mobile hanya 9 layar, tanpa portal wali/siswa | T-112 |

---

## 5. Koreksi atas Analisis Awal

Daftar ini menunjukkan klaim di versi pertama yang berubah setelah pemeriksaan lebih dalam.

| No | Klaim awal | Fakta setelah verifikasi |
|---|---|---|
| 1 | "304 handler, ±194 route" | 194 deklarasi `.route(` = **303 pasangan endpoint-method** (193 path ter-parse); angka 304 menghitung fungsi pembantu |
| 2 | "143 dari 152 endpoint tulis tanpa guard" | **169 dari 179** setelah parser memperbaiki route multi-baris |
| 3 | Status tagihan `ACTIVE`/`PENDING` | `UNPAID`, `PARTIAL`, `PAID` |
| 4 | Approval punya `REVISION` dan `CANCELLED` | `PENDING`, `APPROVED`, `REJECTED`, `REVISION_REQUESTED`; **tidak ada `CANCELLED`** |
| 5 | Identitas orang diduplikasi (DM-01 High) | Sudah terhubung lewat `person_id` dan fungsi `postren_ensure_person`; diturunkan |
| 6 | POS potong stok "Perlu Klarifikasi" | **Sudah ada** dan atomik dengan debit dompet dan catatan penjualan |
| 7 | Cuti melalui `approvals` | Cuti punya keputusan sendiri (`mod-time-off::decide`) |
| 8 | "35 `CREATE POLICY`" | 129 dari 146 tabel ber-RLS (banyak dibuat lewat loop `DO`); 17 tabel `core_*` tanpa RLS; RLS tidak efektif (C-04) |
| 9 | K-16: apakah `postren_scope_allowed` menerima semua scope pengguna? | Hanya scope aktif (`app.current_institution_id`/`app.current_foundation_id`) atau `app.bypass_rls = on` |
| 10 | H-06 `f64` pada uang (High) | Kolom DB `NUMERIC(12,2)`; risiko di DTO; diturunkan ke Medium (M-16) |
| 11 | H-07 binary modul (High) | Superadmin-only, HTTPS, ukuran, checksum; diturunkan ke Medium (M-09) |
| 12 | "SUPERADMIN" sebagai role | Flag `is_superadmin` pada token dan `core_users` |
| 13 | "Audit ada tetapi ..." | Hanya 9 pemanggilan; 6 endpoint tulis |
| 14 | Wallet "R/S per endpoint" | Wallet mengonsistenkan guard, scope, dan kunci baris; model untuk modul lain |
| 15 | `core_tenants` tabel yang hilang | `20261202000001_core_tenants.sql` hanya memakai nama itu; tabelnya `core_foundations`/`core_institutions` |

---

## 6. Fitur yang Belum Tersedia (Missing)

| Fitur | Alasan | Sumber rancangan |
|---|---|---|
| PPDB hibrida (gelombang, kuota, pilihan cadangan, daftar ulang) | Alur penerimaan siswa baru | BR-PPDB-01/02 |
| Notifikasi, scheduler, gateway VA/QRIS | Operasional harian | `docs/01 Task.md` |
| Penyelesaian approval (outbox consumer) | Akibat keputusan | BR-GOV-01, BR-HR-02 |
| Mandat auto-debit wali | BR-FIN-03 | `docs/00 REFERENCE/06` |
| Single Invoice dan split ledger | BR-FIN-02 | BRD |
| Sertifikat kursus, SPJ BOS, RKAS | BR-GRD-02, BR-BOS-01 | BRD |
| Verifikasi QR kartu publik | BR-CARD-02 | BR |
| Absensi wajah terhubung | BR-ATT-FACE-01 | `services/face-recognition` (kerangka) |
| Portal wali/siswa, mobile lengkap | Pengguna akhir | PRD |
| UI untuk 16 modul | Pemakaian modul akademik | — |

---

## 7. Pertanyaan yang Masih Terbuka

| No | Pertanyaan | Memblokir |
|---|---|---|
| K-01 | Apakah `.env` pernah dibagikan di luar mesin ini? | T-001 |
| K-03 | Siapa yang memegang flag `is_superadmin` dan bagaimana diberikan? | H-01 |
| K-05 | Apakah ada worker outbox di luar repo? | T-030 |
| K-06 | Apakah `ModuleCode::Academic` sengaja mencakup sekolah dan PT? | T-120 |
| K-07 | Nama role wali dan siswa serta relasi user ↔ orang | T-016 |
| K-10 | Penyedia gateway VA/QRIS | T-045 |
| K-11 | Apakah sidecar `services/` akan dilanjutkan? (508 baris, kerangka) | A-02 |
| K-12 | Isi `/operasional` dan `Header.svelte` | navigasi |
| K-13 | Hasil build dan test saat ini | T-000 |
| K-14 | Apakah mimalloc dan profil `lite`/`scale` terpasang? | klaim performa |
| K-15 | Apakah ada rencana PPDB hibrida pada rilis berikutnya? | BR-PPDB |
| K-19 | Siapa pendamping yang boleh membaca kasus BK dan di mana relasinya? | T-052 |
| K-20 | Representasi denda: integer minor atau `NUMERIC`? | T-100 |
| K-21 | Tarif BPJS/PPh21 dan sumbernya | T-091 |
| K-22 | Pemilik profil `core_persons` pada institusi `MANAGED` | T-102 |
