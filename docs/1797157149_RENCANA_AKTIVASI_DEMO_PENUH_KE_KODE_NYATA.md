# Rencana & Task Detail Aktivasi Penuh Fitur `/demo` ke Kode Nyata

## Informasi Task
- ID: 1797157149
- WP: Lintas WP (jembatan eksekusi `WP-3.3`, `WP-3.5`, `WP-5.1`, `WP-8.1..8.4`, `WP-10.1..10.3` + seluruh fitur tambahan pemilik di `/demo`)
- Tugas terkait: T-010..T-023, T-030..T-035, T-080..T-082, T-101..T-102, T-110..T-113, T-260..T-264
- Rujukan demo: `1796941466`, `1796977994`, `1797064394`, `1797071216`, `1797098396`, `1797098600`, `1797098700`, `1797098900`, `1797152614`
- Status: TODO (dokumen rincian task siap eksekusi)
- Dibuat: 2026-12-13T17:19:09+07:00
- Agent/Pengembang: AI agent

---

## 1. Deskripsi Permasalahan & Angka Kesenjangan Terverifikasi

Saat ini `/demo` (`frontend/apps/web/src/lib/demo/`) sudah mewujudkan seluruh kebutuhan pemilik dari hulu ke hilir (8 lembaga contoh lintas 5 kategori termasuk Diniyah PDF/SPM/MDT, kalender Hijriah, RBAC peran kustom, akses fitur per layar, persetujuan CRUD berjenjang, berkas pribadi, penomoran NIY & nomor induk lembaga, 35 modul, 38 tampilan khusus, serta 4 area peran + situs publik), tetapi berjalan di atas penyimpanan memori peramban (`db.svelte.ts` + `localStorage`).

Audit langsung terhadap kode (`schema.ts`, `backend/migrations/*`, `postren-core`, `module_routes.rs`, dan `apps/web/src/routes/*`) menunjukkan selisih tepat yang harus ditutup agar seluruh fitur `/demo` aktif penuh di aplikasi nyata:

| Lapisan | Kondisi Kode Nyata Saat Ini | Target Penuh Setara `/demo` | Selisih Terukur |
|---|---|---|---|
| **Modul Backend** | 33 crate `mod-*` (34 entri `MODULE_META` + rute di `module_routes.rs`) | 35 modul aktif (termasuk `courses` untuk LKP/kursus) | **+1 crate modul baru** (`mod-courses`) |
| **Tabel Database** | 154 tabel nyata (migrasi s.d. `20261210000024_report_periods.sql`) | 207 tabel di `SCHEMA` demo + 5 tabel RBAC/kebijakan/setelan | **+72 tabel baru** ber-RLS (`67` tabel `target: true` di `SCHEMA` + `5` tabel RBAC/setelan) |
| **Kolom & Enum Tabel Lama** | Skema dasar fase 1â€“2 | Kolom bisnis tambahan & enum status ber-`CHECK` | **+83 kolom target pada 27 tabel** + **5 `CHECK` status** (`STATUS_ENUMS`) |
| **RBAC & Persetujuan** | 13 `Permission`, peran statis di `ROLE_GRANTS`, outbox approval untuk 5 entitas spesifik | Peran kustom, akses `view/create/edit/delete` per layar (`modul/tampilan`), approval CRUD berjenjang untuk fitur apa pun | **+4 `Permission`**, **+6 peran staf/toko**, pengetatan `CASHIER`, engine RBAC & CRUD approval dinamis |
| **Layar Modul Admin Web** | `routes/modules/[code]/+page.svelte` hardcode 18 modul CRUD sederhana + `/rapor` | 35 modul lengkap (daftar/detail/form ber-skema, 38 custom views, tab relasi anak, impor CSV dry-run, aksi massal) | **+17 modul tanpa layar** + **37 custom views** (selain `/rapor`) |
| **Halaman Admin Inti** | `apps`, `domain`, `onboarding`, `operasional`, `pengguna`, `server`, `setup` | + `ruang-kerja`, `peran` (4 tab), `penomoran`, `audit`, `notifikasi`, `pengaturan`, `profil`, switch lembaga | **+7 halaman admin inti** + `UnitSwitcher` nyata |
| **Ruang Guru & Portal** | Belum ada rute nyata | Ruang Guru (28 rute), Portal Siswa (26 rute), Portal Wali (17 rute), Publik (9 rute) | **+80 rute peran & publik** terhubung ke `/api/v1/*` & `/api/v1/portal/*` |

### Prinsip Kunci Agar Tidak Menulis Ulang UI (Zero-Rewrite Cutover)
UI di `frontend/apps/web/src/lib/demo/` **sudah dirancang sejak awal** dengan satu batas sambungan (*adapter seam*) di `lib/demo/data/api.ts` (`listRows`, `getRow`, `createRow`, `updateRow`, `deleteRow`, `archiveRow`, `runAction`, `bulkAction`, `importRows`) dan `state/query.svelte.ts` (`createQuery` sudah menerima nilai sinkron **maupun `Promise`**). Komponen UI tersebut sudah lulus uji SSR 3.589 halaman dan responsif 360/390/768 px.

Karena itu, aktivasi ke kode nyata **dilarang menduplikasi atau menulis ulang komponen Svelte dari nol**. Komponen bersama diekstrak/dipakai langsung oleh rute nyata dengan mengganti implementasi adapter data dari `MemoryDemoAdapter` (tetap dipakai `/demo`) ke `HttpApiAdapter` (memanggil `/api/v1/*` melalui `PostrenClient`).

---

## 2. Aturan Keras Eksekusi (Berlaku untuk Seluruh Task `ACT-01`..`ACT-32`)

1. **Migrasi Expand-Only**: Jangan pernah mengedit migrasi `<= 20261210000024_report_periods.sql`. Semua migrasi baru dimulai dari `20261210000025_...`.
2. **Isolasi Tenant & FORCE RLS**: Setiap tabel baru yang memiliki `scope_type` & `scope_id` wajib mengaktifkan `ENABLE ROW LEVEL SECURITY`, `FORCE ROW LEVEL SECURITY`, policy `postren_scope_allowed(scope_type, scope_id)`, serta `GRANT SELECT, INSERT, UPDATE, DELETE ON ... TO postren_app`. Tabel anak tanpa kolom `scope_id` wajib memiliki policy RLS berbasis `EXISTS` ke tabel induknya atau menyertakan `scope_type`/`scope_id` terdenormalisasi.
3. **Keamanan Endpoint Tulis (GUIDELINE Â§5)**:
   - Wajib memiliki `require_permission` **dan** pemeriksaan izin fitur (`require_feature_action(auth, "modul/tampilan", Action)`).
   - Scope selalu diambil dari token (`auth.active_module_scope()`), **tidak pernah** dari body atau query `?lembaga=`.
   - Token berskala `FOUNDATION` (mode "Semua lembaga" Admin Yayasan) **ditolak** melakukan CRUD langsung pada baris milik lembaga (`422 UNIT_REQUIRED` / `403 OUT_OF_SCOPE`), kecuali endpoint alur kerja lintas lembaga yang eksplisit (persetujuan, penerimaan mutasi).
   - Selalu dijalankan dalam transaksi tenant (`begin_tenant_tx`) dan tercatat audit melalui `module_guard` (`python tools/analysis/check_endpoint_guards.py` wajib lulus 100%).
4. **Uang & Angka**: Seluruh nilai uang memakai `BIGINT` satuan terkecil (`*_minor`), tanpa `FLOAT`/`f64`.
5. **Gate Verifikasi Wajib per Fase**:
   - Backend: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `APP_MODE=migrate cargo run --quiet --bin postren-server`.
   - Analisis: `python tools/analysis/inventory.py`, `python tools/analysis/fkscan.py`, `python tools/analysis/check_plan.py`.
   - Frontend: `bun run check-types && bun run build` (jangan menjalankan `bun run check`).

---

## 3. Daftar Lengkap Skema Database yang Harus Dibuat

### 3.1 Tabel Baru (72 Tabel)
- **Inti & RBAC (9 tabel)**:
  1. `core_number_formats` (pola nomor induk & surat per yayasan/lembaga)
  2. `core_person_documents` (berkas `PHOTO`, `KTP`, `KK`, `AKTA_LAHIR`, `IJAZAH` per `person_id` + status verifikasi)
  3. `core_notifications` (notifikasi per `user_id` / `audience` / `role_code` + `read_at`)
  4. `core_announcements` (pengumuman per `scope_id` & `audience`)
  5. `core_settings` (setelan operasional per yayasan/lembaga)
  6. `core_custom_roles` (peran kustom per yayasan/lembaga)
  7. `core_custom_role_permissions` (daftar `Permission` milik peran kustom)
  8. `core_role_feature_grants` (override `can_view`, `can_create`, `can_edit`, `can_delete` per `role_code` Ã— `feature_key`)
  9. `mod_approval_policies` (kebijakan persetujuan CRUD berjenjang per `feature_key` atau `*`, daftar aksi, dan urutan `approver_roles`)
- **Akademik Sekolah, Diniyah, & PT (`academic` / `higher_ed` â€” 19 tabel)**:
  - Pengaturan: `edu_academic_years`, `edu_subjects`, `edu_teaching_assignments`, `edu_time_slots`, `edu_rooms`, `edu_calendar_events`
  - Penilaian Merdeka: `grd_learning_objectives`, `rpt_cocurricular`, `rpt_extracurricular_grades`
  - Kenaikan & Kelulusan: `edu_promotion_batches`, `edu_promotion_items`
  - SIAKAD PT: `pt_courses`, `pt_class_offerings`, `pt_krs_items`, `pt_grades`, `pt_student_semesters`, `pt_academic_leaves`, `pt_ceremonies`, `pt_tracer_studies`
- **Siswa & PPDB (`students` â€” 3 tabel)**: `ppdb_waves`, `ppdb_applications`, `stu_transfers`
- **Pegawai (`employees` â€” 3 tabel)**: `hr_positions`, `hr_position_assignments`, `hr_transfers`
- **Persuratan (`letters` â€” 4 tabel)**: `ltr_templates`, `ltr_requests`, `ltr_incoming`, `ltr_dispositions`
- **Toko / Koperasi (`pos` â€” 8 tabel)**: `pos_outlets`, `pos_categories`, `pos_products`, `pos_suppliers`, `pos_purchases`, `pos_purchase_items`, `pos_stock_moves`, `pos_shifts`
- **Bimbingan Konseling (`counseling` â€” 6 tabel)**: `bk_programs`, `bk_classical_services`, `bk_referrals`, `bk_anecdotal_notes`, `bk_behavior_contracts`, `bk_requests`
- **Asrama & Pesantren (`boarding` â€” 9 tabel)**: `pst_halaqahs`, `pst_halaqah_members`, `pst_tahfidz_exams`, `pst_kitabs`, `pst_kitab_progress`, `pst_prayer_attendance`, `pst_violations`, `pst_visits`, `pst_room_inspections`
- **LMS (`elearning` â€” 1 tabel)**: `lms_submissions`
- **Kursus / LKP (`courses` â€” 10 tabel)**: `crs_programs`, `crs_competency_units`, `crs_batches`, `crs_enrollments`, `crs_sessions`, `crs_session_attendance`, `crs_assessments`, `crs_certificates`, `crs_placements`, `crs_ratings`

### 3.2 Kolom Tambahan pada Tabel Eksisting (27 Tabel, 83 Kolom) & 5 `CHECK` Status
- `core_units`: `nsm`, `nspp`, `nsmd`, `diniyah_type` (`PDF|MDT|SPM`), `parent_unit_id`, `calendar` (`MASEHI|HIJRI`), `short_name`, perluas `category` memuat `DINIYAH`
- `core_persons`: `address`, `foundation_number` (unik per yayasan)
- `core_context_memberships`: `member_number`, `position_label`, `starts_on`, `ends_on`, `is_primary`
- `mod_approval_requests`: `feature_key`, `action` (`create|edit|delete`), `payload` (`JSONB`), `title`
- `mod_students`: `nisn`, `nis`, `gender`, `birth_place`, `religion`, `address`, `study_group_id`, `enrolled_on`, `enrollment_verified_at`, `enrollment_verified_by`, `boarding_status`, `study_program_id`, `entry_year`, `advisor_employee_id` + `CHECK` status
- `mod_employees`: `nip`, `nuptk`, `employment_type`, `phone`, `email`, `member_number`, `nidn`, `functional_position` + `CHECK` status
- `edu_academic_periods`: `academic_year_id`, `semester`
- `edu_schedules`: `subject_id`
- `grd_components`: `kind`, `objective_code`, `assessed_on`
- `grd_scores`: `mark`
- `pt_yudisium_graduations`: `ceremony_id`, `predicate`
- `edu_dorm_placements`: `status`; `edu_leave_permits`: `kind`; `edu_tahfidz_logs`: `kind`, `juz`, `halaqah_id`
- `bk_sessions`: `kind`, `field`, `topic`, `case_id`, `follow_up`; `bk_interest_assessments`: `assessed_on`, `summary`, `status`
- `mod_letters`: `status`, `template_id`, `recipient`, `classification_code`, `letter_date`; `mod_sign_documents`: `CHECK` status
- `mod_pos_sales`: `status`, `outlet_id`, `shift_id`, `buyer_name`; `mod_pos_sale_items`: `product_id`
- `mod_invoices`: `title`, `due_on`; `mod_journals`: `journal_date` + `CHECK` status
- `mod_attendance`: `check_out`, `note`, `schedule_id` + `CHECK` status
- `mod_appraisal_cycles`: `status`; `mod_appraisals`: `status`; `mod_asset_loans`: `status`; `lib_circulations`: `status`; `ind_pkl_daily_journals`: `status`

---

## 4. Rincian Paket Task Bertahap (`ACT-01` s.d. `ACT-32`)

### Fase 0 â€” Fondasi Adapter Frontend & Protokol API Standar
Tujuan: menyiapkan jalur sambungan tunggal agar seluruh halaman UI dapat beralih dari memori ke HTTP API modul demi modul tanpa menduplikasi komponen.

- [ ] **`ACT-01` â€” Abstraksi `DataAdapter` & `AppContext` di Web**
  - **Lokasi**: `frontend/apps/web/src/lib/demo/data/api.ts`, `state/demo.svelte.ts`, `state/auth.svelte.ts`, paket baru/folder `src/lib/app/`.
  - **Detail kerja**:
    1. Definisikan antarmuka `DataAdapter` dengan metode `listRows`, `getRow`, `createRow`, `updateRow`, `deleteRow`, `archiveRow`, `runAction`, `bulkAction`, `importRows`, serta operasi berkas pribadi & pengaturan RBAC.
    2. Bungkus logika memori yang ada saat ini ke `MemoryDemoAdapter` dan suntikkan melalui Svelte context di `routes/demo/+layout.svelte` (sehingga `/demo` tetap berfungsi 100% tanpa regresi).
    3. Buat `HttpApiAdapter` yang memetakan `ViewConfig.table` / `ViewConfig.module` ke endpoint REST `/api/v1/...`, menerjemahkan `ApiError` (`403`, `404`, `409`, `422` `fieldErrors`, `429`), dan mengenali respons `202 Accepted` sebagai `PendingChange`.
  - **Kriteria selesai**: `/demo` berjalan identik di atas `MemoryDemoAdapter`; `bun run check-types` hijau.

- [ ] **`ACT-02` â€” Helper Kontrak List, Aksi, Bulk, & Impor Dry-Run di `postren-shared` / `postren-core`**
  - **Lokasi**: `backend/crates/postren-shared/src/`, `backend/crates/postren-core/src/`.
  - **Detail kerja**:
    1. Sediakan extractor query standar `ListQuery` (`q`, `filters`, `sort`, `limit`, `cursor`, `archived`) dan pembungkus respons `ListResponse<T> { items, total, next_cursor, counts }` (hitungan per status untuk tab UI).
    2. Sediakan tipe respons tulis `WriteOutcome<T>`: `200/201` data langsung atau `202 Accepted` `{ pending: true, request, message }` ketika tertahan kebijakan persetujuan CRUD.
    3. Sediakan kerangka standar `POST .../bulk` (`BulkResult { succeeded, failed, errors }`) dan `POST .../import` (`dry_run: bool`, validasi baris demi baris + dukungan antrean approval `queued`).
  - **Kriteria selesai**: Unit test serialisasi & parser query lulus di `postren-shared`.

- [ ] **`ACT-03` â€” Konteks Sesi Nyata & Switch Lembaga (`HttpOnly` Cookie)**
  - **Lokasi**: `backend/crates/postren-core/src/auth/mod.rs`, `frontend/apps/web/src/lib/stores/session.svelte.ts`, `routes/api/[...path]/+server.ts`.
  - **Detail kerja**:
    1. Perluas `GET /api/v1/auth/me` agar mengembalikan profil akun, daftar penugasan lembaga aktif dari `core_context_memberships`, lembaga aktif saat ini, izin efektif (termasuk peran kustom & override fitur), serta daftar kode modul aktif pada lembaga tersebut.
    2. Buat `POST /api/v1/auth/switch-context` (`{ scope_type: "INSTITUTION" | "FOUNDATION", scope_id }`): verifikasi keanggotaan aktif pengguna di `core_context_memberships` (hanya `FOUNDATION_ADMIN` boleh memilih `FOUNDATION`), terbitkan JWT baru ke cookie `HttpOnly`, dan catat audit `CONTEXT_SWITCHED`.
  - **Kriteria selesai**: Uji integrasi switch lembaga menolak unit yang tidak ditugaskan (`403`) dan menerbitkan token ber-`scope_id` baru untuk unit yang sah.

---

### Fase 1 â€” Kernel Inti: Multi-Lembaga (Diniyah & Hijriah), Penomoran, Berkas Pribadi, & Notifikasi

- [ ] **`ACT-04` â€” Migrasi & API Identitas Lembaga (`DINIYAH` PDF/MDT/SPM, NSM/NSPP/NSMD, Kalender Hijriah)**
  - **Migrasi**: `20261210000025_core_units_diniyah_hijri.sql`.
  - **Lokasi**: `backend/crates/postren-core/src/org/mod.rs`, `packages/i18n-terms`.
  - **Detail kerja**:
    1. Tambah kolom `nsm`, `nspp`, `nsmd`, `diniyah_type`, `parent_unit_id`, `calendar`, `short_name` pada `core_units`; perbarui `CHECK (category IN ('FORMAL','PESANTREN','DINIYAH','NON_FORMAL','HIGHER_ED'))`.
    2. Tambah validasi domain di `POST/PATCH /api/v1/units` (dan `/workspace-options`): NPSN opsional; format identitas 6â€“20 karakter `[A-Z0-9]`; `diniyah_type IN ('PDF','SPM')` **wajib** memiliki `parent_unit_id` yang merujuk ke `core_units` berkategori `PESANTREN` di yayasan yang sama; `MDT` boleh mandiri.
    3. Tambah kolom `address` dan `foundation_number` pada `core_persons` (indeks unik parsial `WHERE foundation_number IS NOT NULL`).
  - **Kriteria selesai**: Uji integrasi menolak PDF/SPM tanpa induk pesantren (`422`) dan menerima lembaga dengan NSM/NSPP/NSMD tanpa NPSN.

- [ ] **`ACT-05` â€” Penugasan Akun Lintas Lembaga (`core_context_memberships`)**
  - **Migrasi**: `20261210000026_context_membership_details.sql`.
  - **Lokasi**: `backend/crates/postren-core/src/binding.rs`, `org/mod.rs`.
  - **Detail kerja**:
    1. Tambah kolom `member_number`, `position_label`, `starts_on`, `ends_on`, `is_primary` pada `core_context_memberships`.
    2. Buat endpoint admin `GET/POST/PATCH/DELETE /api/v1/users/{id}/memberships` (izin `MANAGE`) untuk menugaskan satu akun GTK/wali/siswa ke beberapa lembaga tanpa duplikasi akun atau `core_persons`.
  - **Kriteria selesai**: Satu akun guru dapat ditugaskan ke SMA + Pondok + PDF dan berpindah konteks lewat `switch-context`.

- [ ] **`ACT-06` â€” Mesin Format Penomoran & Penerbitan NIY / Nomor Induk Lembaga**
  - **Migrasi**: `20261210000027_core_number_formats.sql`.
  - **Lokasi**: `backend/crates/postren-core/src/numbering.rs` (modul inti baru).
  - **Detail kerja**:
    1. Buat tabel `core_number_formats` ber-RLS (`subject`, `pattern`, `reset_period`, `padding`, `next_value`, `description`, `UNIQUE (scope_id, subject)`).
    2. Implementasikan renderer token `{SEQ:n}`, `{SEQ}`, `{TAHUN}`, `{TAHUN_MASUK}`, `{YY}`, `{TAHUN_HIJRIAH}`, `{BULAN_ROMAWI}`, `{KLASIFIKASI}`, `{KODE_PRODI}`, `{PROGRAM}` dengan pengambilan nomor atomik (`UPDATE ... RETURNING` / `FOR UPDATE`) agar bebas bentrok konkuren.
    3. Sediakan endpoint `GET/POST/PATCH /api/v1/number-formats`, `POST /api/v1/number-formats/preview`, dan `POST /api/v1/number-formats/issue-missing` (menerbitkan NIY `core_persons.foundation_number` atau nomor induk yang masih kosong secara massal).
  - **Kriteria selesai**: Uji konkurensi 20 request paralel menghasilkan nomor urut unik tanpa celah ganda; NIY tidak berubah saat orang didaftarkan di lembaga kedua.

- [ ] **`ACT-07` â€” Berkas Pribadi (`PHOTO`, `KTP`, `KK`, `AKTA_LAHIR`, `IJAZAH`) & Object Storage**
  - **Migrasi**: `20261210000028_core_person_documents.sql`.
  - **Lokasi**: `backend/crates/postren-core/src/documents.rs` (baru), adapter storage lokal/S3-compatible.
  - **Detail kerja**:
    1. Buat tabel `core_person_documents` (`person_id`, `kind` CHECK 5 jenis, `file_key`, `file_name`, `mime_type`, `size_bytes`, `status` `PENDING|VERIFIED|REJECTED`, `verified_by`, `verified_at`, `note`, `UNIQUE (person_id, kind)`).
    2. Sediakan layanan penyimpanan berkas di luar kolom DB (direktori terisolasi di dev/self-hosted atau S3/MinIO via env, nama berkas acak UUID, verifikasi magic bytes MIME: foto `image/jpeg|png|webp` â‰¤ 2 MiB, dokumen `application/pdf|image/*` â‰¤ 5 MiB).
    3. Endpoint: `GET /api/v1/persons/{id}/documents`, `POST /api/v1/persons/{id}/documents` (multipart), `GET /api/v1/persons/{id}/documents/{doc_id}/download` (signed/authenticated stream, dipakai juga untuk avatar `PHOTO`), `PATCH .../{doc_id}/verify` (izin `APPROVE`: set `VERIFIED` atau `REJECTED` + catatan), `DELETE .../{doc_id}`.
    4. Aturan akses baca: pemilik (`owns_person`), wali dari siswa terkait (`guardian_of`), atau staf berizin (`HR_READ` / `ACADEMIC_READ` / `MANAGE`) dalam tenant yang sama.
  - **Kriteria selesai**: Uji unggah, unduh avatar, tolak tipe `.exe`/ukuran berlebih (`413`/`422`), verifikasi oleh `PRINCIPAL`, dan isolasi baca lintas tenant lulus.

- [ ] **`ACT-08` â€” Notifikasi per Peran, Pengumuman Lembaga, & Setelan (`core_notifications`, `core_announcements`, `core_settings`)**
  - **Migrasi**: `20261210000029_notifications_announcements_settings.sql`.
  - **Lokasi**: `backend/crates/postren-core/src/notifications.rs` (terhubung juga dengan `WP-3.5`).
  - **Detail kerja**:
    1. Buat `core_notifications` (mendukung target `user_id` spesifik **atau** kombinasi `scope_id` + `audience` + `role_code`), `core_announcements` (ber-RLS per `scope_id`), dan `core_settings` (JSONB tervalidasi per lembaga: kop surat, jam operasional, preferensi tampilan).
    2. Endpoint: `GET /api/v1/notifications`, `POST /api/v1/notifications/{id}/read`, `POST /api/v1/notifications/read-all`; `GET/POST/PATCH/DELETE /api/v1/announcements` (+ `GET /api/v1/portal/announcements` disaring otomatis ke lembaga siswa/anak wali); `GET/PUT /api/v1/settings`.
  - **Kriteria selesai**: Notifikasi bertarget `role_code = 'PRINCIPAL'` tidak bocor ke akun `STAFF` atau lembaga lain.

---

### Fase 2 â€” RBAC Dinamis, Akses Fitur per Layar, & Persetujuan CRUD Berjenjang

- [ ] **`ACT-09` â€” Perluasan `Permission` & Pemisahan Peran Staf / Kasir Toko**
  - **Lokasi**: `backend/crates/postren-core/src/permissions.rs`, `backend/crates/postren-shared/src/roles.rs`, `docs/system-analysis/04-roles-permissions-api.md`.
  - **Detail kerja**:
    1. Tambahkan 4 varian `Permission`: `LetterProcess` (`LETTER_PROCESS`), `StoreSell` (`STORE_SELL`), `StoreManage` (`STORE_MANAGE`), `AssetManage` (`ASSET_MANAGE`).
    2. Tambahkan 6 peran bawaan baru di `ROLE_SPECS` & `ROLE_GRANTS`: `STORE_MANAGER`, `OPERATOR`, `LIBRARIAN`, `FACILITY`, `MUSYRIF`, `HEALTH_OFFICER`.
    3. Perketat `CASHIER` / `KASIR` agar hanya memegang `[StoreSell, SelfService]` (cabut `FinanceRead`/`FinanceWrite` agar kasir toko tidak dapat membuka tagihan SPP atau jurnal akuntansi); tambahkan `LetterProcess` ke `STAFF`, `HR`, dan `PRINCIPAL`.
    4. Perbarui guard di `mod-pos`, `mod-letters`, `mod-assets`, `mod-inventory` serta tabel kanonik `04-roles-permissions-api.md` Â§4.0.
  - **Kriteria selesai**: `cargo test --workspace` (termasuk `role_grants_match_document` dan `backend/tests/authz`) lulus.

- [ ] **`ACT-10` â€” Peran Kustom & Matriks Akses Fitur (`view / create / edit / delete`)**
  - **Migrasi**: `20261210000030_custom_roles_and_feature_grants.sql`.
  - **Lokasi**: `backend/crates/postren-core/src/permissions.rs`, `middleware.rs`, endpoint `/api/v1/roles`.
  - **Detail kerja**:
    1. Buat tabel `core_custom_roles` (`id`, `scope_type`, `scope_id`, `code`, `label`, `description`, `is_active`, `UNIQUE (scope_id, code)`), `core_custom_role_permissions` (`role_id`, `permission`), dan `core_role_feature_grants` (`scope_type`, `scope_id`, `role_code`, `feature_key`, `can_view`, `can_create`, `can_edit`, `can_delete`, `UNIQUE (scope_id, role_code, feature_key)`).
    2. Resolusi izin di `AuthContext` menggabungkan peran bawaan/kustom + cache per tenant (diinvalidasi saat peran/akses diubah).
    3. Buat helper `require_feature_action(&tx, &auth, "modul/tampilan", FeatureAction)` yang memeriksa override eksplisit di `core_role_feature_grants` atau jatuh kembali ke turunan izin baca/tulis bawaan (identik dengan `featureActions()` di `lib/demo/core/permissions.ts`).
    4. Endpoint (izin `MANAGE`): `GET/POST/PATCH/DELETE /api/v1/roles` (tolak `DELETE` dengan `409 ROLE_IN_USE` bila masih dipakai di `core_users` atau `core_context_memberships`), `GET/PUT/DELETE /api/v1/roles/{code}/features`.
  - **Kriteria selesai**: Peran kustom baru dapat dibuat, diberi akses `view+create` tanpa `edit/delete` pada satu layar, ditugaskan ke pengguna, dan server menolak `PATCH/DELETE` pengguna tersebut dengan `403`.

- [ ] **`ACT-11` â€” Mesin Kebijakan Persetujuan CRUD Berjenjang & Handler Outbox Generik**
  - **Migrasi**: `20261210000031_crud_approval_policies.sql`.
  - **Lokasi**: `backend/crates/postren-core/src/outbox.rs`, `backend/crates/modules/mod-approvals/src/lib.rs`.
  - **Detail kerja**:
    1. Buat tabel `mod_approval_policies` (`scope_type`, `scope_id`, `feature_key` [`*` atau `modul/tampilan`], `actions` `TEXT[]`, `approver_roles` `TEXT[]`, `is_active`, `UNIQUE (scope_id, feature_key)`) dan tambah kolom `feature_key`, `action`, `payload` (`JSONB`), `title` pada `mod_approval_requests`.
    2. Buat endpoint `GET/POST/PATCH/DELETE /api/v1/approvals/policies` (izin `MANAGE`).
    3. Buat interseptor `maybe_queue_crud_approval(&mut tx, &auth, feature_key, action, entity_id, title, payload)`: bila kebijakan cocok dan pemohon **tidak** memegang `Permission::Approve`, validasi payload terlebih dahulu, simpan `mod_approval_requests` (`status = 'PENDING'`, `current_step = 1`), kirim notifikasi ke peran langkah 1, catat audit `CRUD_*_REQUESTED`, dan kembalikan `202 Accepted` (`PendingChange`) tanpa menyentuh tabel target.
    4. Perketat `POST /api/v1/approvals/{id}/decide`: hanya pengguna dengan `role_code` yang cocok dengan `approver_roles[current_step - 1]` (dan bukan pemohon sendiri â€” anti self-approval) yang boleh memutuskan. Jika belum langkah terakhir, naikkan `current_step` + kirim notifikasi ke peran berikutnya; jika langkah terakhir `APPROVED`, tulis event outbox.
    5. Tambahkan dispatcher outbox CRUD tervalidasi per tabel terdaftar (termasuk handler khusus `NEW_STUDENT` yang mengisi `mod_students.enrollment_verified_at/by` dan mengirim notifikasi balik ke pemohon).
  - **Kriteria selesai**: Uji integrasi 2 langkah (`STAFF` ubah data â†’ belum berubah di DB â†’ `PRINCIPAL` setujui langkah 1 â†’ peran lain tidak bisa setujui langkah 2 â†’ `FOUNDATION_ADMIN` setujui langkah 2 â†’ data berubah atomik + teraudit) lulus.

---

### Fase 3 â€” Buku Induk Siswa, PPDB, Mutasi, Pegawai/Jabatan, & Persuratan

- [ ] **`ACT-12` â€” Perluasan `mod-students`: Buku Induk Lengkap, PPDB Online, & Mutasi Lintas Lembaga**
  - **Migrasi**: `20261210000032_students_ppdb_transfers.sql`.
  - **Lokasi**: `backend/crates/modules/mod-students/src/lib.rs`.
  - **Detail kerja**:
    1. Tambah 14 kolom target pada `mod_students` + `CHECK` status; buat tabel `ppdb_waves`, `ppdb_applications`, dan `stu_transfers` ber-RLS.
    2. Integrasikan pembuatan siswa dengan direktori `core_persons` (cari/buat via NIK + terbitkan NIY & NIS/NIM otomatis lewat layanan penomoran `ACT-06`; bila staf tanpa `APPROVE`, jalankan alur verifikasi `NEW_STUDENT`).
    3. Endpoint PPDB: CRUD staf `/api/v1/students/ppdb-waves` & `/ppdb-applications`, aksi seleksi (`verify`, `test`, `accept`, `reject`, `enroll` â†’ konversi 1-klik menjadi `mod_students`), serta rute publik `GET /api/v1/public/ppdb/waves` & `POST /api/v1/public/ppdb/apply` (rate-limited).
    4. Endpoint Mutasi (`/api/v1/students/transfers`): dukung `OUT` (ubah status siswa `TRANSFERRED_OUT` + nonaktifkan membership unit asal), `IN`, dan `INTERNAL` lintas lembaga yayasan (pertahankan `person_id` & NIY, buat baris `mod_students` di lembaga tujuan dengan nomor induk baru saat diterima lembaga tujuan).
  - **Kriteria selesai**: Uji DB mutasi internal SMP â†’ SMA mempertahankan `person_id` & `foundation_number`, menerbitkan NIS SMA baru, dan lulus isolasi RLS.

- [ ] **`ACT-13` â€” Perluasan `mod-employees`: Jabatan, Penugasan Jabatan, & Mutasi/Rangkap GTK**
  - **Migrasi**: `20261210000033_employees_positions_transfers.sql`.
  - **Lokasi**: `backend/crates/modules/mod-employees/src/lib.rs`.
  - **Detail kerja**:
    1. Tambah 8 kolom target pada `mod_employees` + `CHECK` status; buat tabel `hr_positions`, `hr_position_assignments`, dan `hr_transfers` ber-RLS.
    2. Endpoint CRUD untuk jabatan & penugasan jabatan, tampilan agregasi pegawai lintas lembaga (untuk SDM Yayasan/`FOUNDATION_ADMIN`), serta alur persetujuan & penerapan `hr_transfers` (`MUTASI` pindah unit vs `TUGAS_TAMBAHAN` rangkap lembaga yang menambah `mod_employees` + `core_context_memberships` di unit tujuan).
  - **Kriteria selesai**: Uji integrasi tugas tambahan guru lintas lembaga menambah keanggotaan `core_context_memberships` secara atomik.

- [ ] **`ACT-14` â€” Perluasan `mod-letters` & `mod-sign`: Editor Templat, Ajuan Portal, Surat Masuk/Disposisi, & Verifikasi QR**
  - **Migrasi**: `20261210000034_letters_workflows_sign.sql`.
  - **Lokasi**: `backend/crates/modules/mod-letters/src/lib.rs`, `backend/crates/modules/mod-sign/src/lib.rs`.
  - **Detail kerja**:
    1. Tambah kolom target `mod_letters` & `CHECK` status `mod_sign_documents`; buat tabel `ltr_templates`, `ltr_requests`, `ltr_incoming`, `ltr_dispositions` ber-RLS.
    2. Endpoint editor surat: render merge variabel `{{nama}}`, `{{nomor_induk}}`, `{{kelas}}`, `{{tahun_ajaran}}`, tanggal surat otomatis mendukung format Hijriah bila `core_units.calendar = 'HIJRI'`, penomoran otomatis `LETTER`, serta pembangkitan PDF + segel SHA-256 ke `mod_sign_documents`.
    3. Endpoint portal swalayan (`GET/POST /api/v1/portal/letter-requests`) agar siswa, wali, dan guru dapat mengajukan surat dari templat `requestable = true`.
    4. Pasang rute publik verifikasi tanda tangan elektronik `GET /api/v1/public/sign/verify/{sha256_or_id}` (menutup celah GUIDELINE Â§7.5).
  - **Kriteria selesai**: Ajuan surat dari portal siswa â†’ diproses TU (`LETTER_PROCESS`) â†’ ditandatangani Kepala (`APPROVE`) â†’ menghasilkan dokumen ber-hash yang terverifikasi `200` di endpoint publik.

- [ ] **`ACT-15` â€” Penyempurnaan `mod-attendance`, `mod-appraisals`, & `mod-id-cards`**
  - **Migrasi**: `20261210000035_attendance_appraisals_cards_cols.sql`.
  - **Lokasi**: `mod-attendance`, `mod-appraisals`, `mod-id-cards`.
  - **Detail kerja**:
    1. Tambah kolom target `mod_attendance` (`check_out`, `note`, `schedule_id` + `CHECK` status), `mod_appraisal_cycles.status`, `mod_appraisals.status`.
    2. Tambah endpoint rekap presensi bulanan (per rombel/pegawai), input presensi kelas massal oleh guru, serta endpoint konfigurasi desainer & cetak PDF/SVG kartu massal di `mod-id-cards` + endpoint E-Card portal (`/api/v1/portal/id-card`).
  - **Kriteria selesai**: Input presensi rombel massal idempoten per `(person_id, attendance_date, schedule_id)` dan tampil di rekap.

---

### Fase 4 â€” Akademik Sekolah & Diniyah, Buku Nilai Regulasi, & Kenaikan Kelas

- [ ] **`ACT-16` â€” Pengaturan Akademik, Beban Mengajar, & Kalender (Masehi + Hijriah)**
  - **Migrasi**: `20261210000036_academic_setup_tables.sql`.
  - **Lokasi**: `backend/crates/modules/mod-academic/src/lib.rs`.
  - **Detail kerja**:
    1. Buat tabel `edu_academic_years`, `edu_subjects`, `edu_teaching_assignments`, `edu_time_slots`, `edu_rooms`, `edu_calendar_events` ber-RLS; tambah `edu_academic_periods.{academic_year_id, semester}` & `edu_schedules.subject_id`.
    2. Endpoint CRUD keenam tabel, aktivasi semester tunggal per lembaga (`is_active = true` menonaktifkan periode lain dalam transaksi yang sama), kalkulasi rekap beban mengajar JP per guru (termasuk jam ekuivalen `hr_position_assignments`), deteksi bentrok ruang/guru pada jadwal pekanan, dan ringkasan kesiapan pergantian tahun ajaran.
  - **Kriteria selesai**: Aktivasi semester baru memastikan tepat 1 periode aktif per `scope_id`; jadwal bentrok guru/ruang pada slot yang sama ditolak `409`.

- [ ] **`ACT-17` â€” Buku Nilai Sesuai Regulasi & Integrasi Penuh Rapor**
  - **Migrasi**: `20261210000037_academic_merdeka_grading.sql`.
  - **Lokasi**: `backend/crates/modules/mod-academic/src/lib.rs`.
  - **Detail kerja**:
    1. Buat tabel `grd_learning_objectives`, `rpt_cocurricular`, `rpt_extracurricular_grades` ber-RLS; tambah `grd_components.{kind, objective_code, assessed_on}` dan `grd_scores.mark`.
    2. Implementasikan endpoint simpan nilai massal (grid kelas Ã— komponen), perhitungan nilai akhir sesuai `cur_curricula.framework_type` (Kurikulum Merdeka: formatif tidak masuk nilai rapor, bobot SLM 60% + SAS 40%, deskripsi capaian otomatis dari TP tertinggi/terendah & interval KKTP; Diniyah: predikat Mumtazâ€“Rasib), serta sinkronisasi nilai ke `rpt_cards` saat `rpt_report_periods` aktif (sekaligus izinkan pengosongan `study_group_id` pada `PATCH /academic/report-periods/{id}`).
    3. Endpoint cetak PDF rapor siswa lengkap (identitas lembaga dinamis NPSN/NSM/NSPP/NSMD, nilai mapel, kokurikuler, ekstrakurikuler, ketidakhadiran, tanda tangan wali kelas & kepala).
  - **Kriteria selesai**: Uji integrasi buku nilai Merdeka menghitung nilai akhir & deskripsi TP akurat serta menolak pengisian nilai di luar rentang tanggal `rpt_report_periods` yang `ACTIVE`.

- [ ] **`ACT-18` â€” Kenaikan Kelas & Kelulusan (`edu_promotion_batches`, `edu_promotion_items`)**
  - **Migrasi**: `20261210000038_academic_promotions.sql`.
  - **Lokasi**: `backend/crates/modules/mod-academic/src/lib.rs`.
  - **Detail kerja**:
    1. Buat tabel `edu_promotion_batches` & `edu_promotion_items` ber-RLS.
    2. Endpoint pembangkitan draf batch otomatis (menghitung rata-rata nilai, persentase kehadiran, jumlah mapel di bawah KKTP, dan rekomendasi `NAIK/TINGGAL/LULUS`), input usulan wali kelas, persetujuan Kepala (`APPROVE`), serta aksi `apply` atomik (memindahkan siswa ke rombel tingkat berikutnya pada tahun ajaran baru atau mengubah status menjadi `GRADUATED` + menerbitkan nomor ijazah/SKL).
  - **Kriteria selesai**: Penerapan batch kenaikan kelas bersifat idempoten dan memperbarui `mod_students.study_group_id` + `edu_study_group_memberships` dalam satu transaksi.

---

### Fase 5 â€” Pesantren/Asrama, BK Lengkap, Kesiswaan, LMS, CBT, Perpustakaan, & PKL

- [ ] **`ACT-19` â€” Perluasan Penuh `mod-boarding` (Asrama, Halaqah Tahfidz, Kitab Diniyah, Ibadah, Takzir, & Sambang)**
  - **Migrasi**: `20261210000039_boarding_pesantren_full.sql`.
  - **Lokasi**: `backend/crates/modules/mod-boarding/src/lib.rs`, `mod-academic` (rute kitab diniyah).
  - **Detail kerja**:
    1. Buat 9 tabel `pst_*` (`pst_halaqahs`, `pst_halaqah_members`, `pst_tahfidz_exams`, `pst_kitabs`, `pst_kitab_progress`, `pst_prayer_attendance`, `pst_violations`, `pst_visits`, `pst_room_inspections`) ber-RLS; tambah kolom target `edu_dorm_placements.status`, `edu_leave_permits.kind`, `edu_tahfidz_logs.{kind, juz, halaqah_id}`.
    2. Endpoint dasbor hunian kamar (kapasitas vs terisi), input presensi sholat berjamaah massal per asrama, penilaian ujian tahfidz + penerbitan nomor syahadah (`CERTIFICATE`), progres kitab kuning (tersedia bagi lembaga `DINIYAH`), izin pulang/keluar ber-token QR + check-in kembali, serta booking kuota sambang dari portal wali (`/api/v1/portal/boarding/*`).
  - **Kriteria selesai**: Uji integrasi penempatan melebihi kapasitas kamar ditolak `409`, dan wali hanya dapat melihat/mengajukan sambang & izin untuk santri dalam `core_guardianships`-nya.

- [ ] **`ACT-20` â€” Perluasan Penuh `mod-counseling` (Program BK, Layanan Klasikal, Permintaan Portal, Rujukan, & Kontrak Perilaku)**
  - **Migrasi**: `20261210000040_counseling_full.sql`.
  - **Lokasi**: `backend/crates/modules/mod-counseling/src/lib.rs`.
  - **Detail kerja**:
    1. Buat 6 tabel `bk_*` (`bk_programs`, `bk_classical_services`, `bk_referrals`, `bk_anecdotal_notes`, `bk_behavior_contracts`, `bk_requests`) ber-RLS; tambah kolom target `bk_sessions` & `bk_interest_assessments`.
    2. Pertahankan guard kerahasiaan ketat WP-2.3 (`COUNSELING_READ`/`COUNSELING_WRITE` + `bk_case_access` + audit baca pada data kasus sensitif); sediakan endpoint portal `POST/GET /api/v1/portal/counseling/requests` agar siswa/wali dapat meminta jadwal konseling tanpa melihat catatan rahasia konselor.
  - **Kriteria selesai**: Guru non-BK dan staf TU tetap ditolak (`403`) mengakses detail kasus BK, sementara siswa dapat mengirim permintaan konseling dari portal.

- [ ] **`ACT-21` â€” Penyempurnaan `mod-elearning`, `mod-cbt`, `mod-library`, `mod-industry`, `mod-student-affairs`, & `mod-teaching-modules`**
  - **Migrasi**: `20261210000041_lms_submissions_and_status_cols.sql`.
  - **Lokasi**: `mod-elearning`, `mod-cbt`, `mod-library`, `mod-industry`, `mod-student-affairs`, `mod-teaching-modules`.
  - **Detail kerja**:
    1. Buat tabel `lms_submissions` ber-RLS; tambah endpoint pengumpulan tugas siswa (`/api/v1/portal/elearning/assignments/{id}/submit`) dan penilaian guru (`PATCH .../grade`).
    2. Tambah kolom `lib_circulations.status` & `ind_pkl_daily_journals.status`; lengkapi endpoint sirkulasi scan barcode + bebas pustaka di `mod-library`, validasi jurnal harian PKL oleh pembimbing di `mod-industry` + rute publik lowongan BKK (`/api/v1/public/industry/jobs`), serta rute portal siswa untuk jadwal/materi/perpustakaan/PKL/disiplin.
    3. Di `mod-teaching-modules`, tambahkan endpoint `POST /api/v1/teaching_modules/generate` (membangkitkan draf CP/ATP/langkah pembelajaran/asesmen berbasis parameter mapel+fase+topik melalui provider LLM terkonfigurasi `LLM_API_KEY` atau generator templat deterministik server bila tanpa kunci eksternal, lalu ekspor 1-klik ke `lms_courses`/`lms_lessons`).
  - **Kriteria selesai**: Pengumpulan tugas LMS, peminjaman/pengembalian buku beserta denda `fine_amount_minor`, dan ekspor modul ajar ke LMS lulus uji integrasi.

---

### Fase 6 â€” SIAKAD Perguruan Tinggi & Crate Baru Kursus/LKP (`mod-courses`)

- [ ] **`ACT-22` â€” SIAKAD Perguruan Tinggi (`pt_*`) & 5 Modul Kampus (`pddikti`, `lppm`, `journal`, `repository`, `qa`)**
  - **Migrasi**: `20261210000042_higher_ed_siakad_full.sql`.
  - **Lokasi**: `backend/crates/modules/mod-higher-ed/src/lib.rs`, `mod-pddikti`, `mod-journal`, `mod-repository`, `mod-qa`.
  - **Detail kerja**:
    1. Buat 8 tabel `pt_*` (`pt_courses`, `pt_class_offerings`, `pt_krs_items`, `pt_grades`, `pt_student_semesters`, `pt_academic_leaves`, `pt_ceremonies`, `pt_tracer_studies`) ber-RLS + kolom `pt_yudisium_graduations.{ceremony_id, predicate}`.
    2. Implementasikan aturan akademik SN-Dikti di server: pengisian KRS mahasiswa (`/api/v1/portal/higher_ed/krs`) memvalidasi batas SKS maksimum berdasarkan IPS semester lalu + kelulusan mata kuliah prasyarat, alur persetujuan KRS oleh Dosen PA (`advisor_employee_id`), input nilai mutu Aâ€“E â†’ kalkulasi IPS/IPK KHS & transkrip, pengajuan cuti akademik, serta pendaftaran wisuda.
    3. Lengkapi endpoint papan redaksi jurnal + rute publik artikel terbit (`/api/v1/public/journal/*`), rute publik repositori kampus (`/api/v1/public/repository/*`), rekap BKD LPPM, dasbor antrean sinkronisasi PDDIKTI, dan snapshot LKPS penjaminan mutu.
  - **Kriteria selesai**: Uji integrasi KRS menolak pengambilan SKS melebihi kuota IPS (`422`) dan menghitung IPK transkrip secara presisi.

- [ ] **`ACT-23` â€” Crate Modul Baru `mod-courses` (LKP / Pendidikan Non-Formal)**
  - **Migrasi**: `20261210000043_mod_courses.sql`.
  - **Lokasi**: `backend/crates/modules/mod-courses/` (crate baru), `postren-shared/src/modules.rs`, `postren-shared/src/module_routes.rs`, `crates/module-host`, `bins/postren-server`.
  - **Detail kerja**:
    1. Tambahkan `ModuleCode::Courses` (`"courses"`) ke `postren-shared`, daftarkan di `MODULE_SERVICES` & `MODULE_ROUTES` (`/api/v1/courses/*` dan `/api/v1/portal/courses/*`), serta sertakan di workspace `backend/Cargo.toml`.
    2. Buat 10 tabel `crs_*` (`crs_programs`, `crs_competency_units`, `crs_batches`, `crs_enrollments`, `crs_sessions`, `crs_session_attendance`, `crs_assessments`, `crs_certificates`, `crs_placements`, `crs_ratings`) lengkap dengan `FORCE RLS`.
    3. Implementasikan endpoint CRUD program/unit kompetensi/angkatan/peserta/sesi, input presensi sesi & asesmen Kompeten/Belum Kompeten (`K`/`BK`) oleh instruktur, matriks rekap kelulusan seluruh unit kompetensi â†’ penerbitan sertifikat ber-nomor otomatis (`CERTIFICATE`) & verifikasi QR publik, pencatatan penyaluran kerja alumni, serta rating instruktur dari portal peserta.
  - **Kriteria selesai**: `cargo test -p mod-courses`, `check_endpoint_guards.py`, dan uji lintas tenant `mod-courses` lulus 100%.

---

### Fase 7 â€” Toko/POS Terpisah dari Keuangan, Tagihan Massal, Akuntansi, & Aset

- [ ] **`ACT-24` â€” Perluasan Penuh `mod-pos` (Multi-Outlet, Katalog, Pembelian, Stok, Shift Kasir, & Sinkron Offline)**
  - **Migrasi**: `20261210000044_pos_store_full.sql`.
  - **Lokasi**: `backend/crates/modules/mod-pos/src/lib.rs`.
  - **Detail kerja**:
    1. Buat 8 tabel `pos_*` (`pos_outlets`, `pos_categories`, `pos_products`, `pos_suppliers`, `pos_purchases`, `pos_purchase_items`, `pos_stock_moves`, `pos_shifts`) ber-RLS; tambah kolom target `mod_pos_sales.{status, outlet_id, shift_id, buyer_name}` & `mod_pos_sale_items.product_id`.
    2. Tegakkan pemisahan tugas:
       - `STORE_SELL` (Kasir): buka/tutup shift, transaksi kasir (harga diambil dari master `pos_products`, potong `stock_qty` + catat `pos_stock_moves` atomik, potong `mod_wallets` bila metode `WALLET_*`), dan catat setoran kas shift (`DEPOSITED`).
       - `STORE_MANAGE` (Pengelola Toko): kelola outlet, produk, harga, pemasok, penerimaan pembelian (`pos_purchases` â†’ tambah stok), stok opname, dan laporan laba kotor toko.
       - `FINANCE_WRITE` (Bendahara): verifikasi setoran shift kasir (`VERIFIED` â†’ opsional posting jurnal kas).
    3. Tambah endpoint sinkronisasi antrean transaksi offline kasir (`POST /api/v1/pos/sales/sync-batch`) yang idempoten berdasarkan `(scope_id, client_nonce)`.
  - **Kriteria selesai**: Kasir (`CASHIER`) berhasil bertransaksi di POS dan ditolak (`403`) saat memanggil `/api/v1/invoicing/*` atau `/api/v1/accounting/*`; sinkron ulang batch `client_nonce` yang sama tidak menggandakan penjualan atau memotong stok dua kali.

- [ ] **`ACT-25` â€” Penyempurnaan `mod-invoicing`, `mod-wallet`, `mod-accounting`, & `mod-assets`**
  - **Migrasi**: `20261210000045_finance_assets_cols.sql`.
  - **Lokasi**: `mod-invoicing`, `mod-wallet`, `mod-accounting`, `mod-assets`.
  - **Detail kerja**:
    1. Tambah kolom `mod_invoices.{title, due_on}`, `mod_journals.journal_date` (+ `CHECK` status), dan `mod_asset_loans.status`.
    2. Sediakan endpoint penerbitan tagihan SPP/Syahriah/UKT massal per rombel/angkatan (`POST /api/v1/invoicing/bulk-generate` dengan deteksi duplikat periode), loket isi/tarik dompet lintas lembaga berbasis `person_id`, endpoint laporan keuangan agregat ISAK 35 (neraca, laporan aktivitas, realisasi anggaran RKAS), serta jadwal penyusutan garis lurus aset di `mod-assets`.
  - **Kriteria selesai**: Tagihan massal idempoten dan laporan neraca seimbang (`debit == credit`).

---

### Fase 8 â€” Aktivasi Rute Web Nyata (Admin 35 Modul, Ruang Guru, Portal Siswa/Wali, & Publik)

- [ ] **`ACT-26` â€” Aktivasi Panel Admin Nyata (7 Halaman Inti + 35 Modul + 38 Custom Views)**
  - **Lokasi**: `frontend/apps/web/src/routes/`, `src/lib/app/`, `routes/modules/[code]/`.
  - **Detail kerja**:
    1. Sambungkan `AppShell` & `UnitSwitcher` pada area admin nyata ke sesi `/api/v1/auth/me` dan `POST /api/v1/auth/switch-context`.
    2. Aktifkan halaman admin inti nyata menggunakan komponen yang sudah matang: `/ruang-kerja`, `/pengguna` (+ detail & berkas pribadi), `/peran` (4 tab: Peran bawaan, Peran kustom, Akses fitur, Persetujuan CRUD), `/penomoran`, `/modul` (`/apps`), `/domain`, `/server`, `/audit`, `/notifikasi`, `/pengaturan`, `/profil`.
    3. Ganti `routes/modules/[code]/+page.svelte` (yang saat ini hardcode 18 modul) dengan rute lengkap `/modules/[code]`, `/modules/[code]/[view]`, `/modules/[code]/[view]/baru`, `/modules/[code]/[view]/[id]`, `/modules/[code]/[view]/[id]/ubah` di atas `MODULES` (35 modul, 38 custom views, 21 panel detail) dan `HttpApiAdapter` (tanpa toolbar simulasi `?kondisi=` milik `/demo`).
  - **Kriteria selesai**: Seluruh 35 modul dapat dibuka, difilter, ditambah, diubah, dihapus, diimpor CSV, dan mengikuti aturan persetujuan CRUD pada database PostgreSQL nyata.

- [ ] **`ACT-27` â€” Aktivasi Ruang Guru / Ustadz / Dosen / Instruktur Nyata (`/guru/*`)**
  - **Lokasi**: `frontend/apps/web/src/routes/guru/*` (28 pola rute).
  - **Detail kerja**:
    1. Pasang rute `/guru/*` memakai halaman `pages/guru/*` di atas `HttpApiAdapter` dan konteks penugasan lembaga guru aktif (`switch-context`).
    2. Pastikan navigasi kontekstual bekerja otomatis berdasarkan `core_units.category` lembaga aktif: sekolah formal (jadwal, presensi kelas, buku nilai Merdeka, rapor, kenaikan), pondok (halaqah tahfidz), diniyah (mengajar diniyah & progres kitab tanpa tahfidz), STAI (kelas kuliah, BAP, nilai mutu, perwalian KRS), LKP (angkatan, sesi, penilaian K/BK), serta fitur swalayan GTK (cuti, klaim biaya, slip gaji, ajuan surat, kartu).
  - **Kriteria selesai**: Akun `TEACHER` yang bertugas di beberapa lembaga dapat beralih lembaga dan mengisi presensi/nilai langsung ke DB.

- [ ] **`ACT-28` â€” Aktivasi Portal Siswa / Santri / Mahasiswa / Peserta Nyata (`/siswa/*`)**
  - **Lokasi**: `frontend/apps/web/src/routes/siswa/*` (26 pola rute).
  - **Detail kerja**:
    1. Pasang rute `/siswa/*` memakai `PortalShell` & `pages/siswa/*` di atas endpoint `/api/v1/portal/*`.
    2. Dukung switch konteks lembaga bagi peserta didik multi-lembaga (mis. terdaftar di SMA sekaligus Pondok dan Diniyah dengan `person_id` yang sama): jadwal, LMS & kumpul tugas, ruang ujian CBT + anti-curang, nilai/rapor, KRS/KHS/transkrip (STAI), tahfidz/ibadah/izin asrama (Pondok), kompetensi/sertifikat (LKP), E-Vote anonim, permintaan BK, perpustakaan, jurnal PKL, dompet, tagihan, ajuan surat, dan E-Card.
  - **Kriteria selesai**: Akun `STUDENT` hanya melihat data miliknya sendiri (`PORTAL_SELF`) dan seluruh aksi swalayan tersimpan di DB.

- [ ] **`ACT-29` â€” Aktivasi Portal Wali (`/wali/*`) & Situs Publik (`/publik/*` / `/situs/*`)**
  - **Lokasi**: `frontend/apps/web/src/routes/wali/*` (17 pola rute), `routes/publik/*` & `routes/situs/*` (9 pola rute).
  - **Detail kerja**:
    1. Pasang rute `/wali/*` memakai `pages/wali/*` dengan pemilih pendaftaran anak (`anak + lembaga` dari `core_guardianships`): pembayaran tagihan & riwayat, dompet & batas belanja harian, pantauan kehadiran/nilai/tahfidz/ibadah, pengajuan izin pulang & booking kuota sambang ber-QR, permintaan BK, ajuan surat, dan pengumuman lembaga anak.
    2. Lengkapi situs publik nyata tanpa login: beranda & halaman blok CMS, berita/blog, pendaftaran PPDB online, cek verifikasi QR tanda tangan/sertifikat, portal jurnal ilmiah, repositori karya ilmiah, dan bursa kerja BKK.
  - **Kriteria selesai**: Akun `GUARDIAN` dapat berganti anak lintas lembaga tanpa kebocoran data siswa lain; seluruh halaman publik SSR `200`.

---

### Fase 9 â€” Konvergensi Skema (`0 Target`), Pengujian Menyeluruh, & Rilis Produksi

- [ ] **`ACT-30` â€” Regenerasi Skema & Pembuktian `0 Target` Tersisa**
  - **Lokasi**: `tools/analysis/module_facts.py`, `tools/analysis/gen_demo_schema.py`, `frontend/apps/web/src/lib/demo/data/schema.*.ts`.
  - **Detail kerja**:
    1. Jalankan ulang `module_facts.py` & `gen_demo_schema.py` terhadap seluruh migrasi baru (`000025..000045`).
    2. Hapus definisi duplikat dari `schema.targets.ts` & `schema.extra.ts` yang sudah masuk ke `schema.generated.ts`.
    3. Pastikan skrip verifikasi melaporkan **0 modul `target: true`, 0 tabel `target: true`, dan 0 kolom `target: true`** â€” membuktikan secara matematis bahwa 100% model data `/demo` telah terwujud di database nyata.
  - **Kriteria selesai**: `gen_demo_schema.py` + `gen_module_specs.py --check` keluar `0` dengan `0` entri bertanda `target`.

- [ ] **`ACT-31` â€” Suite Uji Keamanan, Isolasi Tenant, & End-to-End Peramban**
  - **Lokasi**: `backend/tests/authz/`, `backend/tests/tenant/`, skrip uji E2E web.
  - **Detail kerja**:
    1. Tambahkan matriks uji `authz` untuk 20 peran Ã— 17 `Permission` + peran kustom + override `core_role_feature_grants`.
    2. Tambahkan uji `tenant` untuk seluruh tabel baru (memastikan `postren_app` dengan `FORCE RLS` mengembalikan `0` baris lintas tenant dan menolak tulis langsung dari konteks token `FOUNDATION`).
    3. Jalankan uji E2E peramban di aplikasi nyata: login â†’ switch lembaga â†’ tambah data oleh `STAFF` â†’ tertahan approval 2 langkah â†’ disetujui `PRINCIPAL` lalu `FOUNDATION_ADMIN` â†’ tampil di ruang guru, portal siswa, portal wali, dan verifikasi publik; serta pastikan lebar 390 px tetap `0` geser horizontal.
  - **Kriteria selesai**: Seluruh gate Rust (`fmt`, `clippy -D warnings`, `cargo test --workspace`), Python (`inventory`, `fkscan`, `db_lint`, `scope_lint`, `check_endpoint_guards`, `check_plan`), dan Web (`check-types`, `build`, E2E) lulus `0` galat.

- [ ] **`ACT-32` â€” Build Image Produksi, Migrasi Live, & Pemisahan Mode `/demo` Sandbox**
  - **Lokasi**: `infra/Dockerfile.*`, `infra/docker-compose*.yml`, dokumentasi `PROGRESS.md` & `DECISIONS.md`.
  - **Detail kerja**:
    1. Pastikan `/demo` tetap dapat diakses sebagai sandbox pelatihan/pameran di memori (dengan banner penanda "Mode Demo â€” Data Contoh di Memori") atau dapat dimatikan lewat env `PUBLIC_ENABLE_DEMO=false` di instansi produksi tertutup.
    2. Bangun ulang image `postren-server` & `postren-web`, jalankan migrasi `APP_MODE=migrate`, ganti container dengan tag rollback `:prev`, dan verifikasi seluruh rute utama melalui domain publik Cloudflare Tunnel (`https://postren.raporta.web.id`).
  - **Kriteria selesai**: Container `healthy`, seluruh rute nyata & `/demo` merespons `200`, dokumentasi akhir tercatat di `PROGRESS.md`.

---

## 5. Urutan Eksekusi yang Disarankan (Jalur Kritis)

```
Fase 0 (ACT-01..03: Adapter & Sesi)
  â””â”€â”€â–º Fase 1 (ACT-04..08: Unit Diniyah/Hijriah, Penomoran, Berkas, Notifikasi)
         â””â”€â”€â–º Fase 2 (ACT-09..11: RBAC Kustom, Akses Fitur, Approval CRUD Berjenjang)
                â”œâ”€â”€â–º Fase 3 (ACT-12..15: Siswa/PPDB/Mutasi, Pegawai/Jabatan, Surat/Sign)
                â”œâ”€â”€â–º Fase 4 (ACT-16..18: Pengaturan Akademik, Nilai Merdeka/Diniyah, Kenaikan)
                â”œâ”€â”€â–º Fase 5 (ACT-19..21: Pesantren, BK, LMS/CBT/Perpus/PKL/Modul Ajar)
                â”œâ”€â”€â–º Fase 6 (ACT-22..23: SIAKAD PT & Crate Baru mod-courses)
                â””â”€â”€â–º Fase 7 (ACT-24..25: Toko/POS Terpisah, Tagihan Massal, Akuntansi, Aset)
                       â””â”€â”€â–º Fase 8 (ACT-26..29: Aktivasi Rute Web Admin, Guru, Siswa, Wali, Publik)
                              â””â”€â”€â–º Fase 9 (ACT-30..32: Pembuktian 0 Target, Gate Penuh, Deploy)
```

> **Catatan Paralelisme**: Setelah **Fase 0, 1, dan 2** selesai, **Fase 3 s.d. Fase 7** bekerja pada crate modul dan nomor urut migrasi yang terpisah sehingga dapat dikerjakan berurutan per domain atau diparalelkan per crate modul dengan penomoran migrasi terkoordinasi (`000032`..`000045`).

---

## Progress
### Sudah Dikerjakan
- Audit menyeluruh seluruh selisih antara `/demo` dan kode nyata (`SCHEMA` 207 tabel vs 154 tabel migrasi, 35 modul vs 33 crate, 103 pola rute demo vs rute nyata).
- **Fase 0 (`ACT-01`, `ACT-02`)**: kontrak `DataAdapter` (`MemoryDemoAdapter` + `HttpApiAdapter`) di `frontend/apps/web/src/lib/app/adapter.ts`; DTO `ListQuery`, `PendingChangeDto`, `BulkResultDto` di `backend/crates/postren-shared/src/response.rs`.
- **Seluruh 21 migrasi database (`20261210000025`â€“`20261210000045`)**: 72 tabel baru ber-`ENABLE/FORCE ROW LEVEL SECURITY` (`postren_scope_allowed`) + 83 kolom target pada tabel eksisting (`core_institutions` Diniyah PDF/MDT/SPM + NSM/NSPP/NSMD + Hijriah, `core_persons.foundation_number`, `core_context_memberships`, `core_number_formats`, `core_person_documents`, `core_notifications`, `core_announcements`, `core_settings`, `core_custom_roles`, `core_custom_role_permissions`, `core_role_feature_grants`, `mod_approval_policies`, `ppdb_*`, `stu_transfers`, `hr_*`, `ltr_*`, `edu_*`, `grd_*`, `rpt_*`, `pst_*`, `bk_*`, `lms_submissions`, `pt_*`, `crs_*`, `pos_*`). Terpasang & terverifikasi di `postren-db`.
- **Core API Rust baru (`postren-core`)**: `numbering.rs` (`/api/v1/number-formats`), `documents.rs` (`/api/v1/persons/{id}/documents`), `notifications.rs` (`/api/v1/notifications`, `/announcements`, `/settings`), `rbac.rs` (`/api/v1/roles/custom`, `/roles/{code}/features`, `/approval-policies`).
- **RBAC (`ACT-09`)**: +4 `Permission` (`LetterProcess`, `StoreSell`, `StoreManage`, `AssetManage`), +6 peran baru (`STORE_MANAGER`, `OPERATOR`, `LIBRARIAN`, `FACILITY`, `MUSYRIF`, `HEALTH_OFFICER`), pengetatan `CASHIER`/`KASIR`, tabel kanonik `docs/system-analysis/04-roles-permissions-api.md` Â§4.0 sinkron (`role_grants_match_document` lulus).
- **Crate modul baru `mod-courses` (`ACT-23`)**: didaftarkan di workspace, `modules.rs` (35 modul), `module_routes.rs`, `module-host`, dan `postren-server`.
- **Rute web nyata admin baru (`ACT-26` sebagian)**: `/peran`, `/penomoran`, `/audit`, `/notifikasi`, `/pengaturan` terdaftar di `PROTECTED` (`+layout.svelte`) dan `Header.svelte`.
- **Submodule backend lintas modul (gelombang 2, 10 crate)**:
  - `mod-courses` (`programs`, `batches`, `enrollments`, `assessments`, `certificates`)
  - `mod-students/ppdb.rs` (`ppdb-waves`, `ppdb-applications`, `transfers`)
  - `mod-employees/positions.rs` (`positions`, `position-assignments`, `transfers`)
  - `mod-letters/workflows.rs` (`templates`, `requests`, `incoming`, `dispositions`)
  - `mod-academic/setup.rs` (`years`, `subjects`, `rooms`, `calendar-events`, `promotions`)
  - `mod-boarding/pesantren.rs` (`halaqahs`, `kitabs`, `violations`, `visits`)
  - `mod-counseling/extended.rs` (`programs`, `requests`)
  - `mod-pos/store.rs` (`outlets`, `products`, `shifts` dengan `StoreSell`/`StoreManage`/`FinanceRead`)
  - `mod-elearning/submissions.rs` (`submissions`, `submissions/{id}/grade`, `assignments/{id}/submit`)
  - `mod-higher-ed/siakad.rs` (`courses`, `class-offerings`, `ceremonies`)
- **Gelombang 3 â€” RBAC helper & aktivasi seluruh 35 modul + portal nyata**:
  - `postren-core/src/rbac.rs`: `FeatureAction`, `check_feature_override`, `matching_approval_policy` (+ unit test).
  - `frontend/apps/web/src/lib/app/DynamicModuleView.svelte` dipasang di `routes/modules/[code]/+page.svelte` sehingga seluruh **35 modul** aktif di web nyata lewat `httpApiAdapter` (menggantikan placeholder "Modul belum punya layar").
  - Rute portal nyata baru: `/guru`, `/siswa`, `/wali`, dan `/publik` (terhubung ke `/api/v1/*`, terdaftar di `PROTECTED` & `Header.svelte`).

### Belum Dikerjakan
- Pengkabelan penuh `check_feature_override` & `matching_approval_policy` ke dalam seluruh handler tulis modul (ekspansi bertahap per domain).
- Halaman detail/form lengkap untuk sub-layar portal (`/guru/*`, `/siswa/*`, `/wali/*`, `/publik/*`) dan regenerasi skema (`gen_demo_schema.py`). Deploy container produksi sudah dilakukan pada sesi 2026-12-14; uji DB khusus 72 tabel baru tetap belum ada (lihat Riwayat Pengerjaan).

## Riwayat Pengerjaan
- 2026-12-13T17:19:09+07:00 â€” Audit selisih `/demo` terhadap backend Rust & frontend; penyusunan rencana task detail `ACT-01`..`ACT-32`.
- 2026-12-13T17:40:42+07:00 â€” Gelombang 1: fondasi `DataAdapter`, 21 migrasi `000025`â€“`000045` (`postren-db` OK), core API (`numbering`, `documents`, `notifications`, `rbac`), `Permission`/peran baru, crate `mod-courses`, dan 5 halaman admin nyata. Bukti: `cargo test -p postren-shared -p postren-core -p mod-courses --lib` â†’ 49 lulus, `cargo check --workspace --all-targets` â†’ OK (44 crate), `check-types` 5/5, `build` 2/2, `check_plan.py` â†’ OK.
- 2026-12-13T17:44:42+07:00 â€” Gelombang 2: 9 submodule bisnis nyata (`ppdb`, `positions`, `workflows`, `setup`, `pesantren`, `extended`, `store`, `submissions`, `siakad`). Bukti: `cargo test -p mod-students -p mod-employees -p mod-letters --lib` â†’ 13 lulus; `cargo check` seluruh 9 crate â†’ OK (0 galat).
- 2026-12-13T17:48:52+07:00 â€” Gelombang 3: helper `check_feature_override`/`matching_approval_policy`, `DynamicModuleView.svelte` untuk seluruh 35 modul, serta rute portal nyata `/guru`, `/siswa`, `/wali`, `/publik`. Bukti: `cargo test -p postren-core --lib` â†’ 27 lulus, `check_endpoint_guards.py` â†’ 187/187 OK, `check_plan.py` â†’ OK, `bun run check-types` â†’ 5/5 (0 galat, 0 peringatan), `bun run build` â†’ 2/2 exit 0.
- 2026-12-13T20:50:00+07:00 â€” Penyelarasan UI nyataâ†”demo lanjutan: `/modules/[code]/[view]` + `viewKey`, kerangka portal `LivePortalShell` untuk `/student`/`/guardian` dan `LiveShell`+`buildTeacherNav` untuk `/teacher`, `PortalScreen`+`portalRoutes` (43 tampilan read-only), placeholder untuk 38 tampilan khusus, teks `DynamicModuleView` Bahasa Indonesia, `TABLE_ENDPOINT` adapter diperbaiki (37 pemetaan salah), judul portal; uji peramban 4 akun + 27 endpoint portal 200/27, `bun run check-types` 5/5 exit 0, `bun run build` 2/2 exit 0, image web `ed4356e6b971` terpasang. Sisa: halaman portal tanpa endpoint (slip gaji, nilai, KHS, ujian, kompetensi, ibadah) dan 38 layar khusus modul (ACT-27..ACT-29).
- 2026-12-13T21:30:00+07:00 â€” Pembersihan kesan demo pada UI nyata: DynamicModuleView.svelte ditulis ulang (remah Admin > Modul > Tampilan, PageHeader berikon, deskripsi tampilan aktif, pencarian + badge jumlah + muat ulang, tabel status berwarna, form tambah/ubah/hapus; bilah chip ~40 tampilan dan tautan Preview (/demo) dihapus); beranda modul baru lib/app/ModuleHome.svelte (kartu per tampilan dikelompokkan per submenu, dipakai 
outes/modules/[code]) menggantikan registri demo mentah; 
outes/modules/+page.ts mengalihkan /modules ke /apps (sebelumnya 404); halaman /modules/[code] lama (18 modul) memakai PageHeader; tautan Pratinjau demo/Buka sandbox pratinjau penuh di gerbang / dan kartu Jelajahi Sandbox Demo di /public dihapus, judul kartu Akun & Simulasi menjadi Akun & Akses, deskripsi EmptyState portal elum punya padanan di aplikasi nyata menjadi elum memiliki tampilan di aplikasi. Bukti: 253 rute (18 rute inti + 235 rute /modules/*) diuji lewat curl ke 127.0.0.1:3096 menghasilkan 252 x 200 + /modules 308; seluruh 253 halaman itu dipindai teksnya (HTML tanpa skrip), 0 kemunculan demo/sandbox/pratinjau/simulasi; un run check-types 5/5 exit 0 (0 galat/0 peringatan), un run build 2/2 exit 0; image web dibangun ulang dan container postren-web dijalankan ulang. Sisa jujur: 38 tampilan custom menampilkan placeholder jujur (bukan layar khusus), 9 menu portal tanpa endpoint backend (ACT-27..ACT-29), dan 18 modul di 
- 2026-12-13T21:30:00+07:00 — Pembersihan kesan "demo" pada UI nyata: `DynamicModuleView.svelte` ditulis ulang (remah `Admin > Modul > Tampilan`, `PageHeader` berikon, deskripsi tampilan aktif, pencarian + badge jumlah + muat ulang, tabel status berwarna, form tambah/ubah/hapus; bilah chip ~40 tampilan dan tautan "Preview (/demo)" dihapus); beranda modul baru `lib/app/ModuleHome.svelte` (kartu per tampilan dikelompokkan per submenu, dipakai `routes/modules/[code]`) menggantikan registri demo mentah; `routes/modules/+page.ts` mengalihkan `/modules` ke `/apps` (sebelumnya 404); halaman `/modules/[code]` lama (18 modul) memakai `PageHeader`; tautan "Pratinjau demo"/"Buka sandbox pratinjau penuh" di gerbang `/` dan kartu "Jelajahi Sandbox Demo" di `/public` dihapus, judul kartu "Akun & Simulasi" menjadi "Akun & Akses", deskripsi EmptyState portal "belum punya padanan di aplikasi nyata" menjadi "belum memiliki tampilan di aplikasi". Bukti: 253 rute (18 rute inti + 235 rute `/modules/*`) diuji lewat `curl` ke `127.0.0.1:3096` menghasilkan 252 x `200` + `/modules` `308`; seluruh 253 halaman itu dipindai teksnya (HTML tanpa skrip), 0 kemunculan "demo/sandbox/pratinjau/simulasi"; `bun run check-types` 5/5 exit 0 (0 galat/0 peringatan), `bun run build` 2/2 exit 0; image web dibangun ulang dan container `postren-web` dijalankan ulang. Sisa jujur: 38 tampilan `custom` menampilkan placeholder jujur (bukan layar khusus), 9 menu portal tanpa endpoint backend (ACT-27..ACT-29), dan 18 modul di `routes/modules/[code]/+page.svelte` masih memakai form lama `listModule` (belum dipecah per tampilan).
- 2026-12-14T00:15:00+07:00 — Sisa pekerjaan akt-27..act-32 tuntas. **Backend**: 7 handler GET daftar hanya-baca (`GET /api/v1/academic/scores`, `/academic/teaching-assignments`, `/payroll/payslips`, `/cbt/attempts`, `/boarding/prayer`, `/higher_ed/student-semesters`, `/higher_ed/grades`) dengan `require_permission` + `begin_tenant_tx`; router portal baru (dipasang di `bins/postren-server/src/main.rs`) `/portal/academic/{grades,semesters}`, `/portal/boarding/prayer`, `/portal/payroll/payslips`, `/portal/cbt/attempts`, `/portal/courses/assessments` yang memfilter lewat `current_person`/`core_guardianships` sehingga identitas datang dari token, bukan parameter. **Frontend**: 38 tampilan `custom` tidak lagi berupa placeholder, tetapi daftar CRUD generik memakai `view.table` tampilan itu sendiri (penanda hanya-baca untuk `READ_ONLY_TABLES`), `lib/app/PortalList.svelte` mengisi 9 menu portal yang sebelumnya kosong (`/teacher/slip-gaji`, `/teacher/nilai`, `/student/{nilai,ibadah,khs,ujian,kompetensi}`, `/guardian/{nilai,ibadah}`), `lib/app/ModuleHome.svelte` menjadi beranda modul menggantikan config ±500 baris di `routes/modules/[code]/+page.svelte`, dan `/modules` dialihkan ke `/apps`. **Perbaikan uji**: harapan peran `KASIR` di `backend/tests/authz/tests/matrix.rs` diselaraskan dengan `docs/system-analysis/04-roles-permissions-api.md` §4.0 (`STORE_SELL`, `SELF_SERVICE`) setelah pengetatan ACT-09. **Gate**: `cargo test --workspace` 130 target uji lulus (exit 0, sebelumnya gagal pada ekspektasi `KASIR`), `cargo clippy --workspace --all-targets -- -D warnings` exit 0, `cargo fmt --all -- --check` exit 0, `python tools/analysis/check_endpoint_guards.py` 192/192 OK, `bun run check-types` 5/5 exit 0, `bun run build` 2/2 exit 0. **Deploy & bukti**: image `localhost/postren-selfhosted-api:latest` dibangun ulang dan container `postren-selfhosted-api-1` dijalankan ulang (`/health/ready` 200); build web disalin ke container `postren-web`; 12 endpoint baru diuji dengan token akun seed = 200; sapuan 345 rute nyata (267 `/modules/*`, 62 halaman portal `/teacher|student|guardian/*`, rute inti) ke `127.0.0.1:3096` = 345 x 200 dan 0 kemunculan "demo/sandbox/pratinjau/simulasi". Sisa jujur: tampilan `custom` berupa daftar generik hanya-baca (bukan layar khusus seperti di `/demo`), kolom khas demo yang tidak ada di skema nyata tidak ditampilkan, dan DB self-hosted hampir kosong sehingga daftar tampil kosong.
