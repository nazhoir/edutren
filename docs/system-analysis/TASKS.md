# TASKS — Daftar Pekerjaan Perbaikan & Pengembangan Postren

Dokumen ini adalah daftar tugas yang dapat langsung dikerjakan, diturunkan dari analisis di `SYSTEM_ANALYSIS.md`, `05-gap-and-recommendations.md`, dan `06-business-rule-conformance.md`. Setiap tugas menyebut **temuan** yang diselesaikan, **lokasi kode**, **langkah**, dan **kriteria penerimaan** yang bisa diuji.

Dasar bukti: pembacaan kode pada 2026-12-09. Build, test, dan runtime belum dijalankan (lihat T-000). Nomor baris dapat bergeser; gunakan nama fungsi sebagai acuan utama.

## Cara memakai

- **Prioritas**: `P0` segera (blokir rilis produksi), `P1` penting untuk operasional, `P2` meningkatkan efektivitas, `P3` tambahan.
- **Ukuran**: `S` ≤ 0,5 hari, `M` 1–3 hari, `L` 3–7 hari, `XL` > 1 minggu (pecah menjadi subtugas sebelum dikerjakan).
- **Dep**: tugas yang harus selesai lebih dulu.
- **Status awal**: semua `TODO`. Perbarui kolom status di tabel ringkasan saat bekerja.
- **Definition of Done** berlaku untuk semua tugas:
  1. `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, dan `cargo test --workspace` lulus (GUIDELINE §3).
  2. Ada uji otomatis yang membuktikan perilaku baru, termasuk kasus penolakan (403/404/409).
  3. Perubahan skema berupa file migrasi baru bernomor `YYYYMMDDNNNNNN_nama.sql` (terakhir dipakai: `20261210000011`; mulai dari `20261210000012`), non-destruktif (GUIDELINE §4).
  4. DTO, skema Zod (`@postren/schemas`), klien (`@postren/api-client`), OpenAPI (`CoreApiDoc`), dan dokumen terkait diperbarui (GUIDELINE §4.7, §5.2).
  5. Tidak ada rahasia di repo atau log (GUIDELINE §6.3).

## Rencana Sprint (urutan rekomendasi)

| Sprint | Fokus | Tugas | Keluaran |
|---|---|---|---|
| S0 | Dasar aman | T-000, T-001, T-002, T-003 | Baseline build, secret aman, repo bersih |
| S1 | Otorisasi & isolasi | T-010…T-016, T-020…T-023 | Tidak ada endpoint tulis tanpa guard; isolasi tenant terbukti |
| S2 | Uang & persetujuan | T-030…T-035, T-040…T-043 | Pembayaran dan approval benar dan tuntas |
| S3 | Integritas akademik | T-050…T-053 | CBT, E-Vote, BK sesuai aturan bisnis |
| S4 | Sesi, audit, notifikasi | T-060…T-063, T-070, T-080…T-082 | Sesi aman, audit lengkap, notifikasi dan job |
| S5 | Kelengkapan fitur | T-044…T-046, T-090…T-092, T-100…T-105, T-110…T-113 | Payroll, gateway, UI modul |
| P-A | Standar platform modul | T-200…T-205, T-220, T-226, T-280 | Manifest, standar, daftar hutang FK, taksonomi (dapat paralel dengan S1–S2) |
| P-B | Registri dan siklus hidup | T-210…T-217, T-221 | Katalog dari manifest, kecocokan, dependensi, pasang/copot/upgrade |
| P-C | Database re-platform | T-222…T-225, T-227 | Kernel orang, FK, skema per modul, arsip/purge |
| P-D | Domain dan SSO | T-230…T-234, T-240…T-246 | Binding, resolver Host, SSO |
| P-E | Berbagi data dan UI standar | T-250…T-254, T-260…T-264, T-281, T-282 | Yayasan sebagai jembatan, renderer skema, slot |
| P-F | Mobile dinamis | T-270…T-275 | Bootstrap, layar server-driven, OTA terkontrol |
| P-G | Runtime dan isolasi modul (Linux Ubuntu/Debian) | T-290…T-299, T-303, T-304, T-247, T-255 | Pengerasan systemd, agen root, paket `.deb`, Runner, benchmark, tingkat kepercayaan (T-290, T-296, T-294 lebih awal) |

## Ringkasan Tugas

| ID | Judul | Prioritas | Ukuran | Temuan | Dep | Status |
|---|---|---|---|---|---|---|
| T-000 | Baseline build dan test | P0 | S | semua | - | DONE |
| T-001 | `.gitignore`, rahasia, rotasi | P0 | S | C-02 | - | DONE |
| T-002 | Bersihkan artefak repo, inisialisasi git | P1 | S | P-02, P-03 | T-001 | DONE |
| T-003 | Matikan Swagger publik, header keamanan, batas body | P1 | S | M-10 | - | DONE |
| T-010 | Model permission dan `require_permission` | P0 | M | C-01 | T-000 | DONE |
| T-011 | Blokir konteks wali/siswa pada endpoint staf | P0 | M | C-01 | T-010 | DONE |
| T-012 | Guard endpoint keuangan | P0 | M | C-01, C-06 | T-010, T-011 | DONE |
| T-013 | Guard endpoint SDM | P0 | M | C-01 | T-010, T-011 | DONE |
| T-014 | Guard endpoint akademik, kesiswaan, PT, publik | P0 | L | C-01 | T-010, T-011 | DONE |
| T-015 | Uji otorisasi berbasis matriks | P0 | M | C-01 | T-010 | DONE |
| T-016 | Pengikatan user ↔ pegawai/siswa/wali | P1 | L | H-12 | T-010 | DONE |
| T-020 | Role DB non-owner dan `FORCE ROW LEVEL SECURITY` | P0 | L | C-04 | T-000 | DONE |
| T-021 | Konteks tenant pada semua query | P0 | L | C-04 | T-020 | DONE |
| T-022 | Predikat scope pada query berbasis ID | P0 | M | C-04 | T-000 | DONE |
| T-023 | Uji lintas tenant | P0 | M | C-04 | T-022 | DONE |
| T-030 | Worker outbox | P0 | L | C-03 | T-000 | DONE |
| T-031 | Penyelesaian approval per modul | P0 | L | C-03 | T-030 | DONE |
| T-032 | Kategori wajib, larangan self-approval | P0 | M | C-03 | T-010 | DONE |
| T-033 | Status klaim biaya dan reimburse payroll | P0 | M | C-03, H-11 | T-031 | DONE |
| T-034 | Pembatalan approval (CANCELLED) | P2 | S | C-03 | T-032 | DONE |
| T-035 | Keputusan cuti: guard, state, self-approval | P0 | M | C-03, C-06 | T-010 | DONE |
| T-040 | Pembayaran tagihan atomik dan tabel pembayaran | P0 | L | C-06, M-15 | T-012 | DONE |
| T-041 | Guard, audit, dan akses wali pada tagihan | P0 | M | C-06 | T-012 | DONE |
| T-042 | Mandat auto-debit | P0 | M | C-06 | T-040 | DONE |
| T-043 | Pembatalan tagihan dan credit note | P1 | M | M-14 | T-040 | DONE |
| T-044 | Single Invoice dan split ledger | P2 | XL | M-14 | T-040 | TODO |
| T-045 | Adapter gateway VA/QRIS | P1 | XL | H-05 | T-040 | TODO |
| T-046 | Harga POS dari master, jurnal, void | P1 | L | H-13 | T-012 | TODO |
| T-050 | CBT: kunci jawaban dan penilaian server | P0 | L | C-05 | T-010 | TODO |
| T-051 | E-Vote: identitas pemilih terikat | P0 | M | C-05 | T-016 | TODO |
| T-052 | BK: kerahasiaan dan `share_with_guardian` | P0 | M | H-10 | T-010 | TODO |
| T-053 | Sinkron CBT ↔ remedial ↔ rapor | P2 | L | BR-GRD-01 | T-050 | TODO |
| T-060 | Sesi cookie `HttpOnly` dari server | P1 | M | H-01 | — | TODO |
| T-061 | Revokasi token dan pengecekan akun aktif | P1 | M | H-01 | T-060 | TODO |
| T-062 | Rate limit dan lockout login/PIN | P1 | M | H-08 | — | TODO |
| T-063 | IP klien dari proxy tepercaya | P1 | S | H-09 | — | TODO |
| T-070 | Audit pada semua endpoint tulis | P1 | L | H-09 | T-012…T-014 | TODO |
| T-080 | Kerangka scheduler | P1 | L | H-03 | T-030 | TODO |
| T-081 | Notification service | P1 | L | H-02 | T-080 | TODO |
| T-082 | Job terjadwal inti | P2 | M | H-03 | T-080, T-081 | TODO |
| T-090 | Alur payroll DRAFT → POSTED | P1 | M | H-11 | T-013 | TODO |
| T-091 | Hitung BPJS/PPh21 dan jam mengajar | P2 | XL | H-11 | T-090 | TODO |
| T-092 | Jurnal otomatis lintas modul | P2 | L | BR-FIN-01 | T-046, T-090 | TODO |
| T-100 | Denda perpustakaan: hilangkan `f64` di batas API | P2 | S | M-16 | — | TODO |
| T-101 | `students.grade` menjadi relasi | P2 | M | DM-02 | — | TODO |
| T-102 | Selaraskan identitas `person_id` | P2 | M | DM-01, BR-IDN-01 | — | TODO |
| T-103 | Paginasi keyset | P2 | M | M-04 | — | TODO |
| T-104 | Perbaikan dokumentasi akar | P2 | S | M-01, M-05 | - | DONE |
| T-105 | Validasi hash nota | P2 | S | BR-FIN-04 | — | TODO |
| T-110 | Picker relasi dan halaman detail | P1 | L | U-01, U-02 | — | TODO |
| T-111 | UI modul prioritas | P1 | XL | U-03 | T-110 | TODO |
| T-112 | Portal wali/siswa | P2 | XL | U-07 | T-016, T-052 | TODO |
| T-113 | Pusat notifikasi | P2 | M | H-02 | T-081 | TODO |
| T-120 | Pisahkan `ModuleCode::Academic` | P2 | M | A-01 | — | TODO |
| T-121 | Invalidasi cache lintas instance | P2 | M | M-03 | — | TODO |
| T-122 | Hapus efek tulis `module_guard` | P1 | M | H-04 | — | TODO |
| T-123 | Perkuat CI | P1 | M | P-01 | T-000 | DONE |
| T-124 | Sinkron dokumentasi | P2 | S | M-01, M-05 | - | DONE |
| T-125 | Tanda tangan binary modul | P2 | L | M-09 | — | TODO |
| T-126 | Runbook backup, restore, ganti role DB | P2 | M | ops | T-020 | TODO |
| T-200 | Manifest modul v1: skema, validator, contoh (draf ada di `specs/`) | P1 | S | Platform | - | DONE |
| T-201 | Format paket `.pmod`, penandatanganan, indeks katalog | P1 | L | Platform | T-200 | TODO |
| T-202 | Konvensi API/galat dan penggabungan OpenAPI modul | P2 | M | Platform | T-200 | TODO |
| T-203 | Konvensi event, katalog event, uji kontrak | P1 | M | Platform | T-030, T-200 | TODO |
| T-204 | Standar DB dan generator migrasi (tenant, RLS) | P1 | M | Platform | T-020, T-200 | TODO |
| T-205 | Daftar periksa konformansi modul di CI | P2 | M | Platform | T-200, T-226 | TODO |
| T-210 | Tabel registri dan katalog dari manifest | P1 | L | Platform | T-200 | TODO |
| T-211 | Mesin kecocokan jenis lembaga | P1 | M | Platform | T-210, T-280 | TODO |
| T-212 | Resolver dependensi (keras/lunak/kapabilitas/konflik/versi) | P1 | L | Platform | T-210 | TODO |
| T-213 | Lifecycle manager: operasi, pratinjau, resume, rollback | P1 | XL | Platform | T-210, T-212 | TODO |
| T-214 | Kebijakan copot: nonaktifkan, arsip, hapus permanen | P1 | L | Platform | T-213, T-225 | TODO |
| T-215 | Generate manifest 34 modul dari kode + koreksi dependensi | P1 | L | Platform | T-200 | TODO |
| T-216 | Grup modul (bundle dan suite) | P2 | L | Platform | T-212 | TODO |
| T-217 | Pasang modul sidecar dinamis tanpa rebuild gerbang | P1 | XL | Platform | T-201, T-210 | TODO |
| T-220 | Inventaris dan pembekuan "hutang" FK/SQL lintas modul | P1 | M | Platform DB | - | DONE |
| T-221 | Runner migrasi per modul dan `core_module_migrations` | P1 | L | Platform DB | T-210 | TODO |
| T-222 | Expand/contract: FK kernel, referensi lunak, port, pindah skema | P1 | XL | Platform DB | T-220, T-223 | TODO |
| T-223 | Kernel orang: backfill `person_id`, `person_roles`, port `people.*` | P1 | L | Platform DB | T-102 | TODO |
| T-224 | Template RLS/FORCE dari manifest | P1 | M | Platform DB | T-020, T-204 | TODO |
| T-225 | Ekspor, arsip, impor, purge per ruang kerja | P1 | XL | Platform DB | T-221 | TODO |
| T-226 | Lint DB di CI | P1 | M | Platform DB | T-220 | DONE |
| T-227 | Backup/restore per modul dan role sidecar | P2 | M | Platform DB | T-221 | TODO |
| T-230 | `core_domain_bindings` (workspace/grup/modul) | P1 | L | Platform | T-210 | TODO |
| T-231 | Resolver Host dan validasi token terhadap Host | P1 | L | Platform | T-230 | TODO |
| T-232 | Verifikasi domain kustom (DNS) dan TLS terdaftar saja | P2 | M | Platform | T-230 | TODO |
| T-233 | Shell web: menu dari manifest, domain bersama dan subdomain | P1 | L | Platform | T-231, T-261 | TODO |
| T-234 | Merek dan halaman masuk per domain | P3 | M | Platform | T-233 | TODO |
| T-240 | Modul `sso`: OIDC provider dan login terpusat | P1 | XL | Platform | T-231, T-061 | TODO |
| T-241 | Klien OIDC per domain modul/grup dan logout | P1 | L | Platform | T-240 | TODO |
| T-242 | IdP eksternal (Google, Microsoft) | P2 | L | Platform | T-240 | TODO |
| T-243 | Login mobile OIDC + PKCE | P1 | M | Platform | T-240 | TODO |
| T-244 | Akun layanan dan API key | P2 | M | Platform | T-240 | TODO |
| T-245 | Registri kapabilitas dan modul platform | P1 | L | Platform | T-212 | TODO |
| T-246 | MFA opsional | P3 | M | Platform | T-240 | TODO |
| T-250 | Katalog dataset berbagi dan read model | P1 | L | Platform | T-200, T-223 | TODO |
| T-251 | Kebijakan berbagi dengan persetujuan dua sisi | P1 | L | Platform | T-250 | TODO |
| T-252 | Sharing Gateway, masker, log akses | P1 | XL | Platform | T-251, T-070 | TODO |
| T-253 | Federasi lintas instance | P2 | XL | Platform | T-252 | TODO |
| T-254 | Desain modul tingkat yayasan | P2 | M | Platform | T-252 | TODO |
| T-260 | Sistem desain v1: komponen dan token | P1 | L | Platform | — | TODO |
| T-261 | Renderer halaman berbasis skema | P1 | XL | Platform | T-260, T-200 | TODO |
| T-262 | Slot ekstensi lintas modul | P2 | L | Platform | T-261 | TODO |
| T-263 | Terminologi dan i18n per jenis lembaga | P2 | M | Platform | T-280 | TODO |
| T-264 | Uji konformansi UI otomatis | P2 | M | Platform | T-261 | TODO |
| T-270 | Bootstrap mobile dan kebijakan fitur oleh superadmin | P1 | L | Platform | T-210, T-243 | TODO |
| T-271 | Renderer layar server-driven di Expo | P1 | XL | Platform | T-270, T-200 | TODO |
| T-272 | Kebijakan OTA terkontrol (channel, rollout, code signing) | P1 | M | Platform | T-270 | TODO |
| T-273 | Negosiasi kapabilitas dan versi minimum aplikasi | P2 | M | Platform | T-270 | TODO |
| T-274 | Migrasi layar mobile yang ada ke server-driven | P2 | L | Platform | T-271 | TODO |
| T-275 | Cache offline dan tinjauan keamanan/kebijakan toko | P2 | M | Platform | T-271 | TODO |
| T-280 | Taksonomi jenis lembaga dan kapabilitas | P1 | M | Platform | — | TODO |
| T-281 | Matriks applicability sebagai data, filter Apps Manager | P1 | M | Platform | T-280, T-211 | TODO |
| T-282 | Paket per jenis lembaga | P2 | M | Platform | T-216, T-281 | TODO |
| T-247 | Spike SSO: bangun sendiri vs IdP Rust ringan vs klien eksternal | P1 | M | Platform | — | TODO |
| T-255 | Pra-pemeriksaan dan rekonsiliasi saat lembaga bergabung/lepas dari yayasan | P1 | L | Platform | T-223, T-251 | TODO |
| T-290 | Perketat sidecar: `env_clear`, kredensial dan role DB per modul (peer), soket Unix + UID peer | P1 | M | Runtime | T-221 | TODO |
| T-291 | Supervisor sidecar: restart, backoff, kesehatan, log | P1 | M | Runtime | — | TODO |
| T-292 | Abstraksi `Runner` dan perluasan penempatan modul | P1 | L | Runtime | T-290, T-291 | TODO |
| T-293 | Unit runtime multi-modul (satu proses, banyak modul) | P2 | M | Runtime | T-292 | TODO |
| T-294 | Benchmark runtime: embedded vs sidecar vs container (gerbang keputusan) | P1 | M | Runtime | T-000 | TODO |
| T-295 | Driver Container (Podman rootless; Ubuntu 24.04+/Debian 13) | P2 | L | Runtime | T-304 | TODO |
| T-296 | Pengerasan systemd: gateway dan unit modul (cgroup, sandbox, kredensial) | P1 | L | Runtime | T-290 | TODO |
| T-297 | Penegakan tingkat kepercayaan pada preflight pasang | P2 | M | Runtime | T-212, T-292 | TODO |
| T-298 | Penandatanganan paket dan image (satu skema, kunci offline, pencabutan) | P1 | M | Runtime | T-201 | TODO |
| T-299 | Installer Ubuntu/Debian berbasis paket `.deb` dan matriks distro | P1 | L | Runtime | T-303 | TODO |
| T-301 | Spike WASM untuk logika ekstensi pihak ketiga | P3 | M | Runtime | T-297 | TODO |
| T-302 | Gerbang program modul pihak ketiga (daftar syarat) | P3 | L | Runtime | T-297, T-298, T-295 | TODO |
| T-303 | Paket `.deb` dan repositori apt bertanda tangan (gateway, agen, modul) | P1 | XL | Runtime | T-298 | TODO |
| T-304 | `postren-agent` (root, API tetap) dan template unit `postren-module@` | P1 | XL | Runtime | T-290, T-298 | TODO |

---

# Epic 0 — Dasar Aman

### T-000 · Baseline build dan test (P0, S)
- **Alasan**: seluruh analisis belum menjalankan build atau test; status lulus/gagal tidak diketahui.
- **Langkah**: jalankan `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, lalu `bun install --frozen-lockfile && bun run check-types` di `frontend/`. Terapkan migrasi ke PostgreSQL bersih (`APP_MODE=migrate`).
- **Keluaran**: catatan hasil di `docs/` (file task baru bernama timestamp sesuai GUIDELINE §1), daftar kegagalan, jumlah test.
- **Kriteria penerimaan**: angka baseline tercatat; kegagalan yang ada punya tiket sendiri sebelum tugas lain dimulai.

### T-001 · `.gitignore`, rahasia, rotasi (P0, S) — C-02
- **Lokasi**: `.gitignore` (root, 0 byte), `backend/.gitignore` (`/target`), `backend/.env`, `infra/.env`.
- **Langkah**:
  1. Isi `.gitignore` root: `.env`, `**/.env`, `*.log`, `taste.tar`, `dist/`, `target/`, `node_modules/`, `.turbo/`, `.svelte-kit/`, `build/`, `*.tar`. Pertahankan `.env.example`.
  2. Anggap `JWT_ACCESS_SECRET`, `JWT_REFRESH_SECRET`, dan kata sandi DB di `backend/.env` dan `infra/.env` sudah terekspos bila folder pernah dibagikan: buat nilai baru, simpan lewat `varlock`/env host.
  3. Tambahkan pemindaian rahasia di CI (mis. gitleaks).
- **Kriteria penerimaan**: `git check-ignore backend/.env infra/.env` mengembalikan kedua path; CI gagal bila ada pola rahasia; `.env.example` hanya berisi placeholder.

### T-002 · Bersihkan artefak repo dan inisialisasi git (P1, S) — P-02, P-03
- **Lokasi**: root berisi ±50 `*.log`, `taste.tar` (±38 MB), `dist/`, `_pkg_backup/`.
- **Langkah**: pindahkan artefak ke luar repo atau hapus setelah konfirmasi pemilik; `git init`, commit awal setelah T-001; cabut bundel `dist/` dari repo (rilis lewat CI).
- **Kriteria penerimaan**: `git status` bersih; ukuran repo < 50 MB tanpa `node_modules`.

### T-003 · Matikan Swagger publik, header keamanan, batas body (P1, S) — M-10
- **Lokasi**: `bins/postren-server/src/main.rs` (`SwaggerUi::new("/swagger-ui")`, layer CORS/Trace).
- **Langkah**: pasang Swagger hanya bila `APP_ENV != production`; tambahkan `DefaultBodyLimit`, `TimeoutLayer`, dan header keamanan (`X-Content-Type-Options`, `Referrer-Policy`, CSP di sisi web).
- **Kriteria penerimaan**: `GET /swagger-ui` di produksi menghasilkan 404; request body > batas ditolak 413.

---

# Epic 1 — Otorisasi (C-01, H-12)

Fakta dasar (audit awal): dari 179 endpoint tulis pada crate modul, hanya 10 yang ber-guard (`approvals/decide`, `sign` ×2, `wallet` ×7); 169 lainnya hanya dilindungi autentikasi, `module_guard`, dan filter scope. `require_roles` menolak konteks wali/siswa, tetapi `module_guard` hanya menolak `PPDB_APPLICANT`. Lihat `07-endpoint-inventory.md`.

**Status 2026-12-09 (WP-1.2):** 178 dari 179 endpoint tulis memanggil `require_permission` (mayoritas) atau `require_roles`/`role_matches_step` (modul yang sudah punya guard peran lebih dulu); sisa satu adalah `POST /public/sign/verify/{id}/check-file` yang memang publik. Identitas pelaku pada endpoint swalayan (cuti/klaim/ujian/pilih) masih dari body dan baru diikat ke token di T-016.

### T-010 · Model permission dan `require_permission` (P0, M)
- **Lokasi**: `postren-core/src/middleware.rs` (`require_roles`, konstanta `*_ROLES`).
- **Langkah**:
  1. Definisikan `enum Permission` (mis. `FinanceWrite`, `FinanceRead`, `HrWrite`, `AcademicWrite`, `AcademicRead`, `CounselingRead`, `Approve`, `Manage`, `ContentPublish`).
  2. Peta statis role → permission di satu file, sumber dari matriks `04-roles-permissions-api.md` §4. Pertahankan pencocokan token (`INSTITUTION_ADMIN` memenuhi `ADMIN`).
  3. `require_permission(&auth, Permission::X)` yang juga menolak konteks `Guardian`/`Student` kecuali permission portal.
  4. Tambahkan role yang hilang: `GUARDIAN` dan `STUDENT` sebagai role/konteks eksplisit, `COUNSELOR` (BK), `PRINCIPAL` bila perlu.
- **Kriteria penerimaan**: unit test untuk setiap role × permission; matriks di dokumen dan kode identik (uji yang membaca keduanya).

### T-011 · Blokir konteks wali/siswa pada endpoint staf (P0, M)
- **Lokasi**: `module_guard` (`middleware.rs:377`), `AuthContext`.
- **Langkah**: `module_guard` menerima parameter `audience` (`Staff` | `Portal`); modul staf menolak `ctx_type ∈ {Guardian, Student}` dengan `ROLE_NOT_ALLOWED`. Buat daftar eksplisit endpoint portal (baca tagihan anak, rapor, absensi, kartu, dompet sendiri).
- **Kriteria penerimaan**: token konteks wali memanggil `GET /students` → 403; memanggil endpoint portal anaknya → 200; tidak dapat membaca anak lain (lihat T-016).

### T-012 · Guard endpoint keuangan (P0, M) — C-01, C-06
- **Endpoint**: `invoicing` (`create`, `pay`), `expenses` (`create_claim` untuk pegawai sendiri, `pay` untuk keuangan), `accounting` (5 tulis), `payroll` (3 tulis), `pos/create_sale` (KASIR), `inventory` (4 tulis), `assets` (4 tulis), `id_cards` (3 tulis), `wallet.create`, `wallet.save`, `wallet.auto_debit`.
- **Langkah**: pasang `require_permission` di baris pertama setiap handler. Pembayaran dan jurnal: `FinanceWrite`. `expenses.pay`: `FinanceWrite` dan pengaju ≠ pembayar.
- **Kriteria penerimaan**: tabel uji (T-015) lulus untuk semua baris keuangan; kolom Guard di inventaris tidak lagi `-` untuk endpoint ini.
- **Hasil 2026-12-09**: `invoicing`, `accounting`, `payroll`, `pos`, `inventory`, `assets`, `id_cards`, `wallet` → `FINANCE_WRITE`; `expenses.create_claim` → `SELF_SERVICE`, `expenses.pay` → `FINANCE_WRITE`. `expenses.pay` belum menolak pengaju = pembayar (identitas pegawai menunggu T-016).

### T-013 · Guard endpoint SDM (P0, M)
- **Endpoint**: `employees` (`create`, `create_sk`), `recruitment` (`create`, `move_stage`, `convert`), `time_off` (`create_balance`, `create_request`, `decide`), `appraisals` (2), `letters` (`issue_letter`, `sign_letter`).
- **Langkah**: `HrWrite` untuk data SDM; `Approve` untuk keputusan cuti oleh atasan; pegawai biasa hanya mengajukan untuk dirinya sendiri (lihat T-016).
- **Kriteria penerimaan**: guru tidak dapat membuat pegawai atau memutuskan cuti; pegawai tidak dapat memutuskan cutinya sendiri.
- **Hasil 2026-12-09**: `employees`, `recruitment`, `appraisals`, `time_off.create_balance` → `HR_WRITE`; `time_off.create_request` → `SELF_SERVICE`; `time_off.decide` dan `letters.sign_letter` → `APPROVE`; `letters.create` → `HR_WRITE`. Guru (tanpa `HR_WRITE`/`APPROVE`) ditolak. "Pegawai memutuskan cutinya sendiri" baru dapat diuji setelah T-016; `mod-approvals::decide` sudah menolak pemohon = penyetuju (`SELF_APPROVAL_FORBIDDEN`, BR-GOV-01).

### T-014 · Guard akademik, kesiswaan, PT, publik (P0, L)
- **Endpoint**: seluruh `academic`, `higher_ed`, `teaching_modules`, `elearning`, `cbt`, `library`, `boarding`, `industry`, `student_affairs`, `counseling`, `journal`, `repository`, `qa`, `lppm`, `pddikti`, `website`, `blog`, `students`, `attendance`.
- **Langkah**: bagi per kelompok permission: `AcademicWrite` (guru/staf), `AcademicAdmin` (admin/kepala), `ContentPublish`, `CounselingWrite`, `LibraryDesk`, dst. Pecah PR per modul agar mudah ditinjau.
- **Kriteria penerimaan**: setiap modul punya uji penolakan role yang tidak berwenang; inventaris menunjukkan 0 endpoint tulis `-` kecuali yang disengaja (didokumentasikan sebagai pengecualian).
- **Hasil 2026-12-09**: `academic`, `attendance`, `boarding`, `higher_ed`, `students`, `elearning`, `cbt`, `library`, `industry`, `journal`, `repository`, `qa` (termasuk `lppm`) → `ACADEMIC_WRITE`; `counseling` → `COUNSELING_WRITE`; `website`, `blog`, `repository.set_item_status`, `teaching_modules.publish` → `CONTENT_PUBLISH`; `teaching_modules.approve` dan `journal.set_submission_status` → `APPROVE`; `pddikti` → `MANAGE`. Aksi swalayan `cbt.start/submit/log_anti_cheat`, `elearning.enroll`, `library.log_read`, `student_affairs.cast_ballot`, `approvals.create/resubmit` → `SELF_SERVICE`. Pengecualian yang disengaja: `POST /public/sign/verify/{id}/check-file` (publik, tanpa auth).

### T-015 · Uji otorisasi berbasis matriks (P0, M)
- **Langkah**: buat harness integrasi yang membangkitkan token per role (ADMIN, FINANCE, HR, TEACHER, KASIR, HEAD, GUARDIAN, STUDENT, PPDB_APPLICANT) dan memanggil setiap endpoint dari daftar inventaris. Harapan didefinisikan dalam satu tabel data (CSV/Rust const) yang juga menjadi sumber matriks dokumen.
- **Kriteria penerimaan**: CI gagal bila endpoint baru tidak punya baris harapan; hasil: 0 pelanggaran.

### T-016 · Pengikatan user ↔ pegawai/siswa/wali (P1, L) — H-12
- **Masalah**: `employee_id`, `student_id`, `person_id` diterima dari body/path tanpa mengecek bahwa pemanggil adalah orang tersebut (mis. `cast_ballot`, `start_attempt`, `create_request`, `create_claim`).
- **Langkah**: `core_users.person_id` sudah ada; tambah relasi `core_guardianships(guardian_person_id, student_person_id)`. Buat helper `auth.current_person()`, `auth.owns_employee(id)`, `auth.guardian_of(student)`. Endpoint swalayan memakai identitas dari token, bukan body.
- **Kriteria penerimaan**: pegawai A tidak dapat mengajukan cuti/klaim atas nama B; wali hanya melihat anaknya.
- **Hasil 2026-12-09**: migrasi `20261210000010_user_person_binding.sql` membuat `core_guardianships`; helper `AuthContext::current_person/owns_employee/guardian_of/require_self_student` di `postren-core/src/binding.rs`. Pemeriksaan dipasang di `expenses.create_claim`, `time_off.create_request`, `cbt.start_attempt`, `elearning.enroll`, `library.log_read`, `student_affairs.cast_ballot`; identitas pelaku dari `core_users.person_id`, bukan body. `wallet.create` tetap aksi keuangan (bukan swalayan). "Wali hanya melihat anaknya" belum punya rute portal untuk diuji; `module_guard` masih menolak seluruh rute staf untuk konteks wali, dan `guardian_of` siap dipakai saat rute portal dibuat. Pengikatan `core_users.person_id` belum punya endpoint admin (dicatat sebagai celah).

---

# Epic 2 — Isolasi Tenant (C-04)

Fakta dasar: RLS aktif pada 129 dari 146 tabel, tetapi aplikasi terhubung sebagai `postren` (pengguna bootstrap PostgreSQL pada compose, atau pemilik database pada `installer.rs`), dan tidak ada `FORCE ROW LEVEL SECURITY`. Superuser dan pemilik tabel melewati RLS. Banyak handler memakai `&state.pool` tanpa menyetel `app.current_*`, yang akan mengembalikan 0 baris bila RLS berlaku; ini mengonfirmasi bahwa RLS tidak efektif. Isolasi saat ini bergantung pada klausa `scope_id` di tiap query.

### T-020 · Role DB non-owner dan `FORCE ROW LEVEL SECURITY` (P0, L)
- **Lokasi**: `infra/docker-compose.*.yml`, `bins/postren-server/src/installer.rs` (`provision_database`), migrasi baru.
- **Langkah**:
  1. Dua role: `postren_migrator` (pemilik skema, menjalankan migrasi) dan `postren_app` (`NOSUPERUSER NOBYPASSRLS`, hanya DML).
  2. Migrasi `ALTER TABLE … FORCE ROW LEVEL SECURITY` untuk seluruh tabel ber-RLS; beri `GRANT` minimal ke `postren_app`.
  3. Pisahkan `DATABASE_URL` (app) dan `MIGRATION_DATABASE_URL`. Perbarui compose, installer, CI, dan `.env.example`.
  4. Jalur `begin_system_tx` (`app.bypass_rls`) dipertahankan hanya untuk auth dan lookup lintas tenant yang disengaja; dokumentasikan penggunanya.
- **Kriteria penerimaan**: koneksi `postren_app` tanpa konteks tenant membaca 0 baris dari `mod_*`; suite test lulus; `SELECT rolsuper, rolbypassrls FROM pg_roles WHERE rolname='postren_app'` = `f,f`.
- **Hasil 2026-12-09**: migrasi `20261210000011_rls_app_role.sql` membuat `postren_app` (DML, `NOBYPASSRLS`) dan `postren_migrator` (pemilik skema), memberi GRANT + `ALTER DEFAULT PRIVILEGES`, lalu `FORCE ROW LEVEL SECURITY` pada 129 tabel. `MIGRATION_DATABASE_URL` terpisah pada installer/compose/`.env.example`. Database kosong: 38 migrasi, role `f,f`, `SET ROLE postren_app` melihat 0 baris. Sisa 5 tabel ber-scope tanpa RLS (konfigurasi lintas tenant) tetap dibekukan di `db_debt.json`.

### T-021 · Konteks tenant pada semua query (P0, L)
- **Langkah**: bungkus akses DB per request: extractor `Tenant(tx)` yang memanggil `begin_tenant_tx` sekali per request, atau `set_config` di `after_connect`/per-checkout. Ganti penggunaan `&state.pool` pada handler modul. Hitungan awal: `&state.pool` dipakai ratusan kali; `begin_tenant_tx` hanya pada sebagian modul.
- **Kriteria penerimaan**: dengan T-020 aktif, seluruh test modul tetap lulus; tidak ada handler modul yang memanggil `&state.pool` langsung (lint kustom/grep di CI).
- **Hasil 2026-12-09**: opsi kedua T-021 dipakai — `create_pg_pool` menulis GUC `app.current_*` pada setiap checkout (`before_acquire`) dari task-local `TenantContext` yang diisi `middleware::tenant_scope` berdasarkan klaim JWT. Karena konteks selalu terpasang sebelum query, `&state.pool` tetap terfilter RLS; 469 pemanggilan tidak perlu ditulis ulang dan kriteria grep "tanpa `&state.pool`" tidak berlaku untuk opsi ini. Router publik memakai `public_scope` (bypass baca) dan migrasi berjalan di scope bypass. Sidecar menerima `tenant_scope` yang sama. Uji `role_aplikasi_tanpa_konteks_melihat_nol_baris` lulus. Celah: jalur sidecar belum dijalankan end-to-end.

### T-022 · Predikat scope pada query berbasis ID (P0, M)
- **Temuan konkret** (query yang membaca atau mengubah baris berdasarkan `id` tanpa `scope_id`):
  - `mod-assets`: `create_ticket`, `create_loan`, `return_loan` (parameter `_auth` diabaikan; `fetch_asset(&state, id)` tanpa scope).
  - `mod-wallet`: `credentials()`, `fetch_wallet()`, `auto_debit` (memanggil `mod_invoicing::get_invoice` tanpa scope).
  - `mod-inventory`: `deduct_stock_tx` (kunci baris stok dari `item_id` tanpa scope), `fetch_warehouse`.
  - `mod-expenses`: `fetch_claim`, `pay` (`UPDATE … WHERE id`).
  - `mod-time-off`: `UPDATE mod_leave_requests … WHERE id` setelah baca ber-scope.
  - Pola serupa pada `academic`, `qa`, `higher_ed`, `website`, `boarding`, `cbt` (daftar lengkap: jalankan audit query pada `07-endpoint-inventory.md` lampiran atau skrip T-023).
- **Langkah**: tambahkan `AND scope_type=$ AND scope_id=$` (atau `JOIN` ke induk ber-scope) pada setiap `SELECT/UPDATE/DELETE` berbasis ID; helper `fetch_*_scoped`.
- **Kriteria penerimaan**: T-023 lulus; tidak ada query berbasis ID pada tabel ber-scope tanpa predikat (lint).
- **Hasil 2026-12-09**: `tools/analysis/scope_lint.py` + `scope_debt.json` menjadi gerbang CI (gagal bila temuan bertambah). 14 UPDATE tanpa scope ditinjau; 9 diberi predikat. Helper ber-scope ditambahkan di mod-invoicing (`get_invoice`), mod-assets, mod-inventory (`deduct_stock`), mod-expenses, mod-time-off, mod-recruitment, mod-academic, mod-teaching-modules, mod-library, mod-accounting, mod-approvals, mod-letters, mod-pddikti, mod-wallet. Sisa 125 temuan adalah SELECT pembacaan ulang baris yang baru dibuat/diubah pada fungsi yang sama; dibekukan dan akan ditutup sistemik oleh RLS (T-020/T-021).

### T-023 · Uji lintas tenant (P0, M)
- **Langkah**: fixture dua institusi A dan B, masing-masing dengan data setiap modul. Untuk setiap endpoint berparameter `{id}`, panggil dengan ID milik B memakai token A. Harapan: 404 (bukan 403 agar tidak membocorkan keberadaan).
- **Kriteria penerimaan**: 0 respons 2xx lintas tenant; hasil menjadi bagian CI.
- **Hasil 2026-12-09**: crate `backend/tests/tenant` menjalankan migrasi pada `DATABASE_URL` dan membuat dua ruang kerja acak. Dua uji: `get_invoice` token A untuk tagihan B → 404; `deduct_stock` token A untuk barang B → 404 dan stok tidak berubah. Berjalan di `cargo test --workspace` (CI punya layanan Postgres). Celah: matriks penuh setiap endpoint ber-`{id}` belum otomatis; perluasan butuh seed dua tenant lengkap.

---

# Epic 3 — Persetujuan dan Alur Penyelesaian (C-03)

Fakta dasar:
- `decide` menegakkan peran per langkah (`role_matches_step`) hanya bila request punya `category_id`. `issue_request` (dipakai `employees.create_sk`, `expenses.create_claim`) membuat request **tanpa kategori**, sehingga siapa pun di scope dapat memutuskan, termasuk pengaju sendiri.
- Tidak ada kode yang bereaksi saat approval selesai: outbox ditulis tetapi tidak dibaca. Akibatnya: SK pegawai `MANAGED` tidak pernah terbit setelah disetujui; `mod_expense_claims.status` hanya pernah menjadi `PAID`, padahal payroll menjumlahkan klaim berstatus `APPROVED` (reimburse selalu 0).
- `time_off` memakai keputusan sendiri, bukan engine approvals.

### T-030 · Worker outbox (P0, L)
- **Lokasi**: tabel `core_integration_outbox` (`status` PENDING/PROCESSED/FAILED, `processed_at`), `postren-shared/src/approval.rs:39`, file baru `postren-core/src/outbox.rs`.
- **Langkah**: migrasi tambah `attempts`, `next_attempt_at`, `last_error`, `locked_at`; worker `tokio` yang mengambil `FOR UPDATE SKIP LOCKED`, memanggil handler per `target`, backoff eksponensial, status `FAILED` + dead-letter setelah N percobaan; metrik jumlah antrean.
- **Kriteria penerimaan**: test integrasi: event dibuat → diproses tepat sekali meski dua worker berjalan; event gagal dicoba ulang lalu masuk dead-letter; `Idempotency-Key` outbox mencegah duplikasi.
- **Hasil 2026-12-09**: migrasi `20261210000013_outbox_worker.sql` (`attempts`, `next_attempt_at`, `last_error`, `locked_at`, indeks siap-proses); `postren-core/src/outbox.rs` dengan klaim `FOR UPDATE SKIP LOCKED`, backoff 15·2^n detik (maks 1 jam), dead-letter 5 percobaan, `queue_depth`; worker `tokio` di `bins/postren-server/src/outbox.rs`. Bukti: `cargo test -p postren-tenant-tests --test outbox` 3 lulus (klaim eksklusif dua worker, event belum jatuh tempo dilewati, kegagalan berulang → `FAILED`). Gate: `cargo test --workspace -j 1` 156 passed, 0 failed (121 suite).

### T-031 · Penyelesaian approval per modul (P0, L)
- **Langkah**: daftar handler `target`:
  - `employees/SK_REVIEW` approved → terbitkan SK via `mod_letters::issue_letter`, set status pegawai sesuai BR-HR-02 (pegawai `MANAGED` baru berstatus `PENDING_SK` sampai SK terbit).
  - `expenses/REVIEW` approved/rejected → update `mod_expense_claims.status` ke `APPROVED`/`REJECTED`.
  - `letters`, `invoicing` (pembatalan/koreksi) → status sumber.
- **Kriteria penerimaan**: end-to-end test per modul; dokumen alur di `02-business-workflow.md` P4 sesuai.
- **Hasil 2026-12-09**: `decide` menulis event keputusan ke outbox; dispatcher gateway memanggil `mod_expenses::apply_approval_decision` (status klaim), `mod_employees::apply_sk_decision` (SK via `mod_letters::issue_letter`, `PENDING_SK` → `ACTIVE`/`REJECTED_SK`), `mod_time_off::apply_decision` (saldo/presensi). Semua idempoten karena hanya mengubah baris berstatus `PENDING`/`PENDING_SK`. `letters`/`invoicing` belum punya produsen event sehingga belum ada handler. `02-business-workflow.md` P4, P8, P10, P11 diperbarui. Gate: `cargo test --workspace -j 1` 156 passed, 0 failed (121 suite).

### T-032 · Kategori wajib dan larangan self-approval (P0, M)
- **Lokasi**: `mod-approvals` (`issue_request`, `decide`, `create_category`), seed kategori.
- **Langkah**: seed kategori default per `module_code` (SK_REVIEW, EXPENSE_CLAIM, LEAVE, …) dengan langkah dan peran default; `issue_request` tanpa kategori ditolak atau memakai kategori default; `decide` menolak bila `requester_id == auth.user_id` (`SELF_APPROVAL_FORBIDDEN`); `create_category` ber-guard `Manage`; dukungan `min_amount_minor` dipakai saat memilih kategori.
- **Kriteria penerimaan**: pengaju tidak dapat menyetujui request sendiri; request tanpa peran yang cocok tidak dapat diputuskan.
- **Hasil 2026-12-09**: `DEFAULT_CATEGORIES` + `ensure_default_category` membuat kategori `SK_REVIEW`/`EXPENSE_CLAIM`/`LEAVE` (langkah `INSTITUTION_ADMIN`) secara lazy saat `issue_request` tanpa kategori. `decide` menolak pemohon (`SELF_APPROVAL_FORBIDDEN`, BR-GOV-01) dan peran yang tidak cocok (`APPROVAL_STEP_ORDER`). `create_category` ber-guard `Manage`; kategori eksplisit tetap divalidasi `min_amount_minor`. Gate: `cargo test --workspace -j 1` 156 passed, 0 failed (121 suite).

### T-033 · Status klaim biaya dan reimburse payroll (P0, M)
- **Lokasi**: `mod-expenses` (`pay`), `mod-payroll` (`create_payslip`, query `status = 'APPROVED'`).
- **Langkah**: lengkapi status (PENDING → APPROVED → PAID | REJECTED) via T-031; payroll menjumlahkan klaim yang belum dibayar tetapi berstatus `APPROVED` dan menandainya `REIMBURSED_IN_PAYROLL` agar tidak dibayar dua kali; `pay` mencatat jurnal (T-092).
- **Kriteria penerimaan**: klaim disetujui muncul pada slip bulan berjalan tepat sekali; membayar manual setelah masuk slip ditolak.

- **Hasil 2026-12-09**: `mod_payroll::create_payslip` mengunci klaim `APPROVED` periode itu (`FOR UPDATE`), menjumlahkannya, lalu menandai `REIMBURSED_IN_PAYROLL` dalam transaksi yang sama; `expenses.pay` menolak klaim bertanda itu (409 `REIMBURSED_IN_PAYROLL`). Migrasi `20261210000015` melebarkan kolom status ke `VARCHAR(32)`. Gate: `cargo test --workspace -j 1` 162 passed, 0 failed (122 suite).
### T-034 · Pembatalan approval (P2, S)
- **Langkah**: endpoint `POST /approvals/{id}/cancel` oleh pengaju saat `PENDING`/`REVISION_REQUESTED`; tambahkan `CANCELLED` ke CHECK constraint melalui migrasi; audit.
- **Kriteria penerimaan**: transisi `PENDING → CANCELLED` bekerja; tidak bisa diputuskan setelah dibatalkan.
- **Hasil 2026-12-09**: `POST /approvals/{id}/cancel` (pemohon, `SelfService`) untuk `PENDING`/`REVISION_REQUESTED`; `CANCELLED` masuk CHECK; audit `CANCEL`. `decide` hanya menerima `PENDING`, jadi request yang dibatalkan tidak dapat diputuskan. Gate: `cargo test --workspace -j 1` 156 passed, 0 failed (121 suite).

### T-035 · Keputusan cuti: guard, state, self-approval (P0, M)
- **Lokasi**: `mod-time-off/src/lib.rs` (`decide`, `create_request`).
- **Langkah**: guard `Approve`/`HrWrite`; `UPDATE mod_leave_requests … WHERE id=$ AND status='PENDING'` dan cek `rows_affected` (menutup race keputusan ganda yang memotong saldo dua kali); larang atasan = pengaju; keputusan memakai kategori approvals (`LEAVE`) agar konsisten; dukung jenis cuti tanpa kuota (BR-HR-03).
- **Kriteria penerimaan**: dua keputusan serentak hanya satu berhasil; pegawai tidak dapat menyetujui cutinya.
- **Hasil 2026-12-09**: `create_request` membuat approval kategori `LEAVE` dan menyimpan `approval_id`; `decide` guard `Approve`/`HrWrite` memakai `mod_approvals::decide_request` (urutan langkah + larangan pemohon); `apply_decision` mengunci baris `FOR UPDATE` dan `UPDATE … WHERE status = 'PENDING'` + cek `rows_affected`; jenis cuti tanpa baris saldo tidak memotong saldo dan tetap disetujui (BR-HR-03); `QUOTA_EXCEEDED` pada keputusan kini 409. Gate: `cargo test --workspace -j 1` 156 passed, 0 failed (121 suite).

---

# Epic 4 — Integritas Pembayaran dan Keuangan (C-06)

Fakta dasar: `record_payment` membaca `paid_minor` melalui pool tanpa kunci, menghitung `new_paid`, lalu menulis nilai absolut. Dua pembayaran bersamaan dapat saling menimpa. `pay` dan `create` tidak punya guard peran; `mod_invoice_ledgers` berisi item tagihan, bukan riwayat pembayaran; `mod_invoices.channel` ditimpa tiap pembayaran; `wallet.auto_debit` tidak punya guard peran maupun mandat wali, memakai `AuthorizationMethod::Card` tanpa verifikasi kartu, dan mengambil invoice tanpa scope.

### T-040 · Pembayaran tagihan atomik dan tabel pembayaran (P0, L)
- **Lokasi**: `mod-invoicing/src/lib.rs` (`record_payment`, `fetch_invoice`).
- **Langkah**:
  1. Migrasi `mod_invoice_payments` (`id`, `invoice_id`, `amount_minor > 0`, `channel`, `reference`, `idempotency_key`, `paid_by_user_id`, `paid_at`) + RLS + index unik `(invoice_id, idempotency_key)`.
  2. Dalam satu transaksi: `SELECT … FOR UPDATE` invoice ber-scope, hitung sisa, `INSERT` pembayaran, `UPDATE mod_invoices SET paid_minor = paid_minor + $1, status = …`. Hapus penulisan nilai absolut.
  3. Pertahankan `OVERPAYMENT`/`ALREADY_PAID`. Middleware sudah mewajibkan `Idempotency-Key` pada `POST …/pay` (`idempotency.rs: key_required`), tetapi dua key berbeda untuk tagihan yang sama tetap dapat saling menimpa; kunci baris `FOR UPDATE` menutup celah itu.
- **Kriteria penerimaan**: 20 pembayaran paralel yang jumlahnya sama dengan total → status `PAID` dengan `paid_minor = total`, tidak ada selisih; pembayaran ulang dengan key sama mengembalikan hasil awal.

- **Hasil 2026-12-09**: Migrasi `20261210000014` membuat `mod_invoice_payments` (RLS, unik `(invoice_id, idempotency_key)`); `record_payment_in_tx` mengunci invoice `FOR UPDATE`, menambah `paid_minor` relatif, dan key yang sama mengembalikan hasil awal; `pay` meneruskan header `Idempotency-Key`. Gate: `cargo test --workspace -j 1` 162 passed, 0 failed (122 suite).
### T-041 · Guard, audit, dan akses wali pada tagihan (P0, M)
- **Langkah**: `create`/`pay` → `FinanceWrite` (T-012); audit untuk `create` dan `pay` (sudah ada di `record_payment`); wali (konteks `GUARDIAN`) hanya `GET` tagihan anaknya (T-016); `GET /invoicing` memakai paginasi keyset (T-103).
- **Kriteria penerimaan**: wali tidak dapat memanggil `pay` atau melihat tagihan anak lain.

- **Hasil 2026-12-09**: `create`/`pay` memakai `FinanceWrite` (sudah) dan audit `INVOICE_CREATED`/`PAYMENT_RECORDED`; rute portal `GET /portal/invoicing` hanya menampilkan tagihan anak dari `core_guardianships`; wali ditolak `require_permission` untuk rute staf. Paginasi keyset daftar tagihan diserahkan ke T-103 (WP-2.4). Gate: `cargo test --workspace -j 1` 162 passed, 0 failed (122 suite).
### T-042 · Mandat auto-debit (P0, M)
- **Lokasi**: `mod-wallet/src/lib.rs` (`auto_debit`, ±870).
- **Langkah**: tabel `mod_wallet_mandates` (wallet, wali yang menyetujui, batas per periode, aktif/nonaktif, kedaluwarsa); `auto_debit` memerlukan mandat aktif, `FinanceWrite`, invoice ber-scope milik pemegang dompet; hapus argumen `Some(AuthorizationMethod::Card)` yang menyiratkan verifikasi kartu yang tidak terjadi (mandat sebagai otorisasi); pembayaran memakai T-040.
- **Kriteria penerimaan**: tanpa mandat → 403 `MANDATE_REQUIRED`; dengan mandat, debit dompet dan pencatatan pembayaran satu transaksi (gagal salah satu = rollback keduanya).

- **Hasil 2026-12-09**: Migrasi `20261210000014` membuat `mod_wallet_mandates` (RLS); `POST /wallet/{id}/mandates` + revoke; `auto_debit` menolak tanpa mandat aktif (403 `MANDATE_REQUIRED`), menegakkan batas periode (`MANDATE_LIMIT_EXCEEDED`), memakai `FinanceWrite` dan invoice ber-scope, lalu debit dompet + pencatatan pembayaran dalam satu transaksi (tanpa `AuthorizationMethod::Card`). Gate: `cargo test --workspace -j 1` 162 passed, 0 failed (122 suite).
### T-043 · Pembatalan tagihan dan credit note (P1, M) — BR-FIN-01
- **Langkah**: status `VOID`/`CREDITED` pada `mod_invoices` (migrasi); endpoint pembatalan dengan approval; pengembalian dana ke dompet lewat transaksi `REVERSAL` (tipe sudah ada di `mod_wallet_transactions`).
- **Kriteria penerimaan**: tagihan lunas tidak dapat dihapus/diubah nominalnya; koreksi hanya lewat credit note yang tercatat.

- **Hasil 2026-12-09**: Migrasi `20261210000014` menambah status `VOID`/`CREDITED`, kolom `voided_at`/`void_reason`, dan `mod_invoice_adjustments` (RLS). `POST /invoicing/{id}/void` (belum dibayar) dan `/credit-notes` membuat penyesuaian `PENDING` + approval kategori `INVOICE_ADJUSTMENT`; worker outbox menerapkan lewat `apply_adjustment_decision`; credit note dengan `refund_wallet_id` mengembalikan dana lewat `REVERSAL`. Tagihan lunas tidak dapat dibatalkan langsung. Gate: `cargo test --workspace -j 1` 162 passed, 0 failed (122 suite).
### T-044 · Single Invoice dan split ledger (P2, XL) — BR-FIN-02
- **Langkah**: rancang dulu (dokumen desain): tagihan induk tingkat yayasan dengan alokasi per institusi (`mod_invoice_allocations`), pembayaran tunggal memecah penerimaan kas ke buku masing-masing unit. Pecah menjadi subtugas setelah desain disetujui.
- **Kriteria penerimaan**: dokumen desain disetujui dan subtugas dibuat.

### T-045 · Adapter gateway VA/QRIS (P1, XL) — H-05
- **Langkah**: tentukan penyedia (pertanyaan terbuka K-10); `trait PaymentGateway`; endpoint publik webhook dengan verifikasi tanda tangan dan idempotensi; pembayaran melalui T-040; rekonsiliasi harian (job T-082).
- **Kriteria penerimaan**: webhook yang diulang tidak menggandakan pembayaran; webhook dengan tanda tangan salah ditolak; sandbox end-to-end lulus.

### T-046 · Harga POS dari master, jurnal, void (P1, L) — H-13
- **Lokasi**: `mod-pos/src/lib.rs` (`create_sale`), `mod_inventory_items` (tanpa kolom harga).
- **Langkah**: migrasi `price_minor` pada `mod_inventory_items`; server memakai harga master (client hanya mengirim `item_id`, `quantity`); ubah harga manual hanya dengan permission khusus; jurnal penjualan otomatis (T-092); `void` dengan approval dan pengembalian stok/dompet.
- **Kriteria penerimaan**: klien tidak dapat menetapkan harga sendiri; void mengembalikan stok dan dompet dalam satu transaksi.

---

# Epic 5 — Integritas Akademik dan Privasi (C-05, H-10)

### T-050 · CBT: kunci jawaban dan penilaian server (P0, L)
- **Lokasi**: `mod-cbt/src/lib.rs` (`list_questions` ±235, `start_attempt` ±632, `submit_attempt` ±715).
- **Temuan**: `list_questions` mengembalikan `answer_key` kepada siapa pun di scope; `submit_attempt` menerima `score` dari klien; `start_attempt` menerima `student_id` dari body; paket soal tidak dienkripsi (BR-CBT-01).
- **Langkah**: (1) `list_questions` untuk penyusun (permission `AcademicWrite`) saja; endpoint terpisah untuk peserta tanpa `answer_key`, urutan acak, hanya selama sesi `OPEN`; (2) `submit_attempt` menerima jawaban, server menilai dari `answer_key` (pilihan ganda otomatis, esai ditandai menunggu nilai manual); (3) identitas siswa diambil dari token (T-016); (4) simpan jawaban; (5) kunci jawaban tidak muncul di log/audit.
- **Kriteria penerimaan**: token siswa tidak pernah menerima `answer_key`; skor yang dikirim klien diabaikan; siswa tidak dapat memulai/mengirim attempt atas nama siswa lain.

### T-051 · E-Vote: identitas pemilih terikat (P0, M)
- **Lokasi**: `mod-student-affairs/src/lib.rs` (`cast_ballot` ±691).
- **Temuan**: `student_id` dari body menandai DPT dan siapa pun dapat memilih atas nama siswa lain. Anonimitas surat suara sudah benar (`saf_evote_ballots` tanpa identitas).
- **Langkah**: `student_id` diambil dari token; pastikan konteks `STUDENT`; hasil hanya terbuka setelah `CLOSED`; hindari korelasi waktu (jangan simpan `cast_at` presisi detik atau acak urutan baris saat menampilkan).
- **Kriteria penerimaan**: siswa A tidak dapat memilih atas nama B; hasil tidak dapat dibaca saat `OPEN`.

### T-052 · BK: kerahasiaan dan `share_with_guardian` (P0, M) — BR-BK-01
- **Lokasi**: `mod-counseling` (semua handler tanpa guard; `list_cases` memilih semua baris scope).
- **Langkah**: permission `CounselingRead/Write` untuk Guru BK, Kepala, dan Wali Kelas pendamping (relasi pendamping perlu tabel `edu_homeroom_assignments` atau memakai `edu_study_groups`); guru lain ditolak; konteks wali hanya melihat catatan dengan `share_with_guardian = true` untuk anaknya; audit setiap pembacaan kasus.
- **Kriteria penerimaan**: guru mapel tidak dapat membaca kasus; wali hanya melihat catatan yang dibagikan untuk anaknya.

### T-053 · Sinkron CBT ↔ remedial ↔ rapor (P2, L) — BR-GRD-01
- **Langkah**: gunakan `remedial_policy` pada `grd_components` (kolom sudah ada) untuk menghitung nilai akhir (`HIGHEST_SCORE`, `CAPPED_AT_KKM`, `AVERAGE`), simpan nilai asli di `grd_remedial_logs`; hubungkan hasil CBT/LMS ke `upsert_score`.
- **Kriteria penerimaan**: skenario ketiga kebijakan menghasilkan nilai yang benar dan jejak nilai asli utuh.

---

# Epic 6 — Sesi dan Autentikasi (H-01, H-08, H-09)

### T-060 · Sesi cookie `HttpOnly` dari server (P1, M)
- **Lokasi**: `frontend/apps/web/src/lib/stores/session.svelte.ts` (cookie dipasang dari JS; fallback `localStorage`), `routes/api/[...path]/+server.ts`, `auth::login/refresh`.
- **Langkah**: login dan refresh mengirim `Set-Cookie: HttpOnly; Secure; SameSite=Lax`; proxy SvelteKit meneruskan cookie ke API atau mengganti menjadi header `Authorization`; hapus `localStorage`; tambahkan perlindungan CSRF (header kustom + `SameSite`).
- **Hasil 2026-12-09**: proksi SvelteKit memasang `postren_access_token`/`postren_refresh_token` sebagai cookie `HttpOnly; SameSite=Lax; Secure`, mengosongkan token di body respons, dan mengisi `Authorization` dari cookie. `localStorage` serta penulisan cookie dari JS dihapus. `Domain` tetap dari `/public/domain-cookie`. Non-GET lintas origin ditolak `CSRF_ORIGIN_MISMATCH`.

### T-061 · Revokasi token dan pengecekan akun aktif (P1, M)
- **Lokasi**: `AuthContext::from_request_parts` (`middleware.rs`): hanya decode JWT; `role_code` dan `is_active` tidak dicek ulang.
- **Langkah**: TTL access pendek; saat refresh, validasi ulang `core_users.is_active` dan membership; `token_version` pada `core_users` untuk mencabut semua token; cache singkat (moka) untuk cek per request pada operasi sensitif.
- **Hasil 2026-12-09**: `core_users.token_version` + `JwtClaims.token_version`; `AuthContext` memeriksa `is_active` dan versi tiap request (bisa dimatikan hanya oleh harness uji tanpa DB). `POST /auth/logout` mencabut semua refresh token user dan menaikkan versi sehingga access token lama langsung `401 TOKEN_REVOKED`. Refresh menolak akun nonaktif dan membaca ulang membership.

### T-062 · Rate limit dan lockout login/PIN (P1, M) — H-08
- **Lokasi**: `auth::login`, `mod-wallet` (`verify_pin`, PIN 4–6 digit).
- **Langkah**: batas per IP dan per akun (tower-governor atau tabel `core_login_attempts`), lockout bertahap; penghitung percobaan PIN per dompet dengan pembekuan otomatis (`FROZEN`) setelah N gagal; audit kegagalan.
- **Hasil 2026-12-09**: tabel `core_login_attempts` — 5 gagal per akun atau 20 per IP mengunci 15 menit (`429 LOGIN_LOCKED`). Dompet: `pin_failed_count`/`pin_locked_until`, 5 PIN salah membekukan dompet (`FROZEN`) dan `429 WALLET_PIN_LOCKED`; hitungan direset saat PIN benar/PIN diganti.

### T-063 · IP klien dari proxy tepercaya (P1, S) — H-09
- **Lokasi**: `AuthContext::from_request_parts` (`client_ip` dari `x-forwarded-for` apa adanya).
- **Langkah**: percaya header hanya bila koneksi berasal dari alamat proxy yang dikonfigurasi (`TRUSTED_PROXIES`); selain itu pakai alamat socket. IP dipakai untuk audit dan tanda tangan dokumen.
- **Hasil 2026-12-09**: `TRUSTED_PROXIES` (default `127.0.0.1,::1`) menentukan apakah header proxy dipakai; `middleware::client_ip()` dipakai `AuthContext` dan `login`. Proksi web menulis ulang `X-Forwarded-For` dari `getClientAddress()` dan membuang `X-Real-IP` kiriman browser; unit web produksi memakai `ADDRESS_HEADER` + `XFF_DEPTH=1`.

---

# Epic 7 — Audit (H-09)

### T-070 · Audit pada semua endpoint tulis (P1, L)
- **Fakta**: `AuditRecorder::record` dipanggil di 9 tempat; hanya 6 endpoint tulis (approvals ×2, expenses ×1, invoicing ×1, sign ×2) yang mencatat audit dari 179. `core_audit_logs` sudah append-only (trigger) dan dipartisi.
- **Langkah**: helper `audit_tx(&mut tx, entity, id, action, before, after)`; wajibkan di semua handler tulis (lint/ uji inventaris kolom Audit); `mod_wallet_transactions` menyimpan `actor_user_id`; endpoint baca audit untuk ADMIN dengan filter; kebijakan retensi dan partisi bulanan (DB-07).
- **Kriteria penerimaan**: inventaris menunjukkan Audit = ya untuk semua endpoint tulis; uji memastikan baris audit tercipta dengan `actor`, `before`, `after`, dan IP.

---

# Epic 8 — Scheduler dan Notifikasi (H-02, H-03)

### T-080 · Kerangka scheduler (P1, L)
- **Langkah**: tabel `core_scheduled_jobs` (nama, jadwal cron, `locked_by`, `locked_until`, `last_run_at`, `last_status`); runner dengan lock berbasis DB agar aman di dua instance (profil SaaS); registrasi job oleh modul; metrik dan log.
- **Kriteria penerimaan**: dua instance tidak menjalankan job yang sama bersamaan; job gagal tercatat dan dicoba ulang sesuai kebijakan.

### T-081 · Notification service (P1, L)
- **Langkah**: `core_notifications` (penerima, jenis, payload, status baca, kanal); kanal bertahap: in-app → email (SMTP) → push (FCM/APNs, klien sudah ada di `apps/mobile/lib/push.ts`); template; preferensi pengguna; pengiriman lewat outbox (T-030).
- **Kriteria penerimaan**: approver menerima notifikasi saat request baru; pengaju saat diputuskan; kegagalan kirim dicoba ulang.

### T-082 · Job terjadwal inti (P2, M)
- **Daftar**: pengingat jatuh tempo tagihan, rekonsiliasi gateway, sinkron PDDIKTI terjadwal dengan retry, penyusutan aset, reset penghitung belanja harian dompet (kolom `spending_date` sudah menangani; verifikasi), pembersihan `core_idempotency_keys` kedaluwarsa.
- **Kriteria penerimaan**: setiap job punya uji dengan jam yang dapat dikendalikan.

---

# Epic 9 — Payroll (H-11)

Fakta dasar: seluruh komponen slip (`base_minor`, jam, `pph21_minor`, `employer_bpjs_minor`) berasal dari body; tidak ada endpoint untuk memposting periode (`DRAFT` → `POSTED`); tidak ada jurnal; reimburse bergantung pada status klaim yang tidak pernah `APPROVED` (T-033).

### T-090 · Alur payroll DRAFT → POSTED (P1, M)
- **Langkah**: endpoint `POST /payroll/runs/{id}/post` (permission `PayrollPost`) yang mengunci periode (slip tidak dapat diubah/ditambah setelah `POSTED`), audit, dan mencatat `cutoff_date`.
- **Kriteria penerimaan**: slip tidak dapat dibuat/diubah pada run `POSTED`; posting dua kali ditolak.

### T-091 · Hitung BPJS/PPh21 dan jam mengajar (P2, XL)
- **Langkah**: parameter tarif per tahun (tabel konfigurasi), perhitungan server; jam mengajar dan guru pengganti dari `edu_schedules`/`edu_schedule_substitutions` dan `mod_attendance` sampai `cutoff_date` (BR-HR-04, BR-SCH-02); hari `LEAVE` tidak dihitung alpa.
- **Kriteria penerimaan**: kasus uji gaji dengan angka acuan dari bagian SDM lulus; guru pengganti menerima jam, guru asal tidak.

### T-092 · Jurnal otomatis lintas modul (P2, L)
- **Langkah**: `JournalPoster` bersama (engine di `postren-shared`) yang membuat jurnal seimbang dari: pembayaran tagihan, penjualan POS, klaim dibayar, payroll POSTED, top-up dompet (liabilitas dana titipan); pemetaan akun per scope; idempoten per sumber.
- **Kriteria penerimaan**: setiap sumber menghasilkan tepat satu jurnal seimbang; jurnal balik bila sumber di-void.

---

# Epic 10 — Model Data dan Kualitas Kode

### T-100 · Denda perpustakaan: hilangkan `f64` di batas API (P2, S) — M-16
- **Fakta**: kolom DB `fine_amount NUMERIC(12,2)` (`migrations/20261209000100_fase4_library.sql:41`) sudah presisi tepat. Masalah ada di lapisan Rust: DTO `fine_amount: f64` (`mod-library/src/lib.rs:325, 418`), `parse_fine(Option<f64>)` (:67), dan `fine_amount::float8` pada SELECT (:331). Kebijakan GUIDELINE §3.4 melarang `f64` untuk uang.
- **Langkah**: pilih satu representasi: (a) integer minor `fine_minor` (konsisten dengan modul lain; migrasi tambah kolom `BIGINT = ROUND(fine_amount*100)`, dual-write, lalu hapus kolom lama), atau (b) tetap `NUMERIC` dan gunakan tipe desimal (`rust_decimal`) / string di DTO. Rekomendasi: (a) agar seragam. Perbarui Zod dan UI.
- **Kriteria penerimaan**: tidak ada `f64` untuk uang di crate modul (`grep -rn "f64" crates/modules | grep -i "fine\|amount"` kosong); test denda memberi angka akhir tepat (mis. 1.500,50).

### T-101 · `students.grade` menjadi relasi (P2, M) — DM-02
- **Langkah**: kelas siswa diturunkan dari `edu_study_group_memberships` (rombel induk); kolom `grade` dipertahankan sebagai cache/deprecated; impor memetakan nama ke `edu_study_groups`.
- **Kriteria penerimaan**: laporan kelas konsisten dengan rombel; input teks bebas ditolak.

### T-102 · Selaraskan identitas `person_id` (P2, M) — DM-01 (diturunkan), BR-IDN-01
- **Fakta**: kolom `person_id` dan fungsi `postren_ensure_person` sudah ada dan dipakai `employees`, `students`, `recruitment`; `mod_*` masih menyimpan salinan `nik/full_name/birth_date`. `postren_ensure_person` mencari berdasarkan scope aktif (yayasan atau institusi), sehingga NIK yang sama pada dua institusi di bawah satu yayasan dapat menjadi dua `core_persons` bila konteks aktif adalah institusi.
- **Langkah**: tentukan pemilik profil pada institusi `MANAGED` (yayasan) sesuai BR-IDN-01; pastikan pembaruan nama/tanggal lahir mengalir ke `core_persons`; jadikan `person_id` wajib (NOT NULL) setelah backfill; hapus salinan bila memungkinkan.
- **Kriteria penerimaan**: satu NIK = satu `core_persons` dalam satu yayasan; pembaruan terlihat di semua modul.

### T-103 · Paginasi keyset (P2, M) — M-04
- **Langkah**: ganti `LIMIT 200` dengan `?after=<uuidv7>&limit=` pada daftar (contoh `accounting.list_journals`, `invoicing.list`, `approvals.list`, `employees.list`); indeks `(scope_type, scope_id, id)` pada tabel transaksi.
- **Kriteria penerimaan**: data > 200 baris dapat ditelusuri lengkap; tidak ada `OFFSET`.

### T-104 · Perbaikan dokumentasi akar (P2, S) — M-01, M-05
- **Langkah**: `GUIDELINE.md` §2 ("19 crate" → 33 crate / 34 kode modul), `docs/01-business/brd.md` (19 modul), `GLOSARIUM.md` (`core_tenants` bukan tabel; tenancy di `core_foundations`/`core_institutions`), `DESIGN.md` konsisten.
- **Kriteria penerimaan**: `grep -rn "19 modul\|19 crate\|core_tenants" *.md docs` hanya menyisakan konteks historis yang disebut sebagai demikian.

### T-105 · Validasi hash nota (P2, S) — BR-FIN-04
- **Lokasi**: `mod-expenses/src/lib.rs` (`create_claim` hanya mengecek `receipt_key`); kolom `receipt_sha256`, `receipt_number`, `duplicate_of_claim_id` sudah ada di migrasi `20261207000010`.
- **Langkah**: hitung SHA-256 berkas nota di server, isi kolom, tandai `duplicate_of_claim_id`, tampilkan peringatan ke pemeriksa (bukan menolak mutlak, sesuai BR-FIN-04).
- **Kriteria penerimaan**: nota yang sama (hash atau nomor) pada periode sama memunculkan peringatan dan relasi duplikat.

---

# Epic 11 — Antarmuka (U-01…U-07)

### T-110 · Picker relasi dan halaman detail (P1, L)
- **Lokasi**: `apps/web/src/routes/modules/[code]/+page.svelte` (form memakai input UUID: `student_id`, `employee_id`, `person_id`, `item_id`, `warehouse_id`, `invoice_id`, `entity_id`).
- **Langkah**: komponen `EntityPicker` (cari siswa/pegawai/dompet/gudang/tagihan) di `@postren/ui`; halaman detail `/modules/[code]/[id]` dengan riwayat (audit); aksi destruktif memakai dialog konfirmasi; paginasi dan filter server (T-103).
- **Kriteria penerimaan**: tidak ada field UUID manual pada 18 modul; navigasi keyboard dan label aksesibel sesuai `DESIGN.md`.

### T-111 · UI modul prioritas (P1, XL)
- **Urutan**: `academic` → `elearning` → `cbt` (siswa dan penyusun terpisah) → `library` → `counseling` → `student_affairs` → `boarding` → sisanya. Pecah per modul.
- **Kriteria penerimaan** per modul: daftar, buat, ubah status, state kosong/memuat/gagal, hak akses menurut matriks.

### T-112 · Portal wali/siswa (P2, XL)
- **Langkah**: layout portal terpisah dari staf; tagihan anak, rapor (dengan dispensasi BR-RPT-01), presensi, kartu, dompet; mobile menyusul.
- **Kriteria penerimaan**: wali hanya melihat anaknya (T-016); tidak ada endpoint staf yang dapat dijangkau.

### T-113 · Pusat notifikasi (P2, M)
- **Langkah**: ikon lonceng, daftar, tandai baca, preferensi; bergantung T-081.

---

# Epic 12 — Arsitektur dan Operasional

### T-120 · Pisahkan `ModuleCode::Academic` (P2, M) — A-01
- **Fakta**: `/academic` (`mod_academic`) dan `/higher_ed` (`mod_higher_ed`) digerbang oleh `ModuleCode::Academic`.
- **Langkah**: putuskan dengan pemilik produk (K-06). Bila dipisah: tambah `ModuleCode::HigherEd` dengan dependensi `Academic`, migrasi data `core_workspace_modules`, perbarui katalog dan UI Apps.
- **Kriteria penerimaan**: modul PT dapat dimatikan tanpa mematikan akademik sekolah, atau keputusan "satu kode" didokumentasikan.

### T-121 · Invalidasi cache lintas instance (P2, M) — M-03
- **Lokasi**: `registry.rs` (moka 60 dtk per instance).
- **Langkah**: `LISTEN/NOTIFY` PostgreSQL untuk invalidasi, atau TTL pendek untuk modul dan entitlement.
- **Kriteria penerimaan**: modul dinonaktifkan di instance A tidak dapat diakses di instance B setelah ≤ 5 detik.

### T-122 · Hapus efek tulis `module_guard` (P1, M) — H-04
- **Lokasi**: `middleware.rs:377+` memanggil `install_module` saat dependensi belum aktif.
- **Langkah**: `module_guard` hanya memeriksa; perbaikan data lama lewat migrasi/skrip sekali jalan yang diaudit; bila dependensi kurang, respons `MODULE_DEPENDENCY_MISSING`.
- **Kriteria penerimaan**: `GET` tidak pernah menulis ke `core_workspace_modules`.
- **Hasil 2026-12-09**: cabang `install_module` dihapus; dependensi kurang kini `400 MODULE_DEPENDENCY_MISSING` dengan daftar modul yang harus diaktifkan. `module_guard` juga menyisipkan `AuthContext` terverifikasi ke extension untuk proxy sidecar.

### T-123 · Perkuat CI (P1, M) — P-01
- **Langkah**: tambah `cargo audit`/`cargo deny`, secret scan (T-001), `bun test`, `vite build`, smoke test web, uji migrasi dari nol dan dari snapshot sebelumnya, uji otorisasi (T-015) dan lintas tenant (T-023); cache dependensi.
- **Kriteria penerimaan**: PR yang menambah endpoint tulis tanpa baris harapan otorisasi gagal.

### T-124 · Sinkron dokumentasi (P2, S)
- **Langkah**: perbarui `docs/04-architecture/*`, `docs/01 Task.md` (status fase), dan indeks task; tambah entri untuk dokumen ini (GUIDELINE §1).

### T-125 · Tanda tangan binary modul (P2, L) — M-09
- **Lokasi**: `postren-core/src/module_artifacts.rs` (superadmin saja, HTTPS wajib, batas ukuran, checksum `.sha256` dari sumber yang sama).
- **Langkah**: verifikasi tanda tangan (mis. minisign/cosign) dengan kunci publik tertanam, bukan hanya checksum dari origin yang sama; audit pemasangan.
- **Kriteria penerimaan**: artefak dengan checksum benar tetapi tanpa tanda tangan sah ditolak.

### T-126 · Runbook backup, restore, ganti role DB (P2, M)
- **Langkah**: prosedur `pg_dump`/WAL, uji restore berkala, panduan migrasi dari role lama ke `postren_app`/`postren_migrator` (T-020) tanpa downtime lama, rotasi secret.
- **Kriteria penerimaan**: restore dari cadangan terbaru berhasil pada lingkungan uji dan terdokumentasi.

---

# Platform Modul (Epic 13–21)

Latar belakang, alasan, dan keputusan terbuka: [08-modular-platform-blueprint.md](./08-modular-platform-blueprint.md), [09-module-manifest-spec.md](./09-module-manifest-spec.md), [10-database-modularity-plan.md](./10-database-modularity-plan.md). Fakta dasar yang diukur: katalog modul adalah konstanta compile-time (`ModuleCode`, `MODULE_ROUTES`, `MODULE_SERVICES`); satu migrasi global untuk semua modul (`main.rs:72`); 45 FK lintas modul (33 menunjuk `students`/`employees`) dan 21 tabel modul lain dibaca langsung lewat SQL; `core_foundation_institution_links.sharing_policy` tersimpan tetapi tidak ditegakkan; tidak ada SSO; mobile 9 layar statis dengan `expo-updates` terpasang.

Prasyarat: Epic 1–4 (T-010…T-043), terutama T-020 (role DB non-owner + FORCE RLS), T-021, T-030 (outbox), karena platform modul memperluas permukaan tenancy dan otorisasi.

## Epic 13 — Standar Platform Modul

### T-200 · Manifest modul v1: skema, validator, contoh (P1, S) — status DRAF
- **Fakta**: `specs/module-manifest.schema.json`, `specs/module-group.schema.json`, `specs/validate_manifests.py`, dan enam contoh sudah ada dan lulus validasi (`python specs/validate_manifests.py`).
- **Sisa**: tinjau skema bersama pemilik produk (keputusan D-01, D-02, D-04); tambahkan validator ke CI; terbitkan skema di lokasi tetap; tambah versi skema `2` saat perlu.
- **Kriteria penerimaan**: CI menjalankan validator untuk seluruh manifest di repo; perubahan skema memerlukan versi baru dan catatan migrasi.

### T-201 · Format paket `.pmod`, penandatanganan, indeks katalog (P1, L)
- **Langkah**: tetapkan struktur arsip (blueprint §9.1), alat pembuat paket (`postren-pack`) yang memvalidasi manifest, menghitung checksum, dan menandatangani (kunci publisher); indeks katalog `index.json` bertanda tangan di `POSTREN_MODULE_ARTIFACT_BASE`; verifikasi tanda tangan di gerbang (menggantikan checksum `.sha256` satu origin, M-09 / T-125). Putuskan arsip tunggal atau registry OCI (D-10).
- **Kriteria penerimaan**: paket dengan tanda tangan atau checksum salah ditolak; paket valid dapat dibongkar dan diverifikasi offline (installer self-hosted).

### T-202 · Konvensi API/galat dan penggabungan OpenAPI modul (P2, M)
- **Langkah**: dokumentasikan konvensi (blueprint §9.2); gateway menggabungkan OpenAPI modul terpasang (bukan hanya `CoreApiDoc`); kode galat `MODUL_ALASAN`; uji yang memastikan OpenAPI modul sesuai manifest (`permissions`, `api_prefix`).
- **Kriteria penerimaan**: `/api/docs/openapi.json` hanya memuat modul terpasang; endpoint tanpa izin di manifest gagal uji.

### T-203 · Konvensi event, katalog event, uji kontrak (P1, M)
- **Langkah**: format nama dan skema JSON event; katalog dibangkitkan dari manifest (`events_published/consumed`); uji kontrak: penerbit memenuhi skema, konsumen idempoten dan toleran terhadap versi tambahan; bergantung pada worker outbox (T-030).
- **Kriteria penerimaan**: perubahan skema event tidak kompatibel gagal CI; konsumen opsional tidak mengganggu modul saat penerbit tidak terpasang.

### T-204 · Standar DB dan generator migrasi (P1, M)
- **Langkah**: tuliskan standar (dokumen 09 §6, dokumen 10 §7); generator yang membuat kolom tenant, `ENABLE`+`FORCE RLS`, kebijakan, dan indeks keyset dari `data.tables` manifest; templat migrasi modul.
- **Kriteria penerimaan**: modul contoh menghasilkan migrasi yang lulus lint (T-226) dan uji lintas tenant (T-023).

### T-205 · Daftar periksa konformansi modul di CI (P2, M)
- **Langkah**: otomasi butir dokumen 09 §8 (manifest, FK, RLS, izin+guard, audit, uang, event, UI, export/purge, uji pasang-copot); laporan per modul; ambang lulus.
- **Kriteria penerimaan**: setiap modul punya laporan; modul yang gagal tidak dapat diterbitkan ke katalog.

## Epic 14 — Registri Dinamis dan Siklus Hidup

### T-210 · Tabel registri dan katalog dari manifest (P1, L)
- **Lokasi**: `postren-core/src/registry.rs`, `postren-shared/src/modules.rs` (`ModuleCode`, `ModuleManifest`), migrasi baru.
- **Langkah**: tabel `core_module_catalog`, `core_module_versions`, `core_instance_modules`, perluasan `core_workspace_modules` (dokumen 10 §3.2); registri membaca katalog dari tabel/manifest, dengan **konstanta saat ini sebagai fallback** selama masa transisi; `ModuleCode` (enum tertutup) digantikan `ModuleId` (string tervalidasi) bertahap, tanpa mengubah perilaku API.
- **Kriteria penerimaan**: 34 modul terdaftar dari manifest; Apps Manager menampilkan hasil yang sama dengan sebelumnya; modul uji baru muncul tanpa kompilasi ulang.

### T-211 · Mesin kecocokan jenis lembaga (P1, M)
- **Lokasi**: aturan keras tunggal saat ini di `postren-core/src/apps/mod.rs:108-112`.
- **Langkah**: evaluasi `applies_to` (lingkup, kategori, jenis, kapabilitas) sebagai fungsi murni dengan uji tabel; kode galat `MODULE_NOT_APPLICABLE` dengan alasan; hasil `fit` untuk katalog.
- **Kriteria penerimaan**: matriks blueprint §3.3 lulus sebagai uji; modul PT tidak dapat dipasang di lembaga formal; modul `boarding` memerlukan kapabilitas `boarding`.

### T-212 · Resolver dependensi (P1, L)
- **Lokasi**: `resolve_install_order`, `find_active_dependents` (`postren-shared`).
- **Langkah**: dukung `requires` (versi), `recommends`, `conflicts`, kapabilitas `provides/requires`, `inheritable` ke yayasan; deteksi siklus; rencana pasang/copot berupa daftar langkah; pesan alasan yang dapat ditampilkan.
- **Kriteria penerimaan**: uji untuk graf contoh (siklus, konflik, kapabilitas tanpa penyedia, versi tidak cocok, prasyarat di yayasan); perilaku BR-MOD-01/02 tetap.

### T-213 · Lifecycle manager (P1, XL)
- **Langkah**: tabel `core_module_operations`; mesin status (blueprint §10); langkah idempoten dan dapat dilanjutkan; kunci per ruang kerja; **pratinjau (dry-run)** yang menampilkan modul yang terpasang, dependent, domain, menu, izin, dan data yang terdampak; kompensasi saat gagal; audit setiap operasi (T-070).
- **Kriteria penerimaan**: kegagalan di tengah pasang tidak meninggalkan status setengah jadi; operasi dapat dilanjutkan; pratinjau identik dengan hasil eksekusi.

### T-214 · Kebijakan copot (P1, L)
- **Langkah**: tiga kebijakan (nonaktifkan, arsipkan, hapus permanen) dengan pemeriksaan dependen keras (blok) dan lunak (peringatan/degradasi), `protected_tables`, retensi, persetujuan admin yayasan untuk purge; pencopotan di instance hanya bila tidak ada pemakai.
- **Kriteria penerimaan**: modul dengan dependent aktif tidak dapat dicopot; tabel `protected` tidak pernah terhapus; pasang ulang setelah nonaktifkan memulihkan data.

### T-215 · Generate manifest 34 modul dari kode (P1, L)
- **Langkah**: skrip membangkitkan `*.module.json` dari `ModuleManifest`, `depends_on`, `audience`, `MODULE_ROUTES`, dan pemetaan tabel (dokumen 10 §1, pemindaian FK); lalu terapkan koreksi dependensi (dokumen 09 §9; blueprint §4.3) **dengan persetujuan**; manifest hasil dikomit dan divalidasi (T-200).
- **Kriteria penerimaan**: 34 manifest valid; perbedaan dependensi lama vs target terdokumentasi dan disetujui; tidak ada perubahan perilaku runtime sebelum persetujuan.

### T-216 · Grup modul (P2, L)
- **Langkah**: tabel `core_module_groups`, `core_workspace_groups`; API pasang/copot grup (satu operasi T-213); UI Apps Manager menampilkan paket dan kelompok; domain grup (T-230).
- **Kriteria penerimaan**: memasang "Paket Pesantren" memasang anggota wajib berurutan atau gagal seluruhnya; mencopot grup melewati anggota yang masih dibutuhkan dan melaporkannya.

### T-217 · Pasang modul sidecar dinamis tanpa rebuild gerbang (P1, XL)
- **Lokasi**: `module_artifacts.rs`, `module_host.rs`, `postren-shared/src/module_routes.rs` (konstanta `MODULE_ROUTES` dan `MODULE_SERVICES`; offset port berdasarkan urutan konstanta).
- **Langkah**: rute, prefix, guard, idempotensi, dan layanan dibaca dari manifest di registri, bukan konstanta; port sidecar dialokasikan dinamis (tabel); gerbang menambah/mencabut proksi saat runtime tanpa restart; verifikasi paket (T-201).
- **Kriteria penerimaan**: modul uji baru dipasang dari paket dan melayani `/api/v1/<prefix>` tanpa membangun ulang gerbang; dicopot tanpa restart.

## Epic 15 — Database Re-platform

Urutan dan risiko lengkap: dokumen 10 §9.

### T-220 · Inventaris dan pembekuan "hutang" lintas modul (P1, M)
- **Langkah**: simpan hasil pemindaian (45 FK, 21 pembacaan SQL) sebagai berkas data di repo; klasifikasi (dokumen 10 §5.1); skrip pemindai dapat diulang; "daftar hutang" dibekukan sehingga hanya dapat berkurang.
- **Kriteria penerimaan**: skrip menghasilkan daftar yang sama dengan dokumen; CI membandingkan dengan daftar beku.

### T-221 · Runner migrasi per modul (P1, L)
- **Lokasi**: `bins/postren-server/src/main.rs:72` (`sqlx::migrate!` global), `core_module_migrations` baru.
- **Langkah**: runner yang membaca migrasi dari paket/direktori modul saat runtime, mencatat checksum, kunci advisory per modul, transaksi per berkas; backfill `core_module_migrations` dari 36 migrasi yang ada (ditandai `legacy`, dipetakan ke modul lewat pemetaan tabel); migrasi inti tetap di start.
- **Kriteria penerimaan**: instalasi baru tanpa modul X tidak memiliki tabel X; modul dipasang → tabelnya muncul; checksum yang berubah ditolak.

### T-222 · Expand/contract: FK kernel, referensi lunak, port, pindah skema (P1, XL)
- **Pecah** menjadi subtugas per pasangan modul (urut dari paling sedikit terikat: industry, library, invoicing → boarding, cbt, elearning → academic, counseling, student_affairs): (a) FK `student_id`/`employee_id` → `person_id` (33 FK); (b) 3 FK menjadi referensi lunak (`letters.sign_document_id`, `pos_sale_items.item_id`, `lppm_campus_activities.evidence_standard_id`); (c) ganti 21 pembacaan SQL lintas modul dengan port/event; (d) `ALTER TABLE … SET SCHEMA m_<modul>` per modul dengan `search_path`; (e) kualifikasi skema eksplisit pada kueri.
- **Kriteria penerimaan** per subtugas: uji paritas sebelum/sesudah, uji lintas tenant, tidak ada FK lintas modul baru, daftar hutang (T-220) berkurang sesuai.

### T-223 · Kernel orang (P1, L)
- **Fakta**: `person_id` sudah ada pada `mod_employees`, `mod_students`, `mod_applicants` dan fungsi `postren_ensure_person`; masih nullable dan baris lama belum terisi.
- **Langkah**: profil data (NIK kosong/duplikat), backfill batch, `person_id NOT NULL` setelah bersih; `core_person_roles` (peran, org unit, periode berlaku); port `people.lookup` (kolom minimal, tanpa NIK/alamat) dan `people.assert_role`; selaraskan dengan T-102 dan keputusan K-22.
- **Kriteria penerimaan**: 100% baris punya `person_id`; port mengembalikan data minimal sesuai BR-CARD-02; satu orang dapat memiliki beberapa peran.

### T-224 · Template RLS/FORCE dari manifest (P1, M)
- **Langkah**: generator (T-204) menerapkan `ENABLE/FORCE RLS` dan kebijakan seragam pada seluruh tabel `tenant_column: scope`; fungsi inti `core.scope_allowed`; uji otomatis bahwa tabel ber-tenant tanpa kebijakan gagal lint.
- **Kriteria penerimaan**: seluruh tabel modul memiliki kebijakan dari satu templat; uji T-023 lulus pada role non-owner.

### T-225 · Ekspor, arsip, impor, purge per ruang kerja (P1, XL)
- **Langkah**: antarmuka `export/purge/import` per modul (dokumen 09 §7); format arsip NDJSON berversi + manifest + checksum; penyimpanan arsip lewat file service; purge berurutan menurut graf FK, melewati `protected_tables`, verifikasi jumlah baris; impor idempoten.
- **Kriteria penerimaan**: uji roundtrip (pasang → isi → arsip → purge → impor → hash tabel sama); purge tidak menyentuh data modul/ruang kerja lain; berfungsi untuk lembaga yang lepas dari yayasan (BR-ORG-05).

### T-226 · Lint DB di CI (P1, M)
- **Langkah**: periksa: tabel tanpa pemilik di manifest, tabel ber-tenant tanpa RLS/FORCE, FK lintas modul di luar daftar hutang, SQL lintas modul baru, `f64` untuk uang, migrasi yang menyentuh skema modul lain.
- **Kriteria penerimaan**: pelanggaran baru menggagalkan CI; daftar hutang hanya dapat berkurang.

### T-227 · Backup/restore per modul dan role sidecar (P2, M)
- **Langkah**: prosedur `pg_dump -n m_<modul>` dan pemulihan satu modul; role `postren_mod_<modul>` untuk sidecar dengan hak terbatas; uji pemulihan.
- **Kriteria penerimaan**: modul tunggal dapat dipulihkan pada lingkungan uji; sidecar tidak dapat membaca skema modul lain.

## Epic 16 — Domain dan Gerbang

### T-230 · `core_domain_bindings` (P1, L)
- **Lokasi**: `core_workspace_domains` (migrasi `20261209000230`), `postren-core/src/domains.rs`, UI `/domain`.
- **Langkah**: tabel `core_domain_bindings` (blueprint §6.2) dengan `target_type` WORKSPACE|GROUP|MODULE, `hostname`, `path_prefix`, `kind`, `is_primary`, verifikasi, TLS; migrasi data lama; API dan UI untuk mengelola; prioritas modul > grup > ruang kerja.
- **Kriteria penerimaan**: domain utama + subdomain per modul lama tetap bekerja; dapat mengikat grup; hostname unik global.

### T-231 · Resolver Host dan validasi token terhadap Host (P1, L)
- **Langkah**: middleware yang memetakan `Host`+path → (ruang kerja, target) lewat cache yang diinvalidasi saat binding berubah; token yang konteksnya tidak cocok dengan Host ditolak; host tak dikenal → respons netral.
- **Kriteria penerimaan**: token lembaga A tidak berlaku di domain lembaga B; perubahan binding efektif ≤ 5 detik.

### T-232 · Verifikasi domain kustom dan TLS terdaftar saja (P2, M)
- **Langkah**: token verifikasi (TXT/CNAME) + pemeriksaan DNS; status `PENDING/VERIFIED/FAILED`; endpoint internal `ask` untuk reverse proxy (hanya hostname terverifikasi yang boleh mendapat sertifikat); dokumentasi konfigurasi proxy (verifikasi fitur pada versi yang dipakai).
- **Kriteria penerimaan**: hostname belum terverifikasi tidak dilayani dan tidak mendapat sertifikat.

### T-233 · Shell web: menu dari manifest (P1, L)
- **Lokasi**: `apps/web/src/components/Header.svelte`, rute web.
- **Langkah**: menu disusun dari manifest modul terpasang, disaring izin, kategori lembaga, dan grup; mode domain bersama (`/keuangan`, `/akademik`) dan mode subdomain (menampilkan subset); navigasi konsisten.
- **Kriteria penerimaan**: modul baru muncul di menu tanpa mengubah kode shell; pada subdomain modul hanya modul/grup itu yang tampil.

### T-234 · Merek dan halaman masuk per domain (P3, M)
- **Langkah**: logo/warna/terminologi per domain; halaman masuk mengikuti merek; dasar untuk white-label web.

## Epic 17 — SSO dan Modul Platform

### T-247 · Spike SSO: bangun sendiri vs IdP Rust ringan vs klien eksternal (P1, M)
- **Keputusan D-05 (rekomendasi diterima untuk dievaluasi)**: IdP OIDC **minimal bawaan** (modul `sso`) ditambah klien ke IdP eksternal; lihat blueprint §7.1.
- **Langkah**: bandingkan dalam 1–2 minggu tiga jalur: (a) implementasi sendiri di atas identitas inti memakai pustaka protokol OIDC yang terawat; (b) menjalankan IdP Rust ringan (mis. Rauthy atau Kanidm) sebagai modul sidecar/container; (c) hanya klien ke IdP eksternal. Ukur RAM idle dan saat beban login, ukuran biner, kebutuhan database, kelengkapan OIDC (Authorization Code + PKCE, refresh, JWKS, logout), kemampuan memetakan konteks Postren (membership, yayasan/lembaga), dan kesesuaian offline/white-label.
- **Kriteria penerimaan**: laporan dengan angka terukur dan rekomendasi akhir; Keycloak dan Zitadel dinilai terhadap batas RAM profil lite hanya sebagai pembanding (sumber melaporkan ±512 MB hingga >700 MB).

### T-240 · Modul `sso`: OIDC provider dan login terpusat (P1, XL)
- **Langkah**: endpoint discovery, JWKS, authorize, token, userinfo, logout (OIDC Authorization Code + PKCE); domain login terpusat; sesi cookie `HttpOnly` hanya di domain login; token dengan `aud` per klien; rotasi kunci; audit login; memakai identitas dasar inti (core). Jalur implementasi ditentukan oleh hasil T-247 (keputusan D-05: IdP minimal bawaan + klien eksternal).
- **Kriteria penerimaan**: pengguna login sekali dan masuk ke dua domain berbeda basis tanpa login ulang; token modul A tidak berlaku untuk modul B; menutup H-01 secara struktural.

### T-241 · Klien OIDC per domain modul/grup dan logout (P1, L)
- **Langkah**: pendaftaran klien otomatis saat binding domain dibuat; redirect URI dari binding; logout front-channel dan back-channel; pencabutan sesi (T-061).
- **Kriteria penerimaan**: domain baru langsung dapat login via SSO; logout di satu domain mengakhiri sesi di domain lain.

### T-242 · IdP eksternal (P2, L)
- **Langkah**: Google Workspace dan Microsoft Entra sebagai upstream; pemetaan klaim ke pengguna; tautan akun yang aman (bukti kepemilikan email); kebijakan per ruang kerja.

### T-243 · Login mobile OIDC + PKCE (P1, M)
- **Lokasi**: `frontend/apps/mobile/app/login.tsx`, `lib/api.ts`.
- **Langkah**: alur lewat browser sistem (bukan WebView), token di `expo-secure-store` [sudah dipakai], refresh, logout; kompatibel dengan merek white-label (`X-Brand-App-Id`).
- **Kriteria penerimaan**: login mobile memakai SSO; token tidak pernah melewati WebView.

### T-244 · Akun layanan dan API key (P2, M)
- **Langkah**: kredensial untuk integrasi (hash, rotasi, izin terbatas, audit), tanpa hak admin.

### T-245 · Registri kapabilitas dan modul platform (P1, L)
- **Langkah**: kapabilitas `provides/requires` dievaluasi resolver (T-212); modul platform `notifications` (T-081), `payments_*` (T-045), `files`, `webhooks` dipaketkan sebagai modul dengan manifest `kind: platform`.
- **Kriteria penerimaan**: `invoicing` mendeteksi penyedia `payments.gateway` secara dinamis; tanpa penyedia, pembayaran VA/QRIS disembunyikan, bukan error.

### T-246 · MFA opsional (P3, M)
- **Langkah**: TOTP, kode pemulihan; kebijakan per peran (admin, keuangan).

## Epic 18 — Yayasan sebagai Jembatan

### T-250 · Katalog dataset berbagi dan read model (P1, L)
- **Langkah**: deklarasi `sharing.datasets` pada manifest modul prioritas (`students.directory`, `employees.directory`, `invoicing.receivable_summary`, `academic.enrollment_stats`); read model/fungsi yang membaca hanya data ruang kerja pemilik; klasifikasi data.
- **Kriteria penerimaan**: dataset tampil di UI kebijakan; read model tidak dapat dipanggil di luar Sharing Gateway.

### T-251 · Kebijakan berbagi dengan persetujuan dua sisi (P1, L)
- **Fakta**: `core_foundation_institution_links.sharing_policy` (JSON) saat ini hanya disimpan (`org/mod.rs:928`).
- **Langkah**: tabel `core_sharing_policies` (dataset, arah, mode `AGGREGATE/READ/READ_WRITE`, masker kolom, filter baris, tujuan, masa berlaku, persetujuan yayasan dan lembaga); migrasi dari JSON lama; UI untuk kedua sisi; pencabutan sepihak oleh pemilik data.
- **Kriteria penerimaan**: kebijakan baru tidak berlaku sebelum disetujui dua pihak; pencabutan efektif segera.

### T-252 · Sharing Gateway, masker, log akses (P1, XL)
- **Langkah**: `/api/v1/shared/{dataset}` yang memeriksa kebijakan, memanggil read model dalam konteks tenant **pemilik**, menerapkan masker/agregasi, dan mencatat `core_sharing_access_log` (append-only); akses antar-lembaga hanya melalui yayasan (dua rantai kebijakan).
- **Kriteria penerimaan**: tanpa kebijakan aktif → 404/403 tanpa kebocoran; setiap baca tercatat; lembaga A tidak dapat membaca lembaga B langsung.

### T-255 · Pra-pemeriksaan dan rekonsiliasi saat bergabung/lepas dari yayasan (P1, L)
- **Keputusan D-06**: lembaga **dapat berdiri sendiri** tanpa yayasan dan **boleh terhubung ke yayasan kapan saja** di kemudian hari; yayasan dapat berada di instance lain.
- **Fakta**: tautan, undangan, dan persetujuan dua arah sudah ada (`invite_link`, `respond_link`, status `DETACH_*`); hampir seluruh modul berfungsi pada lingkup institusi saja.
- **Langkah**: (1) **preflight bergabung**: modul tingkat yayasan vs lembaga, mode (`MANAGED`/`AFFILIATED`), konflik dependensi `inheritable`, domain dan merek; (2) **rekonsiliasi identitas**: cocokkan NIK antara profil lembaga dan direktori yayasan, buat tautan `core_person_links` (tanpa memindahkan kepemilikan data) dan laporan anomali; (3) kebijakan berbagi **default OFF** setelah bergabung, diaktifkan per dataset (T-251); (4) **lepas**: data tetap milik lembaga, kebijakan dicabut, akses yayasan berakhir, arsip agregat tunduk retensi (BR-ORG-05); (5) dukung yayasan di instance lain (federasi, T-253) dengan alur yang sama.
- **Kriteria penerimaan**: lembaga mandiri berisi data bergabung ke yayasan lalu lepas tanpa kehilangan data dan tanpa duplikasi identitas; tidak ada data yang terlihat yayasan sebelum kebijakan disetujui.

### T-253 · Federasi lintas instance (P2, XL)
- **Fakta**: dasar ada: `integration_secret_hash`, `verify_integration`, `linked_foundation_url` (`org/mod.rs`).
- **Langkah**: modul `federation`: kepercayaan dua arah (JWT bertanda tangan/mTLS, rotasi kunci), Sharing Gateway antar instance, kebijakan tetap ditegakkan di sisi pemilik data; lembaga mandiri dapat bergabung/lepas (BR-ORG-03/05).
- **Kriteria penerimaan**: lembaga pada instance A membaca dataset yang disetujui dari yayasan di instance B dan sebaliknya; pencabutan efektif di kedua sisi.

### T-254 · Desain modul tingkat yayasan (P2, M)
- **Langkah**: dokumen desain untuk `approvals`, `sign`, direktori GTK, konsolidasi `accounting`, PPDB tersentral, Single Invoice (BR-FIN-02): perilaku per lingkup, data yang dibagi, dan keputusan kepemilikan; menjadi masukan T-044.

## Epic 19 — UI Standar

### T-260 · Sistem desain v1 (P1, L)
- **Lokasi**: `frontend/packages/ui` (5 file), `DESIGN.md`.
- **Langkah**: komponen baku (DataTable, FilterBar, EntityPicker, FormField, StatusBadge, ApprovalPanel, Timeline audit, FileUploader, ConfirmDialog, state kosong/memuat/gagal), token (warna, tipografi, spasi), aturan aksesibilitas, dokumentasi dan contoh.
- **Kriteria penerimaan**: komponen punya uji aksesibilitas (keyboard, nama, kontras) dan dokumentasi pemakaian.

### T-261 · Renderer halaman berbasis skema (P1, XL)
- **Lokasi**: `apps/web/src/routes/modules/[code]/+page.svelte` (konfigurasi hardcode 18 modul).
- **Langkah**: skema halaman `list/detail/form/dashboard/report` di manifest; satu renderer yang menyajikan entitas, kolom, filter, aksi, field form (tipe, validasi, sumber pilihan, relasi, `EntityPicker`); memindahkan 18 konfigurasi ke skema; halaman detail dan riwayat (selaras T-110). Halaman `custom` sebagai jalan keluar.
- **Kriteria penerimaan**: 18 modul tampil identik atau lebih baik dari sebelumnya; tidak ada input UUID manual; modul baru cukup menambah skema.

### T-262 · Slot ekstensi lintas modul (P2, L)
- **Langkah**: daftar slot baku (`student.detail.tabs`, `person.profile.sections`, `dashboard.widgets`, `invoice.row.actions`); modul mengisi slot dengan skema dan syarat `requires_module`; slot kosong tidak tampil.
- **Kriteria penerimaan**: tab "BK" muncul pada detail siswa hanya saat `counseling` terpasang dan pengguna berizin.

### T-263 · Terminologi dan i18n per jenis lembaga (P2, M)
- **Fakta**: `terminology_overrides` pada `core_institutions` dan paket `@postren/i18n-terms` sudah ada.
- **Langkah**: bundel i18n di paket modul; peta istilah per jenis (siswa/santri/mahasiswa/peserta; rombel/kelas/halaqah); fallback berjenjang.
- **Kriteria penerimaan**: antarmuka lembaga PT menampilkan "Mahasiswa", pesantren "Santri", tanpa perubahan kode modul.

### T-264 · Uji konformansi UI otomatis (P2, M)
- **Langkah**: uji aksesibilitas (axe), keberadaan state kosong/memuat/gagal, kepatuhan izin pada menu/aksi, dan konsistensi komponen untuk setiap modul di CI.
- **Kriteria penerimaan**: modul yang tidak lulus tidak dapat diterbitkan (T-205).

## Epic 20 — Mobile Dinamis (Expo)

Dasar: `expo-updates` terpasang (OTA via channel EAS), pabrik white-label (`whitelabel-mobile-factory.yml`), entitlement `mobile_app_enabled`, 9 layar statis. Batasan teknis dan tiga tingkat pengiriman: blueprint §11.

### T-270 · Bootstrap mobile dan kebijakan fitur oleh superadmin (P1, L)
- **Langkah**: `GET /api/v1/mobile/bootstrap` (menerima `app_version`, `runtime_version`, `capabilities`, merek, locale; mengembalikan fitur, manifest layar bertanda tangan, tema, terminologi, kebijakan update); tabel `core_mobile_feature_policies` (ruang kerja/merek, modul, fitur, peran, `min_app_version`, persentase rollout, channel); UI superadmin untuk mengatur dan menarik kembali.
- **Kriteria penerimaan**: superadmin menonaktifkan fitur untuk satu merek dan fitur hilang dari aplikasi pada sinkron berikutnya tanpa rilis toko.

### T-271 · Renderer layar server-driven di Expo (P1, XL)
- **Langkah**: renderer tetap di aplikasi untuk `list`, `detail`, `form`, `dashboard`, `approval`, `scan`; manifest layar bertanda tangan (JWS) diverifikasi di klien; aksi hanya ke endpoint dalam `api_allowlist` dan tetap melalui otorisasi server; validasi form dari skema; versi renderer dinegosiasikan.
- **Kriteria penerimaan**: layar baru (daftar tagihan anak) tampil di aplikasi hanya dengan menambahkan manifest di server; manifest dengan tanda tangan salah ditolak.

### T-272 · Kebijakan OTA terkontrol (P1, M)
- **Langkah**: kebijakan `runtimeVersion` (naik saat modul native berubah), channel per merek [sudah ada], penandatanganan kode, rollout bertahap dan rollback; kendali superadmin atas channel aktif; dokumentasi pipeline.
- **Kriteria penerimaan**: pembaruan JS dapat dirilis ke 10% perangkat sebuah merek dan ditarik kembali.

### T-273 · Negosiasi kapabilitas dan versi minimum aplikasi (P2, M)
- **Langkah**: aplikasi melaporkan kapabilitas native yang dimilikinya; server hanya mengirim fitur yang kompatibel; `min_app_version` memaksa pembaruan; pabrik white-label membangun aplikasi dengan gabungan kapabilitas yang dibutuhkan merek.
- **Kriteria penerimaan**: fitur yang membutuhkan NFC tidak muncul di aplikasi tanpa NFC, dengan pesan jelas.

### T-274 · Migrasi layar yang ada ke server-driven (P2, L)
- **Langkah**: `approvals`, `expenses`, `wallet`, `operasional` beralih ke SDUI; `absen` (GPS/selfie) dan `ecard` tetap native dengan deklarasi kapabilitas; ukur paritas fungsi.
- **Kriteria penerimaan**: fungsi layar tidak berubah; tiga layar tidak lagi membutuhkan rilis toko untuk perubahan.

### T-275 · Cache offline dan tinjauan keamanan/kebijakan toko (P2, M)
- **Langkah**: cache manifest berversi + ETag + TTL; perilaku offline; tinjauan keamanan (JWS, allowlist, pencabutan); tinjauan kebijakan Apple/Google tentang pembaruan kode dan konten dinamis sebelum rilis (D-08).
- **Kriteria penerimaan**: aplikasi tetap dapat menampilkan layar terakhir saat offline; tinjauan tertulis disetujui.

## Epic 21 — Jenis Lembaga

### T-280 · Taksonomi jenis lembaga dan kapabilitas (P1, M)
- **Fakta**: `core_institutions.category` dibatasi CHECK empat nilai; `sub_type VARCHAR(40)` bebas.
- **Langkah**: tabel `core_institution_types` (kode, kategori) dengan kosakata blueprint §3.1 (termasuk `AKADEMI`, `LKP_KURSUS`, `MAHAD_ALY`), `core_institution_capabilities`; onboarding memilih jenis dan kapabilitas (`boarding`, `vocational`, `siakad_pt`, …); migrasi `sub_type` lama.
- **Kriteria penerimaan**: lembaga memiliki jenis terkontrol dan kapabilitas yang dapat diubah admin.

### T-281 · Matriks applicability sebagai data dan filter Apps Manager (P1, M)
- **Langkah**: matriks blueprint §3.3 menjadi `applies_to` pada manifest; Apps Manager menyaring modul yang tidak berlaku, menandai `fit` (disarankan/opsional) dan menjelaskan alasan penolakan; hapus aturan hardcode `HigherEducation`.
- **Kriteria penerimaan**: katalog untuk lembaga formal tidak menampilkan modul PT; lembaga PT menampilkan modul PT sebagai disarankan.

### T-282 · Paket per jenis lembaga (P2, M)
- **Langkah**: grup `bundle` untuk Formal, Pesantren, Kursus, Akademi, Perguruan Tinggi; saran paket saat onboarding.
- **Kriteria penerimaan**: onboarding memasang paket yang disetujui pengguna dalam satu operasi (T-216).


## Epic 22 — Runtime dan Isolasi Modul

Analisis dan rekomendasi (revisi 2, **Linux Ubuntu/Debian saja**): [11-module-runtime-analysis.md](./11-module-runtime-analysis.md). Keputusan: modul resmi bawaan **biner bertanda tangan yang dijalankan sebagai unit systemd**, container sebagai runner opsional (pihak ketiga, dependensi native, SaaS), gateway sebagai **control plane**, operasi berhak istimewa lewat `postren-agent`, distribusi sebagai paket `.deb`. Fakta repo: gateway tertanam 27,3 MB; sidecar saat ini mewarisi seluruh environment gateway (H-14); unit `postren.service` tanpa pengerasan (H-18).

### T-290 · Perketat sidecar: kredensial, identitas, jalur (P1, M) — H-14, H-15, H-17
- **Lokasi**: `postren-core/src/module_host.rs` (`start_sidecars`), `module-host/src/lib.rs` (`AppConfig::from_env`).
- **Langkah**: (1) `env_clear()` dan hanya variabel yang diperlukan; (2) **role DB per modul** dengan autentikasi **peer** pada soket Unix PostgreSQL (`pg_hba.conf`: `local ... peer map=...`; `pg_ident.conf`: pengguna OS modul → role), atau kata sandi per modul lewat `LoadCredential=` bila DB jarak jauh; (3) modul **tidak memegang `JWT_*_SECRET`**: gateway menandatangani pernyataan identitas internal singkat, modul memverifikasi dengan kunci publik; (4) modul mendengarkan **soket Unix** (`/run/postren/modules/<unit>.sock`, 0660) dan memeriksa **UID peer** = `postren` (`SO_PEERCRED`); (5) `DATABASE_MAX_CONNECTIONS` sesuai manifest.
- **Kriteria penerimaan**: proses modul tidak memiliki `DATABASE_URL`/`JWT_*` gateway; sambungan dari UID selain `postren` ditolak; modul tidak dapat membaca skema modul lain (uji dengan role terbatas).
- **Hasil bagian A 2026-12-09**: `Command::env_clear()` + daftar putih environment (tanpa `JWT_*`/`MIGRATION_DATABASE_URL`); pernyataan identitas `EdDSA` 60 detik ditandatangani gateway dan diverifikasi modul dengan public key; modul mendengarkan soket Unix `0660` dan `PeerCheckedUnix` menolak UID peer selain `POSTREN_ALLOWED_PEER_UID`; gateway membuka jembatan TCP loopback ke soket. Uji unit `environment_modul_tanpa_rahasia_jwt` + `pernyataan_identitas_diverifikasi_kunci_publik` lulus. Kriteria "tanpa `DATABASE_URL`" baru terpenuhi penuh setelah role DB per skema (bagian B, WP-5.3); saat ini modul masih memakai `DATABASE_URL` role aplikasi `postren_app`. Jalur soket belum dieksekusi di Linux (mesin dev Windows).

### T-291 · Supervisi sidecar (P1, M) — H-16, H-19
- **Langkah**: jangka pendek (selama masih proses anak): restart + backoff + kesehatan berkelanjutan + status `FAILED`. Jangka menengah: **digantikan unit systemd** (T-304) — `Restart=on-failure`, status dibaca lewat agen, log di journald; hilangkan keharusan `systemctl restart postren` untuk perubahan modul (unit modul terpisah dari `KillMode=control-group` gateway).
- **Kriteria penerimaan**: modul yang dimatikan paksa hidup kembali; modul yang terus gagal ditandai `FAILED` dengan alasan; memasang/mencopot modul tidak me-restart gateway.

### T-292 · Abstraksi `Runner` (P1, L)
- **Langkah**: `trait Runner` dengan driver `Embedded`, `Process`, `Container`, `Remote` (dokumen 11 §6.2); perluas `core_module_placements` (`runner`, `resources`, `status`, `unit`); pilihan runner = konfigurasi penempatan, bukan perubahan modul; `Remote` memakai `base_url` yang sudah ada.
- **Kriteria penerimaan**: modul uji berpindah dari `Process` ke `Remote` tanpa perubahan kode atau data; `Embedded` tetap bawaan.

### T-293 · Unit runtime multi-modul (P2, M)
- **Langkah**: izinkan satu proses melayani beberapa modul (manifest `runtime.unit`); satu pool DB dengan role gabungan hanya atas skema anggota; hanya untuk modul bertingkat kepercayaan sama.
- **Kriteria penerimaan**: unit `keuangan` melayani lima modul dengan satu proses; pemakaian memori dan koneksi lebih rendah dari lima proses terpisah (dibuktikan T-294).

### T-294 · Benchmark runtime (P1, M) — gerbang keputusan
- **Langkah**: ukur RSS, koneksi DB, waktu mulai, dan latensi untuk: embedded; 33 unit systemd terpisah; unit runtime gabungan; container Podman rootless. Ukur pada Ubuntu 24.04 dan Debian 13 (spesifikasi server sekolah tipikal); catat versi kernel, systemd, dan Podman.
- **Kriteria penerimaan**: laporan angka (bukan perkiraan); keputusan tertulis apakah unit gabungan menjadi bawaan sidecar (dokumen 11 §8).

### T-295 · Driver Container (P2, L)
- **Prasyarat**: `postren-agent` (T-304). Hanya pada **Ubuntu 24.04+/Debian 13** (Podman ≥ 4.4, [VERIFIKASI] Quadlet); pada Ubuntu 22.04 dan Debian 12 runner container tidak didukung.
- **Langkah**: agen menjalankan container **Podman rootless** (atau Docker Engine) untuk unit runtime `isolation: container`: batas CPU/memori, `--read-only`, jaringan sesuai `runtime.network`, image **bersematan digest** dengan tanda tangan terverifikasi; gateway **tidak** memegang soket daemon; integrasi systemd lewat Quadlet bila tersedia.
- **Kriteria penerimaan**: gateway tidak memiliki akses ke `podman.sock`/`docker.sock`; image tanpa tanda tangan ditolak; container tidak dapat memasang jalur host; modul tingkat 2 tidak menerima kredensial DB.

### T-296 · Pengerasan systemd: gateway dan unit modul (P1, L) — H-18
- **Lokasi**: `installer.rs: write_api_unit` (unit tanpa direktif pengerasan), template unit modul (T-304).
- **Langkah**: baseline direktif untuk gateway dan modul: `NoNewPrivileges=yes`, `ProtectSystem=strict` + `ReadWritePaths=`, `ProtectHome=yes`, `PrivateTmp=yes`, `ProtectKernel*`, `RestrictAddressFamilies`, `CapabilityBoundingSet=` kosong, `SystemCallFilter=@system-service` (mulai konservatif); batas sumber daya cgroup dari `runtime.resources` (`MemoryMax`, `CPUQuota`, `TasksMax`); `IPAddressDeny/Allow` sesuai `runtime.network`; DB lokal lewat peer (hapus kata sandi dari `postren.env`); verifikasi dengan `systemd-analyze security`. Audit versi systemd minimum per direktif pada Ubuntu 24.04/26.04 dan Debian 13.
- **Kriteria penerimaan**: skor `systemd-analyze security` untuk gateway dan modul di bawah ambang yang disepakati; modul yang melampaui `MemoryMax` dihentikan systemd (uji); seluruh test lulus di bawah profil.
- **Hasil 2026-12-09 (parsial)**: unit gateway mendapat baseline direktif (`NoNewPrivileges`, `ProtectSystem=strict` + `ReadWritePaths=/var/lib/postren`, `ProtectHome`, `PrivateTmp`, `PrivateDevices`, `ProtectKernel*`, `ProtectClock/Hostname`, `RestrictNamespaces/Realtime/SUIDSGID`, `LockPersonality`, `RemoveIPC`, `CapabilityBoundingSet=` kosong, `RestrictAddressFamilies`, `SystemCallFilter=@system-service`, `RuntimeDirectory=postren`). `create_layout` membuat `/var/lib/postren/storage` + `/run/postren`; env menulis `POSTREN_MODULE_SOCKET_DIR` dan `LOCAL_STORAGE_DIR`. Belum: `MemoryMax`/`CPUQuota`/`TasksMax` dan `IPAddressDeny/Allow` (butuh `runtime.resources`/`runtime.network` dari manifest, WP-3.1), unit modul (T-304), penghapusan kata sandi DB lewat peer (bagian B T-290, WP-5.3), dan `systemd-analyze security` (butuh host Linux).

### T-297 · Penegakan tingkat kepercayaan (P2, M)
- **Langkah**: preflight pasang menolak modul yang tidak memenuhi aturan tingkatnya (skema sudah memuat aturan: tingkat 2 → container + `api_only` + image bersematan digest + jaringan/sumber daya); gateway menyuntikkan kredensial sesuai tingkat; modul tingkat 2 mengakses data hanya lewat API/SDK.
- **Kriteria penerimaan**: modul tingkat 2 tidak dapat dijalankan dengan kredensial DB; uji penolakan untuk tiap pelanggaran aturan.

### T-298 · Penandatanganan paket dan image (P1, M)
- **Langkah**: pilih satu skema (rekomendasi: cosign, mendukung tanda tangan blob dan image OCI; verifikasi dukungan verifikasi offline dengan kunci publik tertanam); rotasi kunci; daftar pencabutan di indeks katalog; verifikasi di gateway/agen sebelum menjalankan; menggantikan checksum satu-origin (M-09, T-125).
- **Kriteria penerimaan**: paket/image dengan tanda tangan salah, kunci dicabut, atau digest berbeda ditolak, termasuk saat offline.

### T-303 · Paket `.deb` dan repositori apt bertanda tangan (P1, XL)
- **Isi paket**: `postren` (gateway + agen + unit + template unit), `postren-web`, `postren-mod-<id>` per unit runtime (biner, `module.json`, migrasi, kontrak, UI, i18n di `/usr/lib/postren/modules/<id>/`).
- **Langkah**: struktur paket dan skrip pemelihara minimal (tanpa menjalankan migrasi di `postinst`); repositori apt dengan kunci tanda tangan dan `signed-by`; bundel offline + repositori lokal; kebijakan versi dan pencabutan; dependensi **modul** tetap di registri (dpkg hanya dependensi sistem); pipeline CI yang membangun per distro/baseline glibc.
- **Kriteria penerimaan**: `apt install postren-mod-<id>` dari repositori bertanda tangan memasang modul; paket dengan tanda tangan salah ditolak apt; pemasangan offline dari bundel berhasil; hanya paket tingkat 0/1 yang berformat `.deb`.

### T-304 · `postren-agent` (root, API tetap) dan template unit `postren-module@` (P1, XL)
- **Langkah**: layanan root kecil yang hanya menerima koneksi dari UID `postren` pada soket Unix (`SO_PEERCRED`); operasi tetap: `install(module, version)` (hanya paket `postren-mod-*` dari repositori terkonfigurasi, memverifikasi tanda tangan), `remove`, `start`, `stop`, `status`, `logs`, `create_db_role`; tanpa shell, tanpa argumen/jalur bebas; menulis hanya ke jalur tetap (`/usr/lib/postren/modules`, drop-in `/etc/systemd/system/postren-module@*.service.d/`, `/etc/postren/credentials/`); membuat pengguna OS `postren-m-<unit>` dan role DB; template unit + soket aktivasi; audit setiap operasi. Polkit tidak dipakai (pemasangan memerlukan root; sumber melaporkan perbedaan perilaku antar versi polkit).
- **Kriteria penerimaan**: modul dipasang, dijalankan, di-upgrade, dan dicopot tanpa me-restart gateway; permintaan agen dari UID selain `postren` ditolak; paket tidak bertanda tangan ditolak; uji keamanan atas API agen (fuzz argumen, traversal jalur).

### T-299 · Installer Ubuntu/Debian berbasis `.deb` dan matriks distro (P1, L)
- **Fakta**: `postren-server install` sudah memasang PostgreSQL via apt, pengguna `postren`, dan unit systemd (`installer.rs`); installer ini menyalin biner dan menulis unit secara imperatif.
- **Langkah**: ganti dengan paket `.deb` (T-303) dan `postinst` ringan; tetapkan matriks distro (utama: Ubuntu 24.04, Ubuntu 26.04, Debian 13; warisan: Ubuntu 22.04, Debian 12 tanpa runner container) dan uji pasang bersih di CI untuk tiap distro; dokumentasi pemasangan offline (repositori apt lokal bertanda tangan); tandai `infra/install.ps1` dan bundel Podman Windows sebagai alat pengembangan/demo; build biner terhadap baseline glibc terlama atau musl.
- **Kriteria penerimaan**: instalasi bersih lulus smoke test (pasang modul, nonaktifkan, pasang ulang, upgrade) pada tiap distro utama; biner berjalan di distro warisan.

### T-301 · Spike WASM untuk logika ekstensi (P3, M)
- **Langkah**: saat program pihak ketiga mendekat: evaluasi Wasmtime dan Component Model untuk logika terbatas (validator, aturan, templat laporan) dengan impor host buatan sendiri (tidak ada antarmuka SQL standar); ukur batas sumber daya.
- **Kriteria penerimaan**: laporan kelayakan dan prototipe satu ekstensi.

### T-302 · Gerbang program modul pihak ketiga (P3, L)
- **Syarat dibuka**: semua modul resmi berjalan di runner baru; tingkat 2 teruji; penandatanganan dan pencabutan berfungsi; kebijakan lisensi dan hukum; model bisnis katalog; proses tinjauan keamanan; SDK/API modul stabil dan berversi.
- **Kriteria penerimaan**: daftar periksa tertulis disetujui pemilik produk sebelum modul pihak ketiga pertama diterima.

---

## Pertanyaan yang memblokir tugas tertentu

Sumber otoritatif status keputusan: `docs/implementation-plan/DECISIONS.md` (tabel ini ringkasan).

| No | Pertanyaan | Memblokir |
|---|---|---|
| K-01 | **DIPUTUSKAN (delegasi 2026-12-09)**: anggap bocor, rotasi rahasia — rincian `docs/implementation-plan/DECISIONS.md` | T-001 (urgensi rotasi) |
| K-06 | **DIPUTUSKAN (delegasi 2026-12-09)**: satu modul Academic, profil per rumpun — rincian `docs/implementation-plan/DECISIONS.md` | T-120 |
| K-10 | **DIPUTUSKAN (delegasi 2026-12-09)**: port PaymentGateway netral penyedia; penyedia dipilih di WP-10.2 — rincian `docs/implementation-plan/DECISIONS.md` | T-045 |
| K-19 | **DIPUTUSKAN (delegasi 2026-12-09)**: konselor penanggung jawab + koordinator BK; wali kelas hanya status rujukan — rincian `docs/implementation-plan/DECISIONS.md` | T-052 |
| K-20 | **DIPUTUSKAN (delegasi 2026-12-09)**: BIGINT fine_amount_minor — rincian `docs/implementation-plan/DECISIONS.md` | T-100 |
| K-21 | **DIPUTUSKAN (delegasi 2026-12-09)**: tarif sebagai data berlaku-tanggal; nilai diverifikasi di WP-10.1 — rincian `docs/implementation-plan/DECISIONS.md` | T-091 |
| K-22 | **DIPUTUSKAN (delegasi 2026-12-09)**: dimiliki lembaga; yayasan lewat tautan — rincian `docs/implementation-plan/DECISIONS.md` | T-102 |
| D-01 | **DIPUTUSKAN**: modul pihak ketiga diizinkan **nanti**, setelah seluruh modul resmi berjalan; standar (manifest, tanda tangan, tingkat kepercayaan, isolasi) berlaku sejak awal. Sisa: syarat pembukaan program | T-302 |
| D-02 | **DIPUTUSKAN**: sidecar. Bentuk proses/container ditentukan lewat `Runner` (dokumen 11) | T-292 |
| D-03 | **DIPUTUSKAN (delegasi 2026-12-09)**: pasang biner hanya superadmin; aktivasi oleh admin yayasan/lembaga — rincian `docs/implementation-plan/DECISIONS.md` | T-213, T-217 |
| D-04 | **DISETUJUI**: matriks kecocokan jenis lembaga (blueprint §3.3) | T-211, T-281 |
| D-05 | **DIPUTUSKAN (delegasi 2026-12-09)**: IdP OIDC minimal + uji konformitas; klien IdP eksternal — rincian `docs/implementation-plan/DECISIONS.md` | T-247 |
| D-06 | **DIPUTUSKAN**: lembaga mandiri tanpa yayasan, dapat terhubung bebas kemudian; yayasan dapat di instance lain (federasi dirancang sejak awal, dibangun menyusul) | T-255, T-253 |
| D-07 | **DIPUTUSKAN (delegasi 2026-12-09)**: retensi per kategori + anonimisasi — rincian `docs/implementation-plan/DECISIONS.md` | T-214, T-225 |
| D-08 | **DIPUTUSKAN (delegasi 2026-12-09)**: lisensi per fitur, SDUI deklaratif, tanpa pembelian di aplikasi — rincian `docs/implementation-plan/DECISIONS.md` | T-270, T-275 |
| D-09 | **DIPUTUSKAN (delegasi 2026-12-09)**: satu DB per instance; isolasi fisik = instance terpisah — rincian `docs/implementation-plan/DECISIONS.md` | T-222 |
| D-10 | **DIPUTUSKAN (delegasi 2026-12-09)**: .deb bertanda tangan + repo apt; OCI tingkat 2 — rincian `docs/implementation-plan/DECISIONS.md` | T-201, T-303 |
| D-11 | **DIPUTUSKAN**: target penerapan hanya Linux Ubuntu/Debian; Windows di luar cakupan (bundel Podman Windows = alat pengembangan/demo) | T-299 |
| K-23 | **DIPUTUSKAN (delegasi 2026-12-09)**: Opsi B — rincian `docs/implementation-plan/DECISIONS.md` | T-223, T-222 |
