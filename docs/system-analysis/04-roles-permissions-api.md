# 04 — Role, Permission & API Mapping

## 1. Model Otorisasi Aktual [AKTUAL]

Otorisasi berlapis:

1. **Autentikasi**: JWT access token + refresh token (`edutren-core/src/auth/mod.rs`). Ekstraktor `AuthContext` membaca user, konteks aktif (scope), dan role.
2. **Role per konteks**: role melekat pada membership (`core_context_memberships`), bukan pada user secara global. Pengguna dapat memiliki peran berbeda pada yayasan dan lembaga berbeda.
3. **Konstanta role** di `edutren-core/src/middleware.rs`:

| Konstanta | Isi (role string) | Dipakai untuk |
|---|---|---|
| `ADMIN_ROLES` | `ADMIN` | Operasi admin |
| `FINANCE_ROLES` | `ADMIN`, `TREASURER`, `FINANCE`, `BENDAHARA`, `CASHIER`, `KASIR` (dan lainnya pada daftar) | Keuangan (`mod-wallet` memakai ini, baris 229/470/508) |
| `HR_ROLES` | `ADMIN`, `HR`, `SDM`, `HEAD`, `KEPALA` | SDM |
| `ACADEMIC_ROLES` | `ADMIN`, `TEACHER`, `GURU`, `HEAD`, `KEPALA`, `STAFF` | Akademik |
| `RESTRICTED_ROLES` | `PPDB_APPLICANT` | Dibatasi ke layanan PPDB oleh `module_guard` |

4. **Pemeriksaan tambahan**:
   - `require_roles(&auth, ALLOWED)` → `ROLE_NOT_ALLOWED` (FR-CORE-01). Dipakai di `mod-wallet` dan `mod-sign` (jumlah total referensi di crate modul: 11 baris).
   - `require_superadmin` untuk operasi instance (`module_artifacts`, dll.).
   - `module_guard`: modul aktif pada ruang kerja, peran staf (`RouteAudience::Staff`), dan pembatasan `PPDB_APPLICANT`. Tidak memasang dependensi (H-04 tertutup).
   - `require_permission(&auth, Permission::X)` membaca `ROLE_GRANTS` di `edutren-core/src/permissions.rs`; tabel kanonik role → permission ada di §4.0 dan diuji agar identik dengan kode.
   - Konteks **wali** dan **siswa** ditolak `require_permission` untuk semua izin selain `PORTAL_SELF`, dan ditolak seluruh rute staf oleh `module_guard(... RouteAudience::Staff)`. Role string `GUARDIAN`/`STUDENT` dipetakan di `auth/mod.rs:1313-1314`.
   - **Admin Yayasan** (`FOUNDATION_ADMIN`) dibatasi per modul oleh `edutren-core/src/foundation_policy.rs`, diperiksa di `module_guard`, dispatcher sidecar, dan jalur generik `/rows`. Tiga tingkat: `Own` (penuh di ruang kerja yayasan, lihat saja di dalam lembaga), `View` (baca ditambah keputusan pada daftar `DECISIONS`; bawaan untuk modul tanpa baris), dan `Closed` (konseling dan kesehatan). Galat: `FOUNDATION_ADMIN_READ_ONLY`, `FOUNDATION_ADMIN_NO_ACCESS`. Aturan berlaku juga untuk pemilik instans selama peran aktifnya Admin Yayasan. Cermin antarmuka: `lib/shared/core/foundationPolicy.ts` (uji paritas). Lihat K-73.
5. **RLS PostgreSQL**: pembatas data per scope (`edutren_scope_allowed`), independen dari role.

### 1.1 Temuan otorisasi [AKTUAL]

- Per 2026-12-19 (`check_endpoint_guards.py`): **221 dari 221** endpoint tulis ber-guard dan teraudit; 189 dari 189 endpoint baca ber-guard. Empat endpoint tulis terautentikasi belum memeriksa scope dari token (`/invoicing/{id}/gateway-charge`, `/invoicing/parent-invoices`, `/invoicing/parent-invoices/{id}/pay`, `/letters/`; tugas F1.02). Angka lama (179 endpoint, 6 teraudit) tidak berlaku. Lihat `07-endpoint-inventory.md`.
- Contoh: `create_account` (`mod-accounting/src/lib.rs`) kini menolak peran tanpa `FINANCE_WRITE`; `expenses/pay`, `invoicing/pay`, `payroll/*`, `wallet/auto-debit` memakai `FINANCE_WRITE`; `time_off/decide` dan `letters/sign` memakai `APPROVE`.
- Konteks `Guardian`/`Student` ditolak seluruh rute staf oleh `module_guard` (`RouteAudience::Staff`) dan hanya boleh `PORTAL_SELF`/`SELF_SERVICE` di `require_permission`.
- Keputusan perorangan (approver ≠ pemohon) dijaga di `mod-approvals` (`ensure_distinct_approver`, C-03 bagian a). Penolakan "pegawai memutuskan cutinya sendiri" di `mod-time-off` menunggu pengikatan user↔pegawai (H-12; tugas F2.05, F1.02).

---

## 2. Role yang Teridentifikasi

| Role | Sumber | Keterangan | Status verifikasi |
|---|---|---|---|
| SUPERADMIN (instance) | Flag `is_superadmin` pada `AuthContext` dan `require_superadmin` (`middleware.rs:60`), bukan string role | Mengelola instance, binary modul, restart server | Terverifikasi sebagai flag. Cara flag ini diberikan: **Perlu Klarifikasi** (migrasi `20261209000210_instance_admin_and_activation.sql`) |
| ADMIN | `ADMIN_ROLES` dan semua daftar lain | Administrator lembaga/yayasan | Terverifikasi |
| FINANCE family | `TREASURER`, `FINANCE`, `BENDAHARA`, `CASHIER`, `KASIR` | Keuangan dan kasir | Terverifikasi |
| HR family | `HR`, `SDM` | SDM/GTK | Terverifikasi |
| Pimpinan | `HEAD`, `KEPALA` | Approver tahap | Terverifikasi |
| Akademik | `TEACHER`, `GURU`, `STAFF` | Pengajar dan staf | Terverifikasi |
| PPDB_APPLICANT | `RESTRICTED_ROLES` | Calon siswa/pendaftar | Terverifikasi |
| Wali | role `GUARDIAN`, konteks `Guardian` | Orang tua/wali siswa | Terdefinisi; hanya `PORTAL_SELF` |
| Siswa | role `STUDENT`, konteks `Student` | Peserta didik | Terdefinisi; hanya `PORTAL_SELF` |
| Pegawai (diri sendiri) | Implisit (`employee_id` = pengguna) | Pengajuan cuti, klaim | **Perlu Klarifikasi** hubungan user ↔ employee |

Persona di `docs/02-product/user-personas.md` (Yayasan, SDM, Akuntansi, Koperasi/Gudang, Asrama, Kursus Mandiri, Humas, Pengajar, Wali) belum semuanya dipetakan ke role string. **Rekomendasi**: tetapkan tabel pemetaan persona → role → permission.

---

## 3. Permission Vocabulary (Rekomendasi)

| Permission | Arti | Sekarang di kode |
|---|---|---|
| View | Melihat daftar/detail dalam scope | Terbatas pada scope + modul aktif |
| Create | Membuat entitas | Terbatas pada scope + modul aktif (kecuali yang memanggil `require_roles`) |
| Edit | Mengubah data | Sama dengan Create |
| Delete | Menghapus/menonaktifkan | **Perlu Klarifikasi** (sebagian besar tidak terlihat di konfigurasi UI) |
| Approve / Reject | Keputusan approval | Diatur oleh step approval (**Perlu Klarifikasi** mapping approver) |
| Manage | Konfigurasi modul/kategori | Scope + admin |
| Export / Download | Ekspor Excel/PDF | Impor ada (`/students/import`); ekspor **Perlu Klarifikasi** |

---

## 4. Role & Permission Matrix

Legenda sel:
- **R** = dibatasi role di handler (terverifikasi di kode).
- **S** = hanya scope + modul aktif (tidak ada pembatasan role yang terverifikasi). Ini gap.
- **P** = dibatasi `module_guard` untuk `PPDB_APPLICANT` (diblokir).
- **?** = Perlu Klarifikasi.
- **—** = tidak berlaku atau tidak ada aksi.
- **(rek)** = rekomendasi, belum ada di kode.

Kolom role: ADM = ADMIN, FIN = FINANCE family, HR = HR family, ACD = akademik (TEACHER/GURU/STAFF), PIM = HEAD/KEPALA, KSR = CASHIER/KASIR, PPDB = PPDB_APPLICANT, WLI = wali, SIS = siswa, SUP = superadmin.

Catatan: seluruh endpoint tulis memanggil `require_permission`, `require_roles`, atau `role_matches_step`; sel `S`, `?`, dan `(rek)` di tabel 4.1-4.5 adalah catatan rancangan/rekomendasi, bukan keadaan kode. Sumber izin yang berlaku adalah §4.0.

### 4.0 Matriks kanonik role → permission (dibaca uji)

Tabel ini adalah sumber tunggal untuk `ROLE_GRANTS` di `backend/crates/edutren-core/src/permissions.rs`.
Uji `role_grants_match_document` membaca tabel ini dan gagal bila kode dan dokumen berbeda;
tambahkan atau ubah baris di kedua tempat sekaligus.

Permission: `MANAGE`, `APPROVE`, `FINANCE_READ`, `FINANCE_WRITE`, `HR_READ`, `HR_WRITE`,
`ACADEMIC_READ`, `ACADEMIC_WRITE`, `TEACHING_READ`, `TEACHING_WRITE`, `COUNSELING_READ`, `COUNSELING_WRITE`, `CONTENT_PUBLISH`,
`PORTAL_SELF`, `SELF_SERVICE`, `PAYROLL_POST`.
`TEACHING_*` membuka nilai, capaian, berita acara mengajar, dan jawaban ujian; hanya pengajar, kepala, dan admin (K-82).
Konteks wali/siswa hanya boleh `PORTAL_SELF`/`SELF_SERVICE`; permission staf ditolak
`require_permission` dan seluruh rute staf ditolak `module_guard` dengan
`RouteAudience::Staff` (tugas F1.02). `SELF_SERVICE` menandai aksi swalayan (mengajukan
cuti/klaim, mengikuti ujian, memilih, mencatat bacaan); identitas pelaku tetap diambil dari
token dan pengikatan orang menunggu tugas F2.05.

| Role | Permission |
|---|---|
| ADMIN | MANAGE, APPROVE, FINANCE_READ, FINANCE_WRITE, HR_READ, HR_WRITE, ACADEMIC_READ, ACADEMIC_WRITE, TEACHING_READ, TEACHING_WRITE, COUNSELING_READ, COUNSELING_WRITE, CONTENT_PUBLISH, SELF_SERVICE, LETTER_PROCESS, STORE_SELL, STORE_MANAGE, ASSET_MANAGE, PAYROLL_POST |
| TREASURER | FINANCE_READ, FINANCE_WRITE, PAYROLL_POST, SELF_SERVICE |
| BENDAHARA | FINANCE_READ, FINANCE_WRITE, PAYROLL_POST, SELF_SERVICE |
| FINANCE | FINANCE_READ, FINANCE_WRITE, PAYROLL_POST, SELF_SERVICE |
| CASHIER | STORE_SELL, SELF_SERVICE |
| KASIR | STORE_SELL, SELF_SERVICE |
| STORE_MANAGER | STORE_SELL, STORE_MANAGE, SELF_SERVICE |
| HR | HR_READ, HR_WRITE, LETTER_PROCESS, SELF_SERVICE |
| SDM | HR_READ, HR_WRITE, LETTER_PROCESS, SELF_SERVICE |
| PRINCIPAL | APPROVE, FINANCE_READ, HR_READ, ACADEMIC_READ, ACADEMIC_WRITE, TEACHING_READ, TEACHING_WRITE, LETTER_PROCESS, SELF_SERVICE |
| HEAD | APPROVE, FINANCE_READ, HR_READ, ACADEMIC_READ, ACADEMIC_WRITE, TEACHING_READ, TEACHING_WRITE, LETTER_PROCESS, SELF_SERVICE |
| KEPALA | APPROVE, FINANCE_READ, HR_READ, ACADEMIC_READ, ACADEMIC_WRITE, TEACHING_READ, TEACHING_WRITE, LETTER_PROCESS, SELF_SERVICE |
| COUNSELOR | COUNSELING_READ, COUNSELING_WRITE, ACADEMIC_READ, SELF_SERVICE |
| BK | COUNSELING_READ, COUNSELING_WRITE, ACADEMIC_READ, SELF_SERVICE |
| TEACHER | ACADEMIC_READ, ACADEMIC_WRITE, TEACHING_READ, TEACHING_WRITE, SELF_SERVICE |
| GURU | ACADEMIC_READ, ACADEMIC_WRITE, TEACHING_READ, TEACHING_WRITE, SELF_SERVICE |
| STAFF | ACADEMIC_READ, ACADEMIC_WRITE, LETTER_PROCESS, SELF_SERVICE |
| OPERATOR | ACADEMIC_READ, ACADEMIC_WRITE, HR_READ, SELF_SERVICE |
| LIBRARIAN | ACADEMIC_READ, ACADEMIC_WRITE, SELF_SERVICE |
| FACILITY | ASSET_MANAGE, SELF_SERVICE |
| MUSYRIF | ACADEMIC_READ, ACADEMIC_WRITE, SELF_SERVICE |
| HEALTH_OFFICER | ACADEMIC_READ, ACADEMIC_WRITE, SELF_SERVICE |
| HUMAS | CONTENT_PUBLISH, SELF_SERVICE |
| PUBLISHER | CONTENT_PUBLISH, SELF_SERVICE |
| GUARDIAN | PORTAL_SELF, SELF_SERVICE |
| STUDENT | PORTAL_SELF, SELF_SERVICE |

### 4.1 Governance & Core

| Modul / fitur | Permission | ADM | FIN | HR | ACD | PIM | KSR | PPDB | WLI | SIS | SUP |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Apps Manager (pasang/nonaktifkan modul) | Manage | R | — | — | — | — | — | — | — | — | R |
| Pengguna & undangan | Manage | R | — | — | — | — | — | — | — | — | R |
| Domain & cookie | Manage | R | — | — | — | — | — | — | — | — | R |
| Binary modul & restart | Manage | ? | — | — | — | — | — | — | — | — | R |
| Approvals — ajukan | Create | S | S | S | S | S | S | P | ? | ? | S |
| Approvals — putuskan | Approve | ? | ? | ? | ? | ? | ? | P | — | — | — |
| Sign — terbitkan (`create`) | Create | ? | — | ? | — | — | — | P | — | — | — |
| Letters — buat | Create | S | S | S | S | S | S | P | — | — | — |

Catatan: `approvals` dan `letters` [AKTUAL] tidak memakai `require_roles` pada handler yang terverifikasi. Kolom `S` berarti siapa pun dengan modul aktif dan scope yang sama dapat melakukan aksi.

### 4.2 Keuangan

| Modul / fitur | Permission | ADM | FIN | HR | ACD | PIM | KSR | PPDB | WLI | SIS | SUP |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Invoicing — buat tagihan | Create | S | S | — | — | — | S | P | — | — | — |
| Invoicing — bayar | Approve (aksi) | S | R (rek) | — | — | — | R (rek) | P | ? | — | — |
| Accounting — akun | Manage | S | S | — | — | — | — | P | — | — | — |
| Accounting — jurnal | Create | S | S | — | — | — | — | P | — | — | — |
| Expenses — ajukan | Create | S | S | S | S | S | S | P | — | — | — |
| Expenses — bayar | Approve (aksi) | S | R (rek) | — | — | — | — | P | — | — | — |
| Wallet — top-up (`topup`) | Create | R | R | — | — | — | R | P | — | — | — |
| Wallet — debit (`debit`) | Create | R | R | — | — | — | R | P | — | — | — |
| Wallet — enroll PIN/sidik jari (`enroll_pin`) | Edit | R | R | — | — | — | — | P | — | — | — |
| Wallet — buat dompet | Create | ? | ? | — | — | — | — | P | — | — | — |
| POS — penjualan | Create | S | S | — | — | — | S | P | — | — | — |
| Inventory — barang & adjust | Edit | S | S | — | — | — | S | P | — | — | — |
| Assets — aset, tiket, pinjam | Edit | S | S | S | — | — | — | P | — | — | — |

Catatan: "R (rek)" = rekomendasi pembatasan. Data uang dengan permission tanpa pembatasan role (`S`) adalah risiko utama pada pengukuran lama; C-01 tertutup per 2026-12-19 (§1.1), tetapi pembatasan role per aksi belum diverifikasi untuk setiap sel.

### 4.3 SDM

| Modul / fitur | Permission | ADM | FIN | HR | ACD | PIM | KSR | PPDB | WLI | SIS | SUP |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Employees — buat pegawai | Create | S | — | S | — | — | — | P | — | — | — |
| Employees — buat SK | Create | S | — | S | — | — | — | P | — | — | — |
| Recruitment — kelola pelamar | Edit | S | — | S | — | — | — | P | — | — | — |
| Time off — ajukan | Create | S | — | S | S | S | — | P | — | — | — |
| Time off — putuskan | Approve | ? | — | ? | — | ? | — | P | — | — | — |
| Payroll — jalankan & kunci | Manage | ? | ? | ? | — | — | — | P | — | — | — |
| Appraisals — nilai | Edit | ? | — | ? | ? | ? | — | P | — | — | — |

### 4.4 Akademik & Kesiswaan

| Modul / fitur | Permission | ADM | FIN | HR | ACD | PIM | KSR | PPDB | WLI | SIS | SUP |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Students — buat/impor | Create | S | — | — | S | — | — | P | — | — | — |
| Attendance — catat | Create | S | — | — | S | — | — | P | — | — | — |
| Academic — rombel, periode | Manage | S | — | — | S | — | — | P | — | — | — |
| Academic — input nilai | Edit | S | — | — | S (rek: hanya kelasnya) | — | — | P | — | — | — |
| Academic — rapor | Print | S | — | — | S | ? | — | P | ? | ? | — |
| E-learning — kelola kelas | Edit | S | — | — | S (rek: pengampu) | — | — | P | — | ? | — |
| CBT — bank soal & ujian | Edit | S | — | — | S (rek: penyusun) | — | — | P | — | — | — |
| CBT — berita acara | Approve | ? | — | — | ? | ? | — | P | — | — | — |
| Counseling — kasus | View/Edit | ? (rek: terbatas) | — | — | ? (rek: guru BK saja) | — | — | P | — | — | — |
| Student affairs — poin & SP | Create | S | — | — | S | — | — | P | — | — | — |
| Student affairs — E-Vote | Create | ? | — | — | ? | — | — | P | — | ? | — |
| Library — sirkulasi & denda | Edit | S | S | — | S | — | — | P | — | — | — |
| Boarding — penempatan & izin | Edit | S | — | — | ? | — | — | P | — | — | — |

Rekomendasi khusus: data BK bersifat sensitif, perlu pembatasan per kasus (`bk_cases`), bukan hanya per role.

### 4.5 Perguruan Tinggi & Publik

| Modul / fitur | Permission | ADM | FIN | HR | ACD | PIM | KSR | PPDB | WLI | SIS | SUP |
|---|---|---|---|---|---|---|---|---|---|---|---|
| PDDIKTI — konfigurasi & sinkron | Manage | S | — | — | ? | — | — | P | — | — | — |
| Repository — publikasi | Edit | S | — | — | S | — | — | P | — | — | — |
| Journal — editor | Approve | ? | — | — | ? | ? | — | P | — | — | — |
| Journal — reviewer (double-blind) | View | ? (rek: tidak lihat penulis) | — | — | ? | — | — | P | — | — | — |
| QA — SPMI/AMI/PTK | Edit | S | — | — | S | ? | — | P | — | — | — |
| LPPM — hibah & HKI | Edit | S | — | — | S | ? | — | P | — | — | — |
| Website & blog — terbit | Publish | S | — | — | ? | — | — | P | — | — | — |
| Situs publik (baca) | View | publik | publik | publik | publik | publik | publik | publik | publik | publik | publik |

---

## 5. Pembatasan Berdasarkan Kepemilikan Data dan Unit Kerja

| Pembatasan | Status | Rekomendasi |
|---|---|---|
| Scope institusi/yayasan (`scope_type`, `scope_id`) | Ada (RLS + `active_module_scope`) | Pertahankan |
| Pemilik data (pegawai hanya melihat datanya sendiri) | **Missing** | Tambah filter `owner_user_id`/`employee_id` pada endpoint baca pegawai |
| Unit kerja (guru hanya kelasnya) | **Missing** | Tambah relasi `edu_study_groups` ↔ pengampu; filter pada penilaian, LMS, CBT |
| Wali hanya anaknya | **Perlu Klarifikasi** | Relasi wali ↔ siswa (`core_persons`) dan filter wajib |
| Guru BK hanya kasus yang ditangani | **Missing** | Permission `counseling.case.view` per kasus |
| Reviewer tidak melihat penulis (double-blind) | **Perlu Klarifikasi** | Pisahkan view reviewer tanpa identitas penulis |
| Anonimitas E-Vote | **Perlu Klarifikasi** | Pisahkan `saf_evote_voter_roll` dari `saf_evote_ballots` tanpa jalur join |

---

## 6. API Mapping

### 6.1 Konvensi [AKTUAL]

- Prefix `/api/v1`. Dokumentasi: `/swagger-ui`, `/api/docs/openapi.json`.
- Amplop respons: `ApiResponse` (sukses) dan `AppError` (galat: kode mesin, `rule_ref`, pesan tampilan).
- Header klien: `X-Client-Platform`, `X-Brand-App-Id` (dokumen API), `Idempotency-Key` (router transaksi), `Authorization: Bearer`.
- Snake_case untuk DTO (GUIDELINE §5.1).

### 6.2 Endpoint Inti (`edutren-core`) — dari anotasi OpenAPI [AKTUAL]

| Kelompok | Handler | Auth | Keterangan |
|---|---|---|---|
| Setup | `setup_status`, `setup` | Publik | Setup pertama kali |
| Auth | `activate`, `login`, `refresh_token` | Publik / token | Aktivasi, login, refresh |
| Auth | `switch_context`, `me` | Token | Context switcher |
| Auth | `ppdb_register` | Publik | Pendaftaran PPDB |
| Auth | `invite_user`, `list_users`, `update_membership_role`, `reissue_activation` | ADMIN | Manajemen pengguna |
| Org | `create_foundation`, `create_institution`, `list_foundation_institutions` | Token (ADMIN/SUP) | Yayasan & lembaga |
| Org | `create_integration_token`, `verify_integration` | Token | Integrasi yayasan (`YAYASAN_TOKEN_INVALID`) |
| Org | `invite_link`, `respond_link` | Token | Afiliasi dua arah |
| Org | `lookup_nik` | Token | Pencarian NIK |
| Apps | `list_apps`, `install_app`, `disable_app` | ADMIN | Apps Manager |
| Apps | `public_mobile_brand`, `update_mobile_branding` | Publik (baca) / ADMIN (tulis) | Branding mobile |
| Domain | `get_domain_settings`, `update_domain_settings`, `public_cookie_domain` | ADMIN / publik | Domain |
| Module artifacts | `list_module_binaries`, `install_module_binary`, `remove_module_binary`, `restart_server` | SUPERADMIN (**Perlu Klarifikasi**) | Binary modul; **M-09** |

Router publik yang sengaja terbuka: `/api/v1/setup`, `/api/v1/auth/ppdb-register`, `/api/v1/public/...` [AKTUAL: `main.rs:143`, `auth/mod.rs:106`].

### 6.3 Endpoint Modul (ringkas) [AKTUAL]

| Prefix | Modul | Route (r) | Catatan |
|---|---|---|---|
| `/approvals` | approvals | 4 | Ajukan, putuskan |
| `/sign` | sign | 5 | Terbitkan |
| `/letters` | letters | 2 | Buat, sign |
| `/employees` | employees | 3 | Buat, SK |
| `/students` | students | 2 | Buat, `/import` |
| `/attendance` | attendance | 2 | Catat |
| `/invoicing` | invoicing | 3 | Buat, bayar |
| `/id_cards` | id_cards | 3 | Terbit, cabut |
| `/wallet` | wallet | 11 | Dompet, topup, debit, auto-debit |
| `/pos` | pos | 1 | Penjualan |
| `/inventory` | inventory | 4 | Barang, adjust |
| `/expenses` | expenses | 2 | Klaim, bayar |
| `/accounting` | accounting | 5 | Akun, jurnal |
| `/assets` | assets | 5 | Aset, tiket, pinjam |
| `/time_off` | time_off | 4 | Cuti, putuskan |
| `/payroll` | payroll | 3 | Penggajian |
| `/recruitment` | recruitment | 3 | Pelamar |
| `/appraisals` | appraisals | 3 | Siklus, penilaian |
| `/academic` | academic | 15 | Inti akademik |
| `/higher_ed` | higher_ed (gerbang `Academic`) | 14 | SIAKAD PT |
| `/teaching_modules` | teaching_modules | 4 | Modul ajar |
| `/elearning` | elearning | 6 | LMS |
| `/cbt` | cbt | 9 | CBT |
| `/counseling` | counseling | 6 | BK |
| `/student_affairs` | student_affairs | 9 | Kesiswaan |
| `/industry` | industry | 5 | DU/DI, PKL |
| `/library` | library | 6 | e-Perpus |
| `/boarding` | boarding | 7 | Asrama |
| `/website`, `/blog` | website | 12 | Website; blog (`blog_router`) |
| `/pddikti` | pddikti_connector | 6 | Sinkron |
| `/repository` | repository | 6 | Repository |
| `/journal` | journal | 7 | Jurnal |
| `/qa`, `/lppm` | quality_assurance, lppm_activities | 17 (qa), lppm_router | SPMI & LPPM |

Hitungan pengukuran lama (2026-12-09): 194 deklarasi `.route(`. Hitungan terkini dari `inventory.py` (2026-12-19): 416 pasangan metode-path, 407 terautentikasi, 9 publik; rincian di `07-endpoint-inventory.md`.

### 6.4 Endpoint Publik Website [AKTUAL]

- `GET /api/v1/public/websites/{slug}` — profil situs
- `GET /api/v1/public/websites/{slug}/posts` — daftar artikel
- `GET /api/v1/public/websites/{slug}/posts/{post}` — detail artikel

Dikonsumsi SSR `apps/web/src/routes/situs/[slug]/+page.server.ts` dan `lib/server/public-api.ts`. Respons galat 404 → "Halaman tidak ditemukan"; selain itu → 502 "Layanan publik sedang tidak tersedia".

---

## 7. Integrasi Eksternal & Dependensi Sistem

| Integrasi | Status | Lokasi / bukti | Catatan |
|---|---|---|---|
| PDDIKTI / Neo Feeder API | Partial | `mod-pddikti` (`reqwest`) | Pre-flight dan fallback Excel dalam dokumen |
| Integrasi yayasan (token, verifikasi) | Partial | `edutren-core/src/org` | `YAYASAN_TOKEN_INVALID`, `YAYASAN_RESPONSE_INVALID` |
| Unduh binary modul dengan checksum | Partial | `module_artifacts`, `module_placement` | `MODULE_CHECKSUM_FETCH_FAILED`, `MODULE_PLACEMENT_URL_INVALID` |
| Sidecar (cbt-lan-node, face-recognition, neofeeder-bridge, pos-hardware-bridge) | Partial | `backend/services/` (508 baris total) | Kedalaman belum diverifikasi |
| Payment gateway (VA/QRIS) | **Missing** | — | Hanya field `channel` |
| Email / SMS / WhatsApp | **Missing** | — | |
| Push (Expo) | Ada | `edutren-mobile/lib/push.ts` | `bins/edutren-server/src/notifications.rs` (K-90) |
| Object storage (S3/MinIO) | **Missing** (MinIO di dev) | `docker-compose.dev.yml` | Saat ini `LOCAL_STORAGE_DIR` |
| OAuth / SSO | **Missing** | — | |
| Redis | Dev compose + disebut di `edutren-shared/src/profile.rs` | `docker-compose.dev.yml` | Tidak ada klien Redis di crate backend yang dibaca. Cache memakai moka in-memory [AKTUAL] |

---

## 8. Background Jobs, Queue & Scheduler

| Komponen | Status | Keterangan |
|---|---|---|
| Outbox consumer | **Missing** | `core_integration_outbox` hanya ditulis oleh `ApprovalBridge` [AKTUAL] |
| Scheduler (cron) | **Missing** | Tidak ditemukan `tokio-cron`/job terjadwal |
| Retry queue | **Missing** | |
| Sinkron PDDIKTI terjadwal | **Missing** | Manual saja |
| Auto-debit tagihan terjadwal | **Missing** | Dipicu manual |
| Penyusutan aset | **Missing** | |
| Pengingat tagihan dan tugas | **Missing** | Tidak ada notifikasi |

---

## 9. Modul yang Saling Bergantung (Dependency Graph)

Dependensi dideklarasikan di `ModuleCode::depends_on()` dan dijalankan oleh `resolve_install_order`. Contoh yang terbaca dari dokumen dan kode:

```
approvals      ← employees, letters, invoicing, expenses, time_off (sumber persetujuan)
sign           ← letters, cbt (berita acara), student_affairs (SP), employees (SK)
letters        ← employees (SK), sign
wallet         ← id_cards (kartu), pos (WALLET_CARD), invoicing (auto-debit)
pos            ← inventory (stok), wallet, accounting (jurnal, Perlu Klarifikasi)
invoicing      ← students, accounting (jurnal), wallet
expenses       ← approvals, payroll (kas), accounting
payroll        ← employees, time_off, expenses, approvals
time_off       ← employees, attendance (sinkron), teaching_modules (guru pengganti)
academic       ← (inti sekolah/PT) students, attendance
elearning      ← academic (rombel), teaching_modules (terbit)
cbt            ← academic, teaching_modules, sign
library        ← students, employees (anggota)
counseling     ← students
website        ← academic (PPDB/karir, Perlu Klarifikasi)
journal        ← (mandiri)
qa             ← academic, lppm_activities (auto-populasi LKPS)
pddikti        ← academic, students, employees
```

Dependensi di atas adalah **rancangan**. Dependensi aktual di `depends_on()` belum dibaca seluruhnya (**Perlu Klarifikasi**).

---

## 10. Komunikasi Antar-Komponen

| Pola | Contoh | Catatan |
|---|---|---|
| Panggilan sinkron dalam proses | `module_guard` → `install_module` | Efek tulis di jalur baca (H-04) |
| Event via outbox | `ApprovalBridge` → `core_integration_outbox` | Konsumen keputusan belum diverifikasi (C-03 sebagian) |
| Hook/trait lintas modul | `edutren-core` trait | Belum diverifikasi per modul |
| Proses terpisah (sidecar) | `module-host` menjalankan `edutren-mod-*` dengan port offset | Dibuang saat server berhenti (`kill_on_drop`) |
| HTTP keluar | `mod-pddikti`, `org` integrasi | Timeout dan retry: **Perlu Klarifikasi** |
| Proxy SvelteKit | `/api/[...path]` ke backend | Origin sama, tanpa CORS [AKTUAL] |
