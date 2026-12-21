# 05 — Gap Analysis, Temuan, dan Status (revisi 3, 2026-12-19)

Revisi ini menggantikan revisi 2 (2026-12-09). Setiap temuan dicek ulang terhadap kode pada 2026-12-19. Status yang
dipakai:

- **Tertutup**: bukti di kode saat ini menunjukkan perbaikan.
- **Sebagian**: sebagian perbaikan ada; sisa masih terbuka dan disebut.
- **Terbuka**: belum diperbaiki, bukti di kode masih sama.
- **Belum diverifikasi**: klaim lama belum dicek ulang; jangan dianggap benar atau salah.

Tugas penutup mengacu ke [TASKS.md](../implementation-plan/TASKS.md) (F-IDs). Tidak ada lagi ID T-xxx lama.
Build dan uji dijalankan: lihat Gate di task F0.06.

---

## 1. Ukuran Keberhasilan

Aplikasi berhasil bila tiga hal terpenuhi:
1. **Siapa boleh melakukan apa** ditegakkan di server (otorisasi per aksi).
2. **Data satu ruang kerja tidak bocor ke ruang kerja lain** (isolasi tenant yang efektif).
3. **Keputusan membawa akibat** (persetujuan menerbitkan SK, membayar klaim, mengubah status).

Dari 45 aturan bisnis (`06-business-rule-conformance.md`), angka per 2026-12-09 belum diverifikasi ulang. Jangan
dipakai sebagai angka terkini sebelum `06` direvisi.

---

## 2. Ringkasan Kondisi (snapshot 2026-12-19, diperbarui 2026-12-21)

| Dimensi | Kondisi | Bukti |
|---|---|---|
| Otorisasi tulis | **Tertutup untuk guard**: 304 dari 304 endpoint tulis dan 260 dari 260 baca ber-guard | `check_endpoint_guards.py` (2026-12-21) |
| Scope token | **Tertutup**: 0 temuan hutang scope pada 250 tabel ber-scope (`scope_lint.py`, 2026-12-21) | `scope_lint.py` |
| Isolasi tenant | **Tertutup di `db_debt.json`**: 0 tabel tanpa RLS, 0 tanpa `FORCE`, 0 tanpa policy | `db_lint.py` (2026-12-21) |
| Peran basis data | **Terbuka**: peran `edutren` yang dipakai URL dev dan uji memiliki `BYPASSRLS` | `pg_roles`, `database-design.md` |
| Audit | **Tertutup untuk pemanggilan**: 79 pemanggilan `AuditRecorder::record`; `core_audit_logs` append-only dan berpartisi | `grep`, migrasi `20261207000010` |
| Autentikasi | **Sebagian**: kata sandi Argon2; lockout login 5 per akun dan 20 per IP; daftar proxy tepercaya untuk `X-Forwarded-For` | `auth/mod.rs`, `config.rs` |
| Sesi web | **Tertutup**: token di cookie HttpOnly lewat proksi SvelteKit | `frontend/apps/web/src/lib/server/session.ts` |
| Rahasia Git | **Tertutup**: `.env` ada di `.gitignore`; tidak ada `.env` yang dilacak | `git ls-files`, `.gitignore` |
| Persetujuan | **Sebagian**: mesin langkah dan larangan self-approval ada; permintaan tanpa kategori belum diperiksa peran | `mod-approvals/src/lib.rs` |
| Event, notifikasi, job | **Sebagian**: outbox, pengirim notifikasi, dan runner scheduler ada di kode; cakupan job dan pengiriman belum diverifikasi | `edutren-server/src/outbox.rs`, `notifications.rs`, `core/src/scheduler` |
| Sidecar | **Sebagian**: `env_clear` saat menjalankan proses; jalur TCP loopback masih dipakai | `runner.rs:378`, `module_host.rs:306` |
| CI | Backend: fmt, clippy, test. Frontend: type check dan uji. Remote `origin` aktif di `github.com/nazhoir/edutren` | `.github/workflows/ci.yml` |

---

## 3. Kontrol yang Memadai (terverifikasi)

| Area | Bukti |
|---|---|
| Dompet (wallet) | Guard peran pada endpoint tulis; scope di setiap `WHERE`; `FOR UPDATE` pada saldo |
| POS | Debit dompet, potong stok, dan catatan penjualan dalam satu transaksi (`create_sale`) |
| Inventaris | Penolakan stok negatif; `FOR UPDATE` pada baris stok |
| Persetujuan | Langkah berurutan; larangan self-approval; `FOR UPDATE`; catatan keputusan |
| Akuntansi | Jurnal seimbang; trigger append-only |
| Dokumen tersegel | Trigger menolak ubah isi, hash, dan penanda tangan; verifikasi publik |
| Audit | `core_audit_logs` append-only via trigger dan partisi |
| Identitas SDM | NIK 16 digit; minimal dua riwayat pendidikan; `person_id` ke `core_persons` |
| Presensi | Unik per orang per hari; geofence dengan `OUTSIDE_GEOFENCE` |
| Kartu ID | Penerbitan baru mencabut kartu aktif lama; `qr_token` unik |
| Jadwal | `EXCLUDE USING gist` mencegah bentrok di basis data |
| Pembayaran tagihan | `record_payment_in_tx` memakai `FOR UPDATE` pada `m_invoicing.mod_invoices` (membaca `paid_minor`) |
| CBT | `list_questions` memerlukan izin `AcademicWrite`; skor dihitung server dari `answers` |
| Idempotensi | `core_idempotency_keys` dan header `Idempotency-Key` |
| Binary modul | Superadmin, HTTPS, batas ukuran, checksum SHA-256 |

---

## 4. Temuan dan Status

### 4.1 Critical

| ID | Temuan (2026-12-09) | Status 2026-12-19 | Bukti sekarang | Tugas |
|---|---|---|---|---|
| C-01 | 169 dari 179 endpoint tulis tanpa guard peran | **Tertutup** | 304 dari 304 ber-guard (`check_endpoint_guards.py`, 2026-12-21) | — |
| C-02 | Rahasia tidak diabaikan Git | **Tertutup** | `.gitignore` memuat `.env`; tidak ada `.env` yang dilacak | — |
| C-03 | Persetujuan tanpa akibat dan dapat dilewati | **Sebagian** | (a) self-approval ditolak (`ensure_distinct_approver`). (b) permintaan tanpa kategori (`category_id = NULL`) tidak melewati `role_matches_step` dan dapat diputuskan siapa pun dalam scope selain pemohon. (c) outbox dan konsumen keputusan ada; cakupan modul belum diverifikasi | F4.08 |
| C-04 | Isolasi tenant tidak efektif | **Sebagian** | RLS `FORCE` pada seluruh tabel modul; 4 tabel ber-scope tanpa RLS; peran `edutren` `BYPASSRLS`; 112 hutang baca | F1.03, F1.04 |
| C-05 | CBT membocorkan kunci jawaban, menerima skor dari klien, identitas dari body | **Sebagian** | Kunci jawaban dan skor sudah tertutup. `start_attempt` masih menerima `student_id` dari body (`mod-cbt/src/lib.rs:649`). `cast_ballot` belum diverifikasi | F4.03 |
| C-06 | Pembayaran SPP lost-update dan tanpa riwayat | **Sebagian** | Lost-update tertutup (`FOR UPDATE`). Riwayat pembayaran (`mod_invoice_ledgers`) belum diverifikasi | F4.07 |

### 4.2 High

| ID | Temuan | Status | Bukti sekarang | Tugas |
|---|---|---|---|---|
| H-01 | Token di localStorage, tanpa HttpOnly | **Tertutup** | Cookie HttpOnly lewat proksi SvelteKit | — |
| H-02 | Tidak ada notification service | **Sebagian** | `notifications.rs` dan `outbox.rs` ada di gateway. Kanal email, push, WhatsApp belum diverifikasi | F4.12 |
| H-03 | Tidak ada scheduler | **Sebagian** | Runner `core/src/scheduler` ada. Cakupan job belum diverifikasi | F4.12 |
| H-04 | `module_guard` memanggil `install_module` saat request | **Tertutup** | Tidak ditemukan pemanggilan di `middleware.rs` | — |
| H-05 | Gateway VA/QRIS belum ada | **Terbuka** | Hanya nilai `channel`; webhook pembayaran belum ada | F4.07 |
| H-08 | Tidak ada rate limit atau lockout | **Sebagian** | Lockout login ada (`auth/mod.rs`). Rate limit PIN belum ditemukan | F1.07 |
| H-09 | Audit nyaris tidak dipakai; IP audit dapat dipalsukan | **Tertutup** (pemanggilan), **Sebagian** (IP) | 79 pemanggilan. IP dari `X-Forwarded-For` hanya dari daftar proxy tepercaya (`config.rs`) | F1.10 |
| H-10 | BK: tanpa guard peran, catatan anak terbuka untuk scope | **Belum diverifikasi** | — | F1.06 |
| H-11 | Payroll: komponen slip dari body; tanpa posting periode | **Belum diverifikasi** | — | F4.06 |
| H-12 | Tanpa ikatan user ↔ orang; `employee_id` dan `student_id` dari body | **Terbuka** untuk CBT (lihat C-05). Lainnya belum diverifikasi | — | F1.02, F2.05 |
| H-13 | Harga POS dari klien; tanpa jurnal penjualan dan void | **Belum diverifikasi** | — | F4.07 |
| H-14 | Sidecar mewarisi seluruh environment gateway | **Tertutup** | `env_clear()` di `runner.rs:378` | — |
| H-15 | Sidecar mendengarkan TCP loopback dan menerima JWT langsung | **Sebagian** | `module-host` mendukung soket Unix dan TCP; `module_host.rs:306` masih membuka TCP loopback | F3.05 |
| H-16 | Tanpa supervisor (restart, backoff, log) | **Belum diverifikasi** | — | F3.06 |
| H-17 | Satu kredensial DB untuk semua modul | **Terbuka** | Belum ada role DB per modul | F3.05 |
| H-18 | Unit systemd tanpa pengerasan | **Sebagian** | Direktif pengerasan ada di 13 tempat (installer dan unit). Pemeriksaan unit yang terpasang belum diverifikasi | F6.01 |
| H-19 | Perubahan modul memerlukan restart gateway | **Terbuka** | Belum diverifikasi ulang | F3.06 |

### 4.3 Medium

| ID | Temuan | Status | Tugas |
|---|---|---|---|
| M-01 | Dokumen: jumlah modul 19 vs 34 vs 36 | **Tertutup** | 63 kode modul (`ModuleCode`), 67 entri manifest (termasuk 4 platform) | — |
| M-03 | Cache moka lokal 60 detik; profil SaaS dua instance | **Sebagian**: cache TTL 60 detik ada. Profil `lite`/`scale` tidak ada (lihat K-14) | F6.06 |
| M-04 | Paginasi `LIMIT 200` tanpa keyset | **Terbuka**: 71 daftar | F4.01 |
| M-05 | `core_tenants` pada glosarium | **Tertutup** (dihapus pada revisi dokumen) | — |
| M-06 | `unwrap`/`expect` di kode produksi | **Belum diverifikasi** | F7.02 |
| M-09 | Checksum binary modul dari origin yang sama | **Terbuka**: belum ada tanda tangan (paket `.pmod` ditandatangani, K-26) | F3.08 |
| M-10 | Swagger UI publik | **Belum diverifikasi** | F1.05 |
| M-11 | Sign: satu penanda tangan; PDF disimpan `BYTEA` | **Terbuka** (`mod_sign_documents.pdf_bytes`) | F1.06 |
| M-12 | Sidik jari diverifikasi lewat hash persis | **Belum diverifikasi** | F4.07 |
| M-13 | BR-CARD-02: tidak ada verifikasi QR publik | **Belum diverifikasi** (`mod-id-cards` punya `qr_token`) | — |
| M-14 | Tagihan tanpa pembatalan dan credit note | **Belum diverifikasi** | F4.07 |
| M-15 | Pembayaran tanpa riwayat | **Belum diverifikasi** | F4.07 |
| M-16 | `fine_amount` memakai `f64` di Rust | **Belum diverifikasi** (kolom DB `NUMERIC(12,2)`) | — |
| A-01 | `ModuleCode::Academic` digerbang dua pohon route | **Belum diverifikasi** | F4.02 |
| P-01 | CI frontend hanya type check | **Tertutup**: CI menjalankan uji frontend (F0.11) | — |
| DM-01 | Identitas orang diduplikasi | **Tertutup**: `person_id` dan `edutren_ensure_person` | — |
| DM-02 | `mod_students.grade` teks bebas | **Belum diverifikasi** | F4.04 |
| U-01…U-04 | Form dengan UUID manual; 16 modul tanpa UI | **Belum diverifikasi** | F5.03 |

### 4.4 Low

| ID | Temuan | Status |
|---|---|---|
| L-01 | `score: f64` pada penilaian | **Belum diverifikasi** (bukan uang) |
| L-02 | URL API default hardcoded di web | **Belum diverifikasi** |
| L-03 | Dokumen task bernama timestamp tanpa indeks | **Tertutup**: `docs/README.md` memuat indeks |
| U-07 | Mobile hanya 9 layar | **Belum diverifikasi**; F5.03, F5.04 |

---

## 5. Fitur yang Belum Tersedia

| Fitur | Status | Tugas |
|---|---|---|
| PPDB hibrida (gelombang, kuota, daftar ulang) | Kode ada di `mod-students` (`ppdb-waves`, `ppdb-applications`). Kesesuaian dengan BR-PPDB belum diverifikasi | F4.04 |
| Gateway VA/QRIS dan webhook | Terbuka | F4.07 |
| Mandat auto-debit wali | Endpoint `PUT /wallet/auto-debit-mandates` belum diverifikasi | F4.07 |
| Single Invoice dan split ledger | Belum diverifikasi | F4.07 |
| Verifikasi QR kartu publik | Belum diverifikasi | — |
| Absensi wajah terhubung | Sidecar `face-recognition` berisi logika tanpa binary | F3.05 |
| Portal wali dan siswa | Belum diverifikasi | F5.03 |

---

## 6. Pertanyaan Terbuka

| No | Pertanyaan | Memblokir |
|---|---|---|
| K-01 | Apakah `.env` pernah dibagikan di luar mesin ini? | Keamanan (C-02 tertutup di kode, riwayat belum diperiksa) |
| K-05 | Apakah ada worker outbox di luar repo? | C-03(c) |
| K-06 | Apakah `ModuleCode::Academic` sengaja mencakup sekolah dan PT? | A-01 |
| K-10 | Penyedia gateway VA/QRIS | H-05 |
| K-11 | Apakah sidecar `services/` akan dilanjutkan? | Status sidecar |
| K-14 | Apakah profil `lite`/`scale` dipertahankan? Kode tidak punya profil runtime | M-03 |
| K-19 | Siapa pendamping yang boleh membaca kasus BK? | H-10 |
| K-20 | Representasi denda: integer minor atau `NUMERIC`? | M-16 |
| K-21 | Tarif BPJS dan PPh21 dan sumbernya | H-11 |
| K-22 | Pemilik profil `core_persons` pada instalasi Yayasan | DM-01 |

---

## 7. Perubahan Sejak Revisi 2

- Dari 15 klaim revisi 2, sebagian dihapus karena tidak lagi berlaku (mis. tabel `core_tenants`, status `CANCELLED`).
- Angka guard, audit, dan RLS diganti dengan pengukuran alat audit pada 2026-12-19.
- Temuan keamanan yang sudah ditutup di kode: C-01, C-02, H-01, H-04, H-14, H-09 (sebagian besar), dan P-01.
- Temuan baru: kode `file_key` tanpa penyimpanan berkas (lihat NFR-SEC-04), dan peran `edutren` dengan `BYPASSRLS`.
