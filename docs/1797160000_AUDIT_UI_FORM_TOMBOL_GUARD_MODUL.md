# AUDIT UI NYATA: View, Form, Tombol, Input, Guard, dan Fungsi per Modul

> Status: **laporan analisis** (belum mengubah kode).
> Tanggal: 2026-12-14. Lingkup: `frontend/apps/web` (UI nyata, bukan `/demo`) + kontrak `backend/`.
> Metode: pembacaan kode + pengukuran otomatis (inventaris rute, parse konfigurasi modul, banding DTO tulis).
> Alat ukur baru: `tools/analysis/real_routes.py`, `tools/analysis/_routes_methods.py`,
> `tools/analysis/_ui_endpoint_matrix.py`, `tools/analysis/_form_mismatch.py`,
> `tools/analysis/_read_guards.py`, `.audit/*.ts` (di `frontend/apps/web/.audit/`, sementara).

---

## 0. Ringkasan Eksekutif (angka terverifikasi)

| Ukuran | Hasil |
|---|---|
| Modul terdaftar / tampil di UI | 35 / 35 |
| Tampilan (view) non-hidden | **199** (161 generik, 38 `custom`) |
| Rute modul nyata (semua metode) | **258** rute: GET 176, POST **220**, PATCH **4**, DELETE **3** |
| Tampilan generik yang bisa ditulis (tombol Tambah/Ubah/Hapus tampil) | **139** |
| …yang tombol **Ubah** tampil tetapi `PATCH /{id}` **tidak ada** | **138** (hanya `students/ppdb-pendaftar` yang punya PATCH dari tampilan generik) |
| …yang tombol **Hapus** tampil tetapi `DELETE /{id}` **tidak ada** | **138** |
| …yang `GET /{id}` (detail) tidak ada | **138** |
| Tampilan yang memanggil URL **404** | **43** (7 cukup diperbaiki pemetaan ke endpoint bersarang; 36 endpoint benar-benar belum ada) |
| Tampilan dengan form **eksplisit** di konfigurasi | **15 dari 161** generik (9,3%) |
| Tampilan yang hanya punya 6 (atau kurang) kolom list | 136 |
| Form yang mengirim nilai **string** ke DTO skalar (`i16/i32/i64/bool/Uuid/vec`) | **35** (pasti ditolak `serde`) |
| Field form yang nilainya **dibuang diam-diam** oleh API (tidak ada di DTO) | **65 tampilan**, puluhan field |
| Kolom relasi (`*_id`) yang tampil sebagai **input teks bebas** di form | **76 field** di **57 tampilan** |
| Field uang (`*_minor`) di form sebagai input teks bebas | **19 field** |
| Field tanggal/waktu di form sebagai input teks bebas | **72 field** |
| Handler GET ber-guard izin baca | **29 dari 176** → **147 GET** hanya login + scope tenant |
| Field filter/pencarian/urut yang dikonfigurasi vs yang **dipakai** UI | 132 filter, 68 search, 44 sort → **0 dipakai** |
| Tombol aksi alur kerja (`/decide`, `/pay`, `/void`, `/activate`, `/status`, `/publish`…) di UI nyata | **0** |
| Komponen baku `@postren/ui` (standar §3) | 4 dari 20 (`EmptyState`, `LoadingState`, `ErrorState`, `ContextSwitcher`) |
| Kontrak `202 Accepted` / `PendingChangeDto` dipakai backend | **tidak ada** (hanya struct + unit test) |
| `require_feature_action` / `check_feature_override` dipanggil handler | **tidak ada** (hanya definisi) |
| Halaman admin nyata | `/roles`, `/numbering`, `/audit`, `/notifications`, `/settings`, `/users`, `/apps`, `/onboarding`, `/domain`, `/server`, `/operations`, `/reports` |
| Rute portal nyata | `/teacher/*`, `/student/*`, `/guardian/*` (catch-all → `PortalScreen`) |

**Kesimpulan satu kalimat:** UI nyata adalah **penampil tabel generik** yang hanya bisa menambah (POST),
belum punya lapisan form/pilihan relasi/aksi alur kerja/izin — sementara backend baru menyediakan
POST untuk hampir semua entitas dan PATCH/DELETE hanya untuk 2 entitas. Keluhan "tampilan tidak jelas"
dan "select seharusnya terhubung data lain malah input manual" adalah **gejala langsung** dari akar di §2–§4.

---

## 1. Peta Lapisan dan Titik Putusnya

```
Konfigurasi modul (lib/demo/modules/*.ts)
  ├─ 199 view, 132 filter, 68 search, 44 sort, 67 children, 8 archivable, 18 importable
  │
  ▼
adapter.ts  TABLE_ENDPOINT (136 entri)  ── 8 entri salah ─► 404
  │         READ_ONLY_TABLES (7)        ── sisanya bergantung GET/POST/PATCH/DELETE
  ▼
DynamicModuleView.svelte  ── menampilkan: judul, cari lokal, tabel, form input teks
  │                        └─ TIDAK memakai: FilterBar, EntityPicker, MoneyInput, DateInput,
  │                           StatusBadge(aksi), DataTable, ImportWizard, ExportMenu,
  │                           BulkActionBar, Confirmation, ApprovalPanel, Timeline, Drawer
  ▼
backend modul  ── POST lengkap; PATCH 4; DELETE 3; GET list 176 (147 tanpa izin baca)
```

Yang **ada** di UI nyata: judul + remah, pencarian lokal (`filteredRows`), tabel 6 kolom, tombol
Tambah (POST), tombol Ubah (PATCH), tombol Hapus (DELETE), notifikasi baca, status badge sederhana.

Yang **tidak ada** sama sekali di UI nyata: halaman detail (`/modules/<kode>/<tampilan>/<id>`),
form terstruktur, pemilih entitas, input uang, validasi klien = server, peringatan keluar,
filter/pencarian server, urutan, paginasi, impor/ekspor, aksi massal, aksi transisi status,
tab relasi, tab riwayat audit, konfirmasi berisi nama objek, kontrol izin per tombol.

---

## 2. Akar Masalah Tingkat 1 — Tidak Ada Lapisan Form

### 2.1 Bukti

`DynamicModuleView.svelte:101-111` menurunkan field form dari:
1. `view.form` (jika ada), atau
2. `view.columns` (kolom **daftar**!), atau
3. `cols` (6 kolom pertama baris pertama).

`DynamicModuleView.svelte:287-296` merender **setiap** field sebagai:

```svelte
<input type="text" bind:value={formValues[field]} ... />
```

Tidak ada cabang untuk `select`, `entity`, `money`, `date`, `datetime`, `switch`, `file`,
`textarea`, `json`, `tags` — semuanya ada di `lib/demo/ui/form/FieldInput.svelte:51-104`,
tetapi komponen itu **hanya diimpor** oleh halaman demo (`routes/demo/states`) dan `EntityForm.svelte` (demo).

### 2.2 Akibat terukur

- **76 field relasi** tampil sebagai kotak teks: pengguna harus mengetik UUID. Contoh:
  `academic/rombel → grade_level_id, homeroom_employee_id, curriculum_id`,
  `academic/jadwal → study_group_id, employee_id`,
  `invoicing/tagihan → student_id`, `expenses/klaim → employee_id`,
  `wallet/dompet → person_id`, `boarding/penempatan → dormitory_id, student_id`,
  `courses/peserta → enrollment_id`, `assets/peminjaman → asset_id`, dst.
- **19 field uang** tampil sebagai teks: `total_minor`, `amount_minor`, `purchase_minor`,
  `daily_limit_minor`, `period_limit_minor`, `base_minor`… Pengguna tidak tahu satuan sen;
  `MoneyInput` (yang mengonversi rupiah↔sen) tidak dipakai.
- **72 field tanggal/waktu** tampil sebagai teks bebas; backend menuntut `YYYY-MM-DD` /
  RFC 3339 (`mod-academic/src/lib.rs:190-196`, `mod-cbt`, `mod-boarding`, `mod-counseling`).
- **63 field enum** (CHECK DB) tampil sebagai teks; enum label dari `labels.ts` tidak dipakai.
  Salah ketik (`"kawin"` vs `"KAWIN"`) baru ditolak server dengan pesan field.

### 2.3 Validasi klien tidak ada

- `@postren/schemas` (Zod) dipakai **hanya** di `/login`, `/activate`, `/setup`, `/onboarding`,
  `/users`, `/domain`. Tidak satu pun form modul memakai skema — padahal standar
  `docs/modules/00-standar-ui-crud.md` §6.3 mewajibkan "validasi klien identik dengan server".
- `DynamicModuleView.handleSubmit` (`:189-215`) mengirim **semua** field sebagai `string`
  atau `null`. Tidak ada konversi tipe, tidak ada penanganan `field_errors` ke field terkait
  (hanya `err.message` di global).

### 2.4 Bukti ketidakcocokan form ↔ DTO API (65 dari 161 tampilan)

| Tampilan | Field form (UI) | DTO tulis (API) | Akibat |
|---|---|---|---|
| `invoicing/tagihan` | `student_id, title, total_minor, due_on` | `student_id, items[]` | `title/total_minor/due_on` dibuang; `items` wajib tidak ada |
| `employees/pegawai` | 17 field termasuk `nip, nuptk, nidn, phone, email` | `…, educations[]` | 8 field dibuang; `educations` (min. 2) tidak ada |
| `students/siswa` | 15 field (NIK, NIS, NISN, rombel, dsb.) | `nik, full_name, birth_date, grade` | 12 field dibuang |
| `academic/jadwal` | `starts_minute, ends_minute` | `starts_at, ends_at` (RFC 3339), `period_id` | jam dibuang; jadwal gagal |
| `accounting/jurnal` | `journal_date, description` | `description, lines[]` | tanggal dibuang; `lines` wajib tidak ada |
| `approvals/permintaan` | `requester_id, current_step, status, created_at` | `module_code, entity_id, stage, category_code, amount_minor` | hampir seluruh field salah |
| `academic/rapor` | `student_id, period_id, template_id, published_at, status` | `…, payload` | `payload` wajib tidak ada |
| `academic/krs` | tanpa `period_id` | `period_id` wajib | gagal |

Daftar lengkap dijalankan oleh `python tools/analysis/_form_mismatch.py`.

### 2.5 Form "semua kolom" juga salah

Untuk 146 tampilan tanpa `view.form`, field diambil dari `view.columns` (kolom daftar).
Padahal daftar sengaja hanya 6 kolom supaya ringkas; hasilnya **form lebih sempit dari tabel**
(101 dari 161 tampilan): `students/alumni` form 5 dari 20 kolom, `sign/dokumen` 2 dari 13,
`wallet/dompet` 4 dari 13, `approvals/permintaan` 6 dari 14.

---

## 3. Akar Masalah Tingkat 2 — Tombol dan Aksi Tidak Sesuai Kemampuan Backend

### 3.1 Tombol Ubah/Hapus ada, endpoint tidak ada

- Rute modul: **POST 220**, **PATCH 4**, **DELETE 3**.
  PATCH/DELETE hanya milik: `academic/report-periods/{id}` (PATCH+DELETE),
  `students/ppdb-applications/{id}` (PATCH), `elearning/submissions/{id}/grade` (PATCH),
  `wallet/{id}/limit` (PATCH), `academic/study-groups/{id}/members/{student_id}` (DELETE),
  `courses/programs/{id}` (DELETE).
- UI menampilkan tombol Ubah/Hapus untuk **setiap** tampilan yang tidak `readonly`
  (`DynamicModuleView.svelte:357-357, 379-401`), yaitu **138 dari 139 tampilan yang bisa ditulis**;
  hanya `students/ppdb-pendaftar` yang endpoint `PATCH`-nya ada. Sisanya memanggil
  `PATCH/DELETE /api/v1/<prefix>/<id>` → **405/404**.
  Semua entitas master (siswa, pegawai, jadwal, rombel, tagihan, dompet, aset, asrama,
  konseling, CBT, perpustakaan, dll.) tidak dapat diperbaiki dari UI.
- Standar `00-standar-ui-crud.md` §8 mewajibkan PATCH untuk semua entitas dan DELETE hanya untuk draft;
  kode backend belum memenuhinya, UI tidak menyaring tombol berdasarkan kemampuan nyata.

### 3.2 Tombol aksi alur kerja tidak ada

Backend memiliki **77 rute aksi POST** (`/approvals/{id}/decide`, `/invoicing/{id}/pay|void|credit-notes`,
`/wallet/{id}/topup|debit|pin|savings`, `/expenses/{id}/pay`, `/library/circulations/{id}/return`,
`/time_off/requests/{id}/decide`, `/cbt/sessions/{id}/status`, `/teaching_modules/{id}/submit|approve|publish`,
`/higher_ed/krs/{id}/status`, `/qa/cycles/{id}/status`, …).
UI nyata **tidak punya satu pun tombol** untuk memicunya — hanya `operations` (payroll run) dan
`reports` (rapor) yang punya aksi custom. Akibatnya alur inti (menyetujui, membayar, meminjam/mengembalikan,
mengaktifkan semester, menerbitkan surat) belum dapat dijalankan dari aplikasi.

### 3.3 Aksi massal, impor, ekspor

- Konfigurasi: `importable: 18`, `archivable: 8`, `children: 67`, `exportable: 0`.
- Backend: satu-satunya endpoint impor adalah `POST /students/import`
  (`mod-students/src/lib.rs:44`); **tidak ada** `/bulk` dan `/export` (0 rute).
- UI: `ImportWizard`, `ExportDialog`, `BulkActionBar` ada di `lib/demo/ui/` tetapi
  tidak diimpor UI nyata. Jadi 18 tampilan yang ditandai importable tidak bisa mengimpor.

### 3.4 Halaman detail, tab anak, riwayat

- Tidak ada rute detail `/modules/<kode>/<tampilan>/<id>`.
- Tidak ada tampilan `children` (67 view punya konfigurasi tab anak) — mis. item tagihan,
  anggota rombel, nilai komponen, berkas repo, setoran tahfidz.
- Tidak ada tab Riwayat (audit) di UI nyata, padahal `GET /audit-logs` tersedia untuk admin.
- `GET /{id}` hanya ada untuk 4 rute (report-periods, counseling/cases, pddikti/jobs, repository/items).

---

## 4. Akar Masalah Tingkat 3 — Endpoint/Rute yang Tidak Ada atau Salah Petakan

### 4.1 Rute yang dipanggil UI tetapi tidak ada (43 tampilan)

**A. Endpoint bersarang ADA — cukup perbaiki pemetaan (7):**

| Tampilan | URL 404 | Endpoint nyata |
|---|---|---|
| `wallet/tabungan` | `/wallet/mod_savings` | `/wallet/{id}/savings` |
| `elearning/tugas` | `/elearning/lms_assignments` | `/elearning/courses/{id}/assignments` |
| `website/halaman` | `/website/cms_pages` | `/website/websites/{id}/pages` |
| `journal/terbitan` | `/journal/jrn_issues` | `/journal/journals/{id}/issues` |
| `courses/sesi` | `/courses/crs_sessions` | *(hanya sesi CBT; belum ada sesi kursus)* |
| `courses/penyaluran` | `/courses/crs_placements` | `/industry/placements` (beda modul) |
| `pos/kategori` | `/pos/pos_categories` | *(tidak ada endpoint POS; `categories` bukan POS)* |

Catatan: `pos/kategori`, `courses/sesi`, `courses/penyaluran` hanya cocok sebagian —
tetap butuh endpoint atau pengalihan layar.

**B. Endpoint benar-benar BELUM ADA (36):**

`invoicing/pembayaran` (mod_invoice_payments), `invoicing/penyesuaian` (mod_invoice_adjustments),
`academic/jam-pelajaran` (edu_time_slots), `academic/tujuan-pembelajaran` (grd_learning_objectives),
`academic/pengganti` (edu_schedule_substitutions), `academic/remedial` (grd_remedial_logs),
`academic/kokurikuler` (rpt_cocurricular), `academic/nilai-ekskul` (rpt_extracurricular_grades),
`academic/progres-kitab` (pst_kitab_progress), `academic/cuti-akademik` (pt_academic_leaves),
`academic/tracer-study` (pt_tracer_studies), `wallet/transaksi` (mod_wallet_transactions),
`wallet/penarikan` (mod_savings_withdrawals), `wallet/mandat` (mod_wallet_mandates),
`assets/tiket` (mod_asset_tickets), `assets/peminjaman` (mod_asset_loans),
`pos/mutasi-stok` (pos_stock_moves), `pos/pembelian` (pos_purchases), `pos/pemasok` (pos_suppliers),
`time_off/pengganti` (mod_substitute_triggers), `blog/artikel` + `blog/kategori`
(salah prefix; rute ada di `/blog/*`), `library/eksemplar` (lib_book_copies),
`cbt/sesi` (cbt_exam_sessions), `boarding/kebersihan` (pst_room_inspections),
`boarding/ujian-tahfidz` (pst_tahfidz_exams), `counseling/rujukan` (bk_referrals),
`counseling/kontrak` (bk_behavior_contracts), `counseling/klasikal` (bk_classical_services),
`counseling/anekdot` (bk_anecdotal_notes), `industry/jurnal-pkl` (ind_pkl_daily_journals),
`courses/unit-kompetensi` (crs_competency_units), `courses/evaluasi` (crs_ratings),
`lppm_activities/hibah|luaran|kegiatan` (salah prefix; rute ada di `/lppm/*`).

Daftar otomatis: `python tools/analysis/_ui_endpoint_matrix.py`.

### 4.2 Entri adapter yang benar-benar salah (bukan rute parsial)

`cms_blog_posts → /website/posts` dan `cms_blog_categories → /website/categories` — rute nyata
adalah `/blog/posts` dan `/blog/categories` (mount `/blog` di `main.rs`).
`lppm_grants/outputs/activities/bkd → /qa/…` — rute nyata berada di prefix `/lppm/…`.
Akibatnya 5 tampilan (`blog/artikel`, `blog/kategori`, `lppm/*`) selalu 404.
Catatan: `/audit-logs` dan `/roles/custom` dilaporkan "tidak cocok" oleh skrip karena rute inti
memakai `axum::Router` (bukan `Router<AppState>`); keduanya **ada** dan tidak termasuk 5 di atas.

### 4.3 Rute parsial (bukan 404, tetapi tidak seragam)

- Daftar berakar `/` (mis. `GET /students/`) dikirim adapter sebagai `/api/v1/students`
  — ditangani Axum lewat normalisasi trailing slash, tetapi tidak konsisten dengan `/import`.
- Tidak ada endpoint GET untuk 38 tabel anak di §4.1; semuanya hanya tersedia lewat induk
  (mis. `wallet/{id}/savings`), sehingga tidak bisa menjadi layar daftar mandiri.

---

## 5. Akar Masalah Tingkat 4 — Izin/Guard Tidak Ditegakkan di UI

### 5.1 UI tidak membaca izin per tampilan

- 199 tampilan memiliki `read`/`write` di konfigurasi, tetapi `DynamicModuleView`,
  `ModuleHome`, `PortalScreen`, dan `liveNav` **tidak memakai** `view.read`/`view.write`/`canFeature`.
- `DynamicModuleView.svelte:113-115`: `canWrite` hanya `!readonly && !activeView.readonly && !isReadOnlyTable`.
  Artinya peran **STAFF/TEACHER/COUNSELOR** melihat tombol Tambah/Ubah/Hapus pada modul
  yang izin tulisnya tidak mereka punya; server menolak `403`, tetapi UX menyesatkan.
- Sidebar (`liveNav.ts:140-145`) menyaring tampilan hanya berdasarkan **jenis lembaga**,
  bukan izin. Contoh: guru melihat menu Tagihan, Gaji, Konseling, Audit, Peran.

### 5.2 Backend: baca hampir seluruhnya tanpa izin, tulis ber-guard

- Semua 192 endpoint tulis ber-guard (`check_endpoint_guards.py` lulus 192/192) — **tulis aman.**
- Namun **147 dari 176 handler GET** hanya login + scope tenant, tanpa `*Read`
  (`tools/analysis/_read_guards.py`, pemeriksaan transitif 3 tingkat). Hanya 29 yang ber-guard.
  Contoh tanpa guard: `list_periods`, `list_study_groups`, `list_schedules`, `list_components`,
  `list_scores`, `list_report_cards`, `list_accounts`, `list_journals`, `list_budgets`,
  `list_payslips` (yang ini **sudah** `FinanceRead`), `list_dormitories`, `list_tahfidz`,
  `list_exams`, `list_courses`, `list_programs`, `list_grants`, `list_std` (QA), dll.
  Dampak: siapa pun yang punya akses ke modul (mis. guru, staf) dapat membaca data keuangan,
  gaji, akademik, dan kesehatan seluruh lembaga.
- `GET /students`, `GET /wallet`, `GET /employees` mengembalikan **NIK lengkap** dan saldo —
  belum ada masking di server, sementara standar §11.4 mewajibkan masking.

### 5.3 Fitur RBAC baru belum tersambung

- `check_feature_override` (`rbac.rs:420`) dan `matching_approval_policy` (`:450`) **tidak
  dipanggil** oleh handler mana pun; UI `/roles` mengelola `core_role_feature_grants`, tetapi
  server tidak menegakkannya.
- `202 Accepted` / `PendingChangeDto` (`response.rs:94`) tidak pernah dihasilkan; adapter
  (`adapter.ts:302-327`) sudah menangani `202`, tetapi tidak ada backend yang mengirimnya.
  → Persetujuan CRUD berjenjang di `/roles` (tab "Persetujuan CRUD") **tidak berpengaruh**.

---

### 5.4 Portal siswa & wali menunjuk rute staf (temuan terpisah)

`lib/app/portalRoutes.ts` memetakan mayoritas menu portal ke tampilan modul staf:
19 dari 20 menu Ruang Pengajar, 15 dari 20 menu Portal Siswa, dan 10 dari 12 menu Portal Wali
menunjuk `/api/v1/<modul>` (rute staf), bukan `/api/v1/portal/*`.

Backend memasang rute itu dengan `RouteAudience::Staff`, dan
`RouteAudience::Staff.admits` (`middleware.rs:373-381`) **menolak** `ContextScopeType::Student`
dan `Guardian`. Akibatnya menu seperti `/student/tagihan`, `/student/jadwal`,
`/student/tahfidz`, `/guardian/izin`, `/guardian/sambang` menghasilkan `403 ROLE_NOT_ALLOWED`
bagi pengguna portal. Yang benar-benar memakai rute portal hanya 8 menu
(`/student/nilai|ibadah|khs|ujian|kompetensi`, `/guardian/nilai|ibadah`, `/teacher/slip-gaji`).

Ini bukan sekadar "tampilan kosong": menu tampil lalu gagal. Portal butuh endpoint
`/portal/*` untuk setiap data milik sendiri (jadwal, tagihan, izin, setoran, kartu, surat),
atau rute staf harus membaca identitas token untuk konteks portal — keputusan arsitektur
yang belum diambil.

---

## 6. Akar Masalah Tingkat 5 — Kontrak Daftar Tidak Dipakai

- `ListQuery` (`postren-shared/src/response.rs:71`) menyediakan `q, sort, dir, archived, cursor, limit`
  — **tidak dipakai** satu pun handler modul.
- Hanya **28 GET** menerima parameter query; **125 GET** tidak menerima apa pun (limit keras 200–500).
- `q` hanya didukung 1 handler (`mod-academic` list_report_periods); pencarian "Cari…" di UI
  memfilter **baris yang sudah diambil** (maks. 200), bukan server.
- Paginasi keyset hanya ada di 4 respons (`bentuk page`); 137 respons mengembalikan daftar penuh.
- 70 GET mengembalikan `*_id` **tanpa nama relasi** — daftar menampilkan UUID mentah.
  Contoh: `/invoicing → student_id`, `/boarding/tahfidz → student_id`,
  `/academic/schedules → period_id, study_group_id, employee_id`.

---

## 7. Akar Masalah Tingkat 6 — Komponen dan Desain

### 7.1 Komponen baku belum dibangun

Standar §3 menetapkan 20 komponen di `@postren/ui`; yang ada: `EmptyState`, `LoadingState`,
`ErrorState`, `ContextSwitcher` (4). `DataTable`, `FilterBar`, `SearchBox`, `EntityPicker`,
`FormField`, `MoneyInput`, `DateInput`, `StatusBadge`, `ConfirmDialog`, `Drawer`, `Timeline`,
`FileUploader`, `ApprovalPanel`, `ImportWizard`, `ExportMenu`, `BulkActionBar`, `Notice` **belum**.
Implementasi fungsionalnya ada di `lib/demo/ui/…` tetapi terikat store demo
(`EntityPicker` memakai `db.svelte`, `FieldInput` memakai `demo.showTargets`), sehingga tidak
bisa dipakai langsung oleh UI nyata tanpa diekstrak.

### 7.2 Tampilan "tidak jelas" — penyebab konkret

1. Kolom daftar menampilkan `*_id` (UUID) alih-alih nama — §6.
2. Nilai uang `*_minor` ditampilkan sebagai angka mentah (PortalList memformat, DynamicModuleView tidak).
3. Tanggal ISO mentah (`2026-07-01T00:00:00Z`), bukan `11 Des 2026`.
4. Status hanya badge untuk kolom bernama `status`; label enum lainnya mentah.
5. Form tanpa label bagian, tanpa `*` wajib yang konsisten (hanya `required` HTML), tanpa hint.
6. 38 tampilan `custom` dirender sebagai daftar generik `readonly` dengan judul asli
   (mis. "Kasir", "Kanban", "Buku nilai") → isi tidak sesuai judul.
7. `ModuleHome` menampilkan 199 layar tanpa penanda mana yang belum punya backend.

---

## 8. Temuan Lintas Modul (ringkas per lapisan)

| Lapisan | Kondisi | Bukti |
|---|---|---|
| Migrasi & tabel | 72 migrasi aktif s.d. `000045`; 80 `FORCE RLS`; tabel "target" di frontend **sudah ada** di migrasi | `backend/migrations/*`, §9 |
| Skema frontend | `schema.generated.ts` (dari 35 modul) + `schema.targets.ts` (58 tabel target) — daftar target **kedaluwarsa** | `.audit/final2.json` |
| Endpoint baca | 176 GET; 28 ber-query; 4 ber-paginasi; 70 tanpa nama relasi | `endpoint-methods` |
| Endpoint tulis | 220 POST; PATCH 4; DELETE 3; guard 192/192; audit gateway 192/192 | `endpoint_guards.json` |
| Endpoint aksi | 77 POST aksi (`/decide`, `/pay`, `/status`, …) | `route_methods.json` |
| Endpoint massal | impor 1 (`/students/import`), bulk 0, ekspor 0 | `real_routes.json` |
| Izin baca | 147/176 GET tanpa `*Read` | `_read_guards.py` |
| Izin fitur/approval CRUD | fungsi ada, tidak dipanggil, 202 tidak dipancarkan | `rbac.rs:420,450`; `response.rs:94` |
| UI nyata | 199 view; form eksplisit 15; filter/search/sort 0 dipakai; aksi alur 0 | §0, §5 |
| Portal | 44 menu → 42 tampilan staf (ditolak `RouteAudience::Staff`), 8 `/portal/*`, 2 notifikasi/profil | §5.4, `portalRoutes.ts` |

---

## 9. Koreksi Terhadap Asumsi Awal (penting agar resep benar)

Asumsi "tabel target belum ada di DB" **salah sebagian**. Pemeriksaan `CREATE TABLE` di migrasi:
`core_guardianships, edu_academic_years, edu_subjects, edu_rooms, edu_calendar_events,
edu_promotion_batches, ppdb_waves, ppdb_applications, stu_transfers, pos_products/outlets/shifts,
pst_halaqahs/kitabs/violations/visits, ltr_templates/requests/incoming/dispositions, lms_submissions,
pt_courses/class_offerings, crs_programs/batches/enrollments, bk_programs/requests,
edu_schedule_substitutions, grd_remedial_logs, mod_wallet_transactions, mod_savings,
mod_asset_tickets/loans, cms_pages, cbt_exam_sessions, lib_book_copies, jrn_issues`
— **semuanya ada** di migrasi (18–45). Yang hilang adalah **endpoint** dan **pemetaan UI**, bukan tabel.
`frontend/apps/web/src/lib/demo/data/schema.targets.ts` masih menandai 58 tabel sebagai "target"
sehingga generator skema UI tidak memuatnya sebagai tabel nyata; daftar itu perlu diregenerasi.

---

## 10. Rencana Perbaikan Bertingkat (resep, belum dieksekusi)

### Fase A — Fondasi UI (wajib sebelum modul apa pun)
1. Ekstrak `EntityPicker`, `FieldInput`, `FormSections`, `MoneyInput`, `DataTable` dari `lib/demo/ui`
   ke `@postren/ui`, lepaskan ketergantungan store demo (inject fetcher + opsi via props).
2. Lengkapi `FieldDef` dari skema: `kind` (select/entity/money/date/switch/file/textarea),
   `ref`, `options`, `min/max`, `required`, `pattern`. Pakai `columnsBy`/`form` yang sudah ada.
3. Tulis renderer form yang memakai `FieldInput` (bukan `<input type="text">`),
   konversi tipe (`i64` untuk uang sen, `Uuid`, `bool`, `date`) sebelum kirim.
4. Tambah validasi klien Zod di `@postren/schemas` untuk tiap modul; tampilkan `field_errors` server
   ke field yang tepat.

### Fase B — Membuka endpoint tulis (backend)
5. Standarkan PATCH `/{id}` untuk seluruh entitas master (dengan guard + scope + audit + status terlarang),
   DELETE hanya draft, dan endpoint `/archive`/`/restore`.
6. Tambah `PATCH`/`DELETE` untuk relasi anak yang dibuat lewat induk
   (`savings`, `tickets`, `loans`, `substitutions`, `copies`, `sessions`, `issues`, `pages`, `blocks`).
7. Isi rute yang hilang di §4.1 (atau petakan layar ke induk, bukan membuat endpoint semu).

### Fase C — Aksi, detail, dan alur kerja
8. Halaman detail `/{id}` + tab Ringkasan/Relasi/Riwayat untuk 4 rute yang sudah punya GET item;
   tambah `GET /{id}` untuk entitas utama.
9. Tombol aksi kontekstual sesuai status (Ajukan, Setujui, Tolak, Bayar, Void, Aktifkan, Terbitkan,
   Kembalikan, Pinjam) yang memanggil 77 rute aksi; konfirmasi + alasan wajib untuk Tolak/Batalkan.
10. Impor (perluas endpoint ke 18 entitas), ekspor (CSV/XLSX/PDF), aksi massal (`/bulk`).

### Fase D — Izin dan kontrak
11. Panggil `require_feature_action` + `check_feature_override` di handler tulis; pancarkan
    `202 PendingChange` dari `matching_approval_policy`.
12. Pasang `*Read` pada 147 GET; masking NIK/saldo di server.
13. Bangun endpoint `/portal/*` untuk menu portal yang kini menunjuk rute staf
    (jadwal, tagihan anak, izin, setoran, kartu, surat) — §5.4.
14. Sambungkan `ListQuery` (q/sort/filter/cursor); perbaiki query GET agar menyertakan nama relasi
    (JOIN) — 70 endpoint.

### Fase E — UX dan konsistensi
15. Gabungkan `columnsBy`/`form` ke daftar+form nyata; format uang/tanggal/enum/nama relasi.
16. Sembunyikan menu berdasarkan izin efektif; ganti 38 layar `custom` dengan layar khusus atau
    tandai eksplisit "belum tersedia".
17. Regenerasi `schema.targets.ts`/`schema.generated.ts` dari migrasi terkini (koreksi §9).

---

## 11. Matriks per Modul (diukur dari kode)

Kolom: `view` tampilan non-hidden; `form` = form eksplisit di konfigurasi; `FK` = field relasi
yang tampil sebagai teks; `uang`/`tgl`/`enum` = field yang mestinya komponen khusus tetapi
dirender `<input type="text">`; `GET/POST/PATCH/DELETE hilang` = tombol/menu tampil tetapi
endpoint tidak ada; `404` = tampilan memanggil URL yang tidak terdaftar.

| Modul | view | form eksplisit | FK teks | uang teks | tgl teks | enum teks | GET hilang | POST hilang | PATCH hilang | DELETE hilang | URL 404 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| academic | 48 | **0** | 17 | 0 | 10 | 9 | 9 | 8 | 32 | 32 | 9 |
| accounting | 4 | 1 | 0 | 1 | 0 | 1 | 0 | 0 | 3 | 3 | 0 |
| appraisals | 2 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 2 | 2 | 0 |
| approvals | 3 | 0 | 1 | 1 | 1 | 1 | 0 | 0 | 1 | 1 | 0 |
| assets | 3 | 1 | 2 | 1 | 4 | 1 | 2 | 2 | 3 | 3 | 2 |
| attendance | 2 | 1 | 0 | 0 | 2 | 2 | 0 | 0 | 1 | 1 | 0 |
| blog | 2 | 1 | 3 | 0 | 0 | 0 | 2 | 2 | 2 | 2 | 2 |
| boarding | 13 | 0 | 5 | 0 | 6 | 3 | 2 | 2 | 10 | 10 | 2 |
| cbt | 4 | 0 | 4 | 0 | 2 | 4 | 1 | 1 | 3 | 3 | 1 |
| counseling | 13 | 0 | 5 | 0 | 3 | 4 | 4 | 4 | 11 | 11 | 4 |
| courses | 11 | 1 | 0 | 0 | 0 | 0 | 4 | 3 | 8 | 7 | 4 |
| elearning | 3 | 0 | 2 | 0 | 1 | 1 | 1 | 1 | 2 | 2 | 1 |
| employees | 5 | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 4 | 4 | 0 |
| expenses | 1 | 1 | 1 | 1 | 0 | 0 | 0 | 0 | 1 | 1 | 0 |
| id_cards | 4 | 0 | 0 | 0 | 3 | 1 | 1 | 0 | 1 | 1 | 0 |
| industry | 4 | 0 | 3 | 0 | 6 | 2 | 1 | 1 | 4 | 4 | 1 |
| inventory | 3 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 2 | 0 |
| invoicing | 4 | 1 | 4 | 3 | 2 | 3 | 2 | 0 | 1 | 1 | 2 |
| journal | 4 | 0 | 2 | 0 | 2 | 1 | 1 | 1 | 3 | 3 | 1 |
| letters | 6 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 5 | 5 | 0 |
| library | 5 | 0 | 3 | 1 | 3 | 2 | 1 | 1 | 3 | 3 | 1 |
| lppm_activities | 4 | 0 | 1 | 0 | 2 | 4 | 3 | 3 | 3 | 3 | 3 |
| payroll | 2 | 0 | 2 | 4 | 1 | 1 | 0 | 0 | 1 | 1 | 0 |
| pddikti_connector | 4 | 0 | 1 | 0 | 1 | 3 | 0 | 0 | 2 | 2 | 0 |
| pos | 11 | 0 | 0 | 1 | 2 | 1 | 4 | 4 | 7 | 7 | 4 |
| quality_assurance | 5 | 0 | 3 | 0 | 5 | 6 | 0 | 0 | 5 | 5 | 0 |
| recruitment | 2 | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 1 | 1 | 0 |
| repository | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 1 | 1 | 0 |
| sign | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 1 | 0 |
| student_affairs | 5 | 0 | 3 | 0 | 4 | 3 | 0 | 0 | 5 | 5 | 0 |
| students | 6 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 3 | 4 | 0 |
| teaching_modules | 2 | 0 | 1 | 0 | 0 | 1 | 0 | 0 | 1 | 1 | 0 |
| time_off | 4 | 1 | 3 | 0 | 4 | 1 | 1 | 0 | 2 | 2 | 1 |
| wallet | 6 | 1 | 6 | 6 | 4 | 3 | 4 | 1 | 2 | 2 | 4 |
| website | 2 | 0 | 1 | 0 | 1 | 3 | 1 | 1 | 2 | 2 | 1 |
| **TOTAL** | **199** | **15** | **76** | **19** | **72** | **63** | **44** | **35** | **138** | **138** | **43** |

Catatan cara hitung (satu tampilan bisa masuk beberapa kolom):
- `GET hilang` (44) = 43 tampilan yang URL daftarnya tidak terdaftar + 1 tampilan dengan rute
  hanya POST (`id_cards/templat`).
- `POST hilang` (35) = 30 tampilan tanpa entri adapter (URL jatuh ke `/<modul>/<tabel>`) +
  5 tampilan dengan prefix salah (`blog/*`, `lppm/*`).
- `PATCH/DELETE hilang` (138 dari 139 tampilan yang bisa ditulis) = **seluruh** tampilan kecuali
  `students/ppdb-pendaftar`; hanya `academic/report-periods` dan `wallet/{id}/limit` yang
  punya PATCH di backend, dan tidak satu pun dipetakan ke tampilan generik yang memakainya.
- Total 139 tampilan yang bisa ditulis = 161 generik − 22 `readonly`/`READ_ONLY_TABLES`.

---

## 12. Optimalisasi (temuan terukur)

### 12.1 Bobot unduhan: data seed demo ikut ke halaman nyata

`lib/app/adapter.ts` mengimpor `* as demoApi from "../demo/data/api"`, dan modul itu
mengimpor rantai penuh: `data/db.svelte` → `data/seed` (+ `seed/foundation`, `seed/crossUnit`,
`seed/stai`, dst., total ±286 KB sumber) → `state/demo.svelte` → `modules/fields` → `registry`.

Bukti dari build produksi (`bunx vite build`, 2026-12-14):

```
build/server/nodes/124.js  → entries/pages/modules/_code_/_view_/_page.svelte.js
                           → mengimpor chunks/BBnzHA0y.js
chunks/BBnzHA0y.js         → 207.516 byte (74 KB gzip), berisi 102 unit_id demo,
                              nama sekolah, mapel, buku, dsb.
```

Artinya setiap kunjungan ke `/modules/<kode>/<tampilan>` mengunduh data contoh demo.
Total JS client 2,18 MB (246 berkas), dengan chunk terbesar 270 KB (node 22 = layout demo)
dan 207 KB (seed yang dipakai lintas halaman). Perbaikan: pisahkan `DataAdapter` demo dari
tipe/kontrak (`demo/core/types`, `demo/data/api` hanya untuk `/demo`), dan beri UI nyata
adapter HTTP yang tidak mengimpor `db.svelte`/`seed`.

### 12.2 Query: batas keras menggantikan paginasi

- 64 query `LIMIT 200`, 22 `LIMIT 300`, 17 `LIMIT 500`, 7 `LIMIT 1000`, 18 `LIMIT 100`.
- 125 dari 153 GET tidak menerima parameter; pencarian hanya di klien atas ≤200 baris.
- 4 endpoint ber-paginasi keyset; 137 mengembalikan daftar penuh.
Dampak: daftar besar terpotong diam-diam tanpa penanda "ada N lagi", dan pencarian server tidak
mungkin. Perbaikan: sambungkan `ListQuery` + `KeysetPageMeta` yang sudah ada di `postren-shared`.

### 12.3 N+1 dan nama relasi

70 GET mengembalikan `*_id` tanpa nama. Untuk menemukan nama, UI harus memanggil endpoint
induk per baris (mis. `EntityPicker` demo memakai indeks memori; versi nyata akan N+1).
Perbaikan: JOIN nama/kode di query daftar (satu query), atau endpoint `/lookups` batch.

### 12.4 Dashboard memuat 10 daftar penuh sekaligus

`routes/+page.svelte` menjalankan `fetchList` untuk students, ppdb-applications, employees,
invoicing, wallet, approvals, letters/requests, time_off, audit-logs, dan institutions
(paling banyak 200–1000 baris masing-masing) lalu menghitung di klien. Setiap muat beranda
= 10 permintaan daftar penuh. Perbaikan: endpoint ringkasan/agregat (`/dashboard/summary`)
yang mengembalikan angka, bukan baris.

### 12.5 Duplikasi komponen

`FieldInput`, `EntityPicker`, `MoneyInput`, `DataTable`, dll. ada di `lib/demo/ui` dan
dipakai halaman demo; UI nyata menulis ulang tabel + input sendiri di `DynamicModuleView`.
Dua implementasi untuk hal yang sama (dan yang nyata lebih miskin fitur). Perbaikan:
ekstrak sekali ke `@postren/ui`, pakai di kedua tempat.

### 12.6 Izin dicek setelah data diambil

`DynamicModuleView` selalu mengambil daftar lebih dulu (tanpa menyaring izin), baru server
menolak. Sidebar menampilkan 199 layar tanpa memeriksa `view.read`, sehingga pengguna membuka
menu yang pasti 403. Perbaikan: hitung izin efektif di `LiveShell`/`liveNav` dari
`GET /auth/me` (perlu menambah `permissions` di `MeResponse` — `auth/mod.rs:89-100`
saat ini hanya mengirim `enabled_modules`, tanpa izin efektif).

---

## 13. Alat Ukur dan Data yang Dibuat (dapat diulang)

```
python tools/analysis/real_routes.py            # rute modul + inti (nest/merge aware)
python tools/analysis/_routes_methods.py        # rute + metode HTTP -> out/route_methods.json
python tools/analysis/_ui_endpoint_matrix.py    # URL yang dipanggil setiap view vs rute nyata
python tools/analysis/_form_mismatch.py         # field form UI vs DTO tulis API
python tools/analysis/_form_compat.py           # tipe DTO (string vs skalar vs vec)
python tools/analysis/_read_guards.py           # handler GET tanpa require_permission
python tools/analysis/_config_coverage.py       # form/override/FK/enum/uang per modul
python tools/analysis/_module_table.py          # matriks per modul (bagian 11)
```

Konfigurasi 199 tampilan diekstrak dari kode (bukan dokumentasi) ke
`tools/analysis/out/ui_audit/` (`final.json`, `views2.json`, `forms.json`).
Keluaran ini dipakai `_module_table.py`, `_form_mismatch.py`, dan `_ui_endpoint_matrix.py`,
jadi jalankan ulang generator views bila konfigurasi `lib/demo/modules/*.ts` berubah.
Skrip `_*.py` dapat dipromosikan menjadi gerbang CI (mis. gagal bila ada tampilan yang
memanggil endpoint tidak terdaftar, atau field FK dirender sebagai teks) setelah fase A–B selesai.
