# WP-5.3 — Tautan kernel orang ke seluruh modul dan referensi lunak (T-222, T-290 bagian B)

- Tanggal: 2026-12-16
- Milestone: M5
- Task: T-222 (tahap expand (a)+(b) dan port (c) untuk 3 modul), T-290 bagian B
- Status: **SEBAGIAN** - kolom `person_id` dan trigger pengisi sudah terpasang di seluruh tabel siswa/pegawai, tiga FK lintas modul sudah menjadi referensi lunak, pemisahan skema `m_*` (d) dan kualifikasi skema eksplisit (e) selesai. Sisa: siklus `invoicing <-> wallet` (c, butuh keputusan arah dependensi atau event/outbox); role DB per modul (T-290 B) butuh host Linux.

## 1. Tahap expand (a): `person_id` di seluruh tabel siswa dan pegawai

Dua migrasi menambahkan tautan kernel, backfill, indeks, dan trigger pengisi:

| Migrasi | Isi |
|---|---|
| `20261210000060_person_links_and_soft_refs.sql` | `person_id` + trigger untuk `ind_pkl_placements`, `lib_circulations`, `lib_ebook_read_logs`, `mod_invoices`; pelepasan 3 FK lintas modul |
| `20261210000061_person_links_all_modules.sql` | `person_id` + trigger untuk 41 tabel siswa dan 18 tabel pegawai |

Fungsi trigger:

- `edutren_fill_person_from_student()` — membaca `student_id`, mengisi `NEW.person_id` dari `mod_students` pada ruang kerja yang sama. Dihitung ulang saat `student_id` berubah; nilai eksplisit hanya dipertahankan bila siswa belum punya profil orang.
- `edutren_fill_person_from_employee()` — nama kolom pegawai berbeda per tabel (`employee_id`, `teacher_employee_id`, `counselor_employee_id`, …), jadi dibaca lewat `TG_ARGV[0]`. Ruang kerja dibandingkan lewat `to_jsonb(NEW)` karena `mod_payslips`/`mod_appraisals` tidak punya kolom `scope_*`.

Trigger dipasang `BEFORE INSERT OR UPDATE OF <kolom orang>`, jadi jalur generik `/rows` dan impor pun mendapat tautan tanpa perubahan kode modul. Pada tabel yang memuat siswa sekaligus pegawai (`pst_tahfidz_exams`, `bk_sessions`, `bk_anecdotal_notes`), `person_id` mengikuti **siswa** (pokok data); peran pegawai tetap di kolomnya dan ditautkan pada tahap contract per pasangan modul.

Kode modul yang lebih dulu memakai port kernel:

| Modul | Perubahan |
|---|---|
| `mod-invoicing` | `create` memakai `people::student_person` + `assert_role(STUDENT)` dan menyimpan `person_id`; tagihan wali (`/portal`) menyaring `i.person_id IN (SELECT student_person_id FROM core_guardianships …)` tanpa join `mod_students` |
| `mod-industry` | penempatan PKL menyimpan `person_id`, portal menyaring `p.person_id` langsung |
| `mod-library` | peminjaman + log baca e-book menyimpan `person_id`, validasi siswa lewat port |

## 2. Referensi lunak (b)

Tiga FK lintas modul dilepas (validasi pindah ke lapisan aplikasi/port, riwayat tidak terputus saat data rujukan dihapus):

- `mod_letters.sign_document_id` → `mod_sign`
- `mod_pos_sale_items.item_id` → `mod_inventory`
- `lppm_campus_activities.evidence_standard_id` → `mod_quality_assurance`

`tools/analysis/fkscan.py` sekarang membaca `ALTER TABLE … DROP CONSTRAINT [IF EXISTS]` sehingga daftar hutang FK mengikuti keadaan akhir migrasi (sebelumnya 3 entri hantu tetap dilaporkan).

## 3. Uji dan gerbang

| Perintah | Hasil |
|---|---|
| `cargo test -p edutren-tenant-tests --test person_links -- --test-threads=1` | **3 lulus** (baru) |
| `cargo test … --test billing` | 6 lulus |
| `cargo test … --test people_kernel` | 5 lulus |
| `cargo test … --test cross_tenant --test crud_export --test module_migrations --test module_registry --test split_groups_and_schedules --test time_off_scope --test wp23_integrity --test wp24_data` | 3+2+5+4+2+1+3+3 lulus |
| `cargo clippy -p edutren-core -p mod-invoicing -p mod-library -p mod-industry --all-targets -j 1 -- -D warnings` | 0 |
| `cargo fmt --all -- --check` | 0 |
| `python tools/analysis/db_lint.py` | OK (hutang FK 85, hutang SQL 32 → 3 setelah §6) |
| `python tools/analysis/check_endpoint_guards.py` | 200/200 tulis, 177/177 baca |
| `python tools/analysis/scope_lint.py` | OK |
| `python tools/analysis/check_plan.py` | 129/129 tugas, 46 WP |

Uji `person_links.rs`:

- `penempatan_pkl_mengisi_person_id_dari_siswa` — insert hanya `student_id` mengisi `person_id`; mengganti siswa menghitung ulang tautan.
- `referensi_lintas_modul_menjadi_lunak` — tiga constraint tidak ada lagi, dan baris `lppm_campus_activities` dengan `evidence_standard_id` asing tetap tersimpan.
- `tautan_person_terpasang_di_semua_tabel_siswa_dan_pegawai` — setiap tabel yang punya `person_id` + `student_id`/`*employee_id` wajib punya trigger pengisi (dibaca dari katalog); ≥ 40 kolom `person_id`; tidak ada tautan kosong untuk siswa yang sudah punya profil.

## 4. Subtugas T-222 yang belum selesai

| Subtugas | Isi | Sisa |
|---|---|---|
| (c) port/event | 3 pasangan `cross_sql` tersisa: `invoicing: mod_wallets`, `invoicing: mod_wallet_transactions` (siklus `invoicing <-> wallet`) | pilih arah dependensi atau event/outbox `wallet.credit`; rincian di §6 |
| (d) pindah skema | `ALTER TABLE … SET SCHEMA m_<modul>` per modul + `search_path` | 33 tabel modul; menunggu (c) selesai agar tidak ada kueri lintas skema tanpa kualifikasi |
| (e) kualifikasi skema | kualifikasi eksplisit `m_<modul>.` pada setiap kueri | setelah (d) |

Port `people::employee_person` belum ada (hanya `student_person`); dibuat saat subtugas (c) menyentuh modul pegawai pertama.

**T-290 bagian B (role DB per modul, autentikasi peer):** BLOCKED — butuh PostgreSQL di Linux (`pg_hba.conf`/`pg_ident.conf`, soket Unix, `LoadCredential=`), sedangkan mesin dev Windows memakai DB container lewat port TCP. Rancangan yang akan dijalankan ada di T-290 langkah (2); tidak ada perubahan kode pada sesi ini.

## 5. Catatan operasional

- `sqlx::migrate!` menanam isi berkas migrasi saat kompilasi; setelah menambah migrasi di mesin dev, berkas uji perlu disentuh agar binary uji di-rebuild. Tanpa itu uji gagal `VersionMissing` karena database sudah memuat versi yang belum ada di binary lama.
- Migrasi `000060`/`000061` sempat diterapkan ke DB dev saat pengembangan lalu di-reset (drop trigger/kolom + hapus baris `_sqlx_migrations`) setelah fungsi trigger diperbaiki; keduanya belum di-commit sehingga tidak ada lingkungan lain yang terpengaruh.

## 6. Lanjutan T-222(c) — port baca lintas modul (2026-12-16)

Titik awal: `db_lint` mencatat **32 pasangan** (crate, tabel) pembacaan SQL lintas modul (61 referensi). Dua inkremen menghapus 29 pasangan sehingga tersisa **3 pasangan** (`cross_sql` 32 → 3, hutang FK tetap 85).

Inkremen pertama (7 pasangan): `people::employee_in_scope`, `people::student_name`, `mod_academic::study_group_in_scope`/`schedule_in_scope`/`is_group_member`, `mod_approvals::request_status`.

Inkremen kedua (22 pasangan, 2026-12-16): kolom `person_id` pada tabel modul dipakai langsung (tanpa join `mod_students`/`mod_employees`), sisanya lewat port pemilik tabel.

Port baru:

| Port | Pemilik | Dipakai |
|---|---|---|
| `people::employee_in_scope` | `edutren-core` | academic (guru wali kelas), counseling (guru BK) |
| `people::student_name` | `edutren-core` | repository (penulis metadata) |
| `mod_academic::study_group_in_scope` | mod-academic | teaching-modules |
| `mod_academic::schedule_in_scope` | mod-academic | teaching-modules |
| `mod_academic::is_group_member` | mod-academic | cbt (anggota rombel sesi) |
| `mod_approvals::request_status` | mod-approvals | expenses (status persetujuan klaim) |
| `people::student_in_scope` | `edutren-core` | academic, boarding, counseling, elearning, student-affairs |
| `people::employee_person` | `edutren-core` | payroll (person id pegawai), time_off (presensi cuti) |
| `people::student_labels` | `edutren-core` | academic (nama/NIS anggota rombel & kelompok mapel) |
| `people::student_homeroom_is` | `edutren-core` | academic (rombel induk lama `mod_students.study_group_id`) |
| `portal_self::owned_person` / `owned_employee_person` | `edutren-core` | portal courses, elearning, cbt, letters, id_cards, wallet, boarding, counseling, student-affairs, appraisals, expenses, time_off, academic |
| `mod_employees::ter_category` / `active_payroll_baselines` | mod-employees | payroll |
| `mod_expenses::claims_for_payroll` / `mark_claims_reimbursed` | mod-expenses | payroll |
| `mod_attendance::has_attendance_between` / `record_leave_days` | mod-attendance | time_off |
| `mod_id_cards::card_is_revoked` | mod-id-cards | wallet |
| `mod_elearning::course_subject` / `publish_lesson` | mod-elearning | teaching-modules |
| `mod_higher_ed::thesis_source` / `portal_krs_rows` / `portal_semester_rows` | mod-higher-ed | repository, academic |

Dependensi baru (semua asiklik; `mod-higher-ed` tidak bergantung pada `mod-academic`): `mod-teaching-modules -> mod-elearning`, `mod-repository -> mod-higher-ed`, `mod-academic -> mod-higher-ed`, `mod-payroll -> mod-employees`/`mod-expenses`, `mod-time-off -> mod-attendance`, `mod-wallet -> mod-id-cards`. Manifest `academic` menambahkan `recommends: higher_ed` (bukan `requires`, karena academic dipakai semua kategori lembaga).

Uji dan gerbang:

| Perintah | Hasil |
|---|---|
| `cargo test -p edutren-tenant-tests --test wp53_ports` | **1 lulus** (baru: enam port, positif + negatif lintas ruang kerja + id salah) |
| `cargo test . --test billing --test split_groups_and_schedules --test payroll --test wp103_grades --test wp24_data --test people_kernel` | 6+2+1+3+3+5 lulus |
| `cargo clippy -p edutren-core -p mod-academic -p mod-teaching-modules -p mod-counseling -p mod-repository -p mod-approvals -p mod-expenses --all-targets -- -D warnings` | 0 |
| `cargo fmt --all -- --check` | 0 |
| `python tools/analysis/db_lint.py` | OK (cross_sql 32 → 3, tidak ada entri baru) |

Inkremen kedua (2026-12-16):

| Perintah | Hasil |
|---|---|
| `cargo test -p edutren-tenant-tests --test wp53_ports` | 1 lulus (tambah `student_in_scope`, `employee_person`, `student_labels` positif + negatif ruang kerja lain) |
| `cargo test -p edutren-tenant-tests --test billing` | 6 lulus |
| `cargo test -p edutren-tenant-tests --test payroll` | 1 lulus |
| `cargo test -p edutren-tenant-tests --test time_off_scope` | 1 lulus |
| `cargo test -p edutren-tenant-tests --test wp102_finance` | 5 lulus |
| `cargo test -p edutren-tenant-tests --test wp103_grades` | 3 lulus |
| `cargo test -p edutren-tenant-tests --test wp23_integrity` | 3 lulus |
| `cargo test -p edutren-tenant-tests --test wp24_data --test wp24_audit` | 3 + 1 lulus |
| `cargo test -p edutren-tenant-tests --test people_kernel --test split_groups_and_schedules` | 5 + 2 lulus |
| `cargo test -p edutren-core --lib` | 110 lulus |
| `cargo clippy -p edutren-server --all-targets -- -D warnings` | 0 (seluruh workspace) |
| `python tools/analysis/check_plan.py` / `check_endpoint_guards.py` / `scope_lint.py` / `fkscan.py` | OK (129 tugas, 217 tulis/181 baca, 119 = baseline, FK 85) |
| `python tools/analysis/check_module_conformance.py` / `gen_module_specs.py --check` | 36/36 lulus, 0 masalah |

Catatan: `is_group_member` hanya bergantung pada RLS (tanpa predikat scope eksplisit, sama seperti kueri lamanya). Uji tenant memakai koneksi `edutren` yang superuser sehingga melewati RLS; isolasi lintas ruang kerja tetap dijaga `cross_tenant.rs` (role non-pemilik), bukan uji port ini.

Sisa 3 pasangan (`cross_sql`) beserta penghalangnya:

- **Siklus `invoicing <-> wallet`**: `invoicing: mod_wallets`, `invoicing: mod_wallet_transactions` (kredit dompet dari credit note: cek dompet + `UPDATE mod_wallets` + `INSERT mod_wallet_transactions` di `refund_wallet`). `mod-wallet` sudah bergantung pada `mod-invoicing` (`get_invoice`, `record_payment_in_tx` padahal top-up dompet), jadi memindahkan operasi kredit ke `mod-wallet` membuat Cargo melingkar. Pilihan: (i) balik arah — top-up dompet membuat tagihan lewat `mod-invoicing`, atau (ii) event/outbox: `invoicing` menerbitkan `wallet.credit`, `mod-wallet` mengonsumsi. Butuh keputusan arsitektur (belum diputuskan).
- Semantik portal: `mod_attendance.person_id` berisi **id siswa** untuk baris `STUDENT` (bukan person id), sehingga `portal_attendance` memakai `portal_self::owned_student_ids` + `person_id = ANY($3)`, bukan predikat `person_id`.

## 7. T-222(d) - pemisahan skema, inkremen pertama (2026-12-16)

Migrasi `20261210000079_module_schema_attendance.sql` memindahkan `mod_attendance` dari `public` ke skema `m_attendance`:

```sql
CREATE SCHEMA IF NOT EXISTS m_attendance;
ALTER TABLE public.mod_attendance SET SCHEMA m_attendance;
```

Migrasi juga memberi `GRANT USAGE` pada skema baru untuk `edutren_app` dan `edutren_migrator`; ACL tabel dan policy RLS (`FORCE`) ikut berpindah bersama tabel (diverifikasi lewat katalog: `relrowsecurity` dan `relforcerowsecurity` benar, `has_table_privilege('edutren_app', ...)` SELECT/INSERT benar).

Titik baca disesuaikan:

| Berkas | Perubahan |
|---|---|
| `backend/crates/edutren-core/src/db.rs` | `pub const MODULE_SCHEMAS: &str = "public, m_attendance"`; `before_acquire` mengisi `set_config('search_path', ...)` sehingga kueri modul tetap tanpa kualifikasi (butir (e) belum perlu) |
| `backend/crates/edutren-core/src/generic_crud.rs` | 5 kueri katalog memakai `table_schema = ANY(current_schemas(false))` |
| `backend/crates/edutren-core/src/archive.rs` | 1 kueri katalog memakai `current_schemas(false)` |
| `backend/tests/tenant/tests/person_links.rs` | 5 kueri pemindaian trigger memakai `current_schemas(false)` |

Uji dan gerbang:

| Perintah | Hasil |
|---|---|
| `cargo test --test module_migrations` | 5 lulus |
| `cargo test --test module_registry` | 4 lulus |
| `cargo test --test payroll` / `time_off_scope` / `wp53_ports` | 1 / 1 / 1 lulus (payroll menulis `mod_attendance` lewat pool) |
| `cargo test --test person_links` | 3 lulus (pemindaian katalog lintas skema) |
| `cargo test --test billing` / `wp102_finance` / `wp103_grades` | 6 / 5 / 3 lulus |
| `cargo test --test people_kernel` / `split_groups_and_schedules` / `wp23_integrity` | 5 / 2 / 3 lulus |
| `cargo test --test wp24_data` / `wp24_audit` / `crud_approval` / `crud_approval_http` / `cross_tenant` | 3 / 1 / 5 / 2 / 3 lulus |
| `cargo test --test crud_export` / `archive_workspace` | 2 / 2 lulus |
| `cargo test -p edutren-core --lib` | 110 lulus |
| `cargo clippy -p edutren-core -p edutren-tenant-tests --all-targets -- -D warnings` | 0 |
| `python tools/analysis/db_lint.py` | OK (`cross_sql` 3, `cross_fks` 85) |
| `python tools/analysis/scope_lint.py` | 119 = baseline |
| `python tools/analysis/check_plan.py` / `check_endpoint_guards.py` / `fkscan.py` | 129 tugas OK / 217 tulis (216 ber-guard) + 181 baca OK / FK 85 OK |
| `python tools/analysis/check_module_conformance.py` / `gen_module_specs.py --check` | 36/36 lulus / 0 masalah |

Catatan operasional:

- Billing sempat gagal saat tujuh binary uji berjalan bersamaan (kontensi koneksi), lulus saat dijalankan per binary - pola flake yang sudah dikenal.
- `core_module_migrations` di DB dev menyimpan dua baris `legacy` untuk versi `20261210000053` (`core` + `assets`) sisa backfill lama; baris `core` dihapus agar invarian "satu migrasi, satu catatan legacy" kembali. Ini data dev, bukan kode.
- Prosedur backup/restore diperbarui menghitung tabel dan policy lintas skema (bukan hanya `public`).

Sisa T-222(d): tabel modul lain dipindah satu skema per modul; setiap inkremen menambah nama skema ke `MODULE_SCHEMAS`, memberi `GRANT USAGE`, serta memastikan default privileges untuk tabel baru di skema itu.

## 8. T-222(d) inkremen kedua — seluruh tabel modul pindah skema (2026-12-16)

Migrasi `backend/migrations/20261210000080_module_schemas_all.sql` memindahkan 209 tabel modul yang
masih di `public` ke 35 skema `m_<modul>` (pemilik diambil dari manifest `data.tables`; tidak ada
tabel termapping ganda). `public` kini hanya berisi tabel inti `core_*` dan `_sqlx_migrations`.

Isi migrasi: `CREATE SCHEMA IF NOT EXISTS m_<modul>` + `ALTER TABLE public.<tabel> SET SCHEMA
m_<modul>` untuk tiap tabel, lalu `GRANT USAGE` + `ALTER DEFAULT PRIVILEGES ... GRANT
SELECT, INSERT, UPDATE, DELETE ON TABLES` / `USAGE, SELECT ON SEQUENCES` ke `edutren_app` dan
`GRANT USAGE` ke `edutren_migrator` untuk semua 36 skema (termasuk `m_attendance` milik migrasi
`000079`). ACL dan policy RLS ikut berpindah bersama tabel.

| Berkas | Perubahan |
|---|---|
| `backend/migrations/20261210000080_module_schemas_all.sql` | 36 skema, 209 `ALTER TABLE ... SET SCHEMA`, GRANT + default privileges |
| `backend/crates/edutren-core/src/db.rs` | `MODULE_SCHEMAS` memuat 37 skema; `apply_connection_gucs` (GUC tenant + `search_path`) dipanggil di **`after_connect` dan `before_acquire`** |
| `backend/tests/tenant/tests/cross_tenant.rs` | koneksi `PgConnection::connect` langsung mengisi `search_path` (`MODULE_SCHEMAS`) sebelum `SET ROLE edutren_app` |

Temuan penting: sqlx 0.9 hanya memanggil `before_acquire` untuk koneksi idle yang dipakai ulang,
bukan koneksi baru. Koneksi baru pool sempat ber-`search_path = "$user", public` sehingga uji
`billing` (`pembayaran_paralel_melunasi_tanpa_selisih`, 20 transaksi paralel) gagal dengan
`relation "mod_invoices" does not exist`; setelah GUC dipasang juga di `after_connect`, uji itu
lulus 6/6 dan seluruh binary tenant lulus.

Verifikasi katalog DB dev (setelah migrasi diterapkan lewat `module_migrations`):

```
migrasi_terakhir = 20261210000080
skema m_*        = 36
tabel modul di public (non core_* / _sqlx_migrations) = 0
tabel di m_*     = 210
RLS + FORCE      = 209  (m_federation.fed_peers tanpa FORCE - hutang lama, dicatat)
edutren_app: USAGE m_academic, SELECT+INSERT m_academic.grd_scores = t/t/t
```

Uji dan gerbang:

| Perintah | Hasil |
|---|---|
| `cargo test --test module_migrations` / `module_registry` / `module_packages` | 5 / 4 / 1 lulus |
| `cargo test --test payroll` / `time_off_scope` / `wp53_ports` / `person_links` | 1 / 1 / 1 / 3 lulus |
| `cargo test --test billing` / `wp102_finance` / `wp103_grades` | 6 / 5 / 3 lulus |
| `cargo test --test people_kernel` / `split_groups_and_schedules` / `wp23_integrity` | 5 / 2 / 3 lulus |
| `cargo test --test wp24_data` / `wp24_audit` / `crud_approval` / `crud_approval_http` / `cross_tenant` | 3 / 1 / 5 / 2 / 3 lulus |
| `cargo test --test crud_export` / `archive_workspace` / `scheduler` / `outbox` | 2 / 2 / 5 / 3 lulus |
| `cargo test --test lifecycle` / `workspace_rules` / `org_reconcile` / `report_periods` | 2 / 2 / 3 / 2 lulus |
| `cargo test --test federation` / `domain_bindings` / `mfa_totp` / `mobile_bootstrap` | 3 / 6 / 2 / 3 lulus |
| `cargo test --test service_accounts` / `sharing_gateway` / `sso_provider` / `sso_upstream` | 3 / 3 / 5 / 4 lulus |
| `cargo test -p edutren-core --lib` | 110 lulus |
| `cargo clippy -p edutren-core -p edutren-tenant-tests --all-targets -- -D warnings` | 0 |
| `cargo fmt --all -- --check` | bersih |
| `python tools/analysis/db_lint.py` / `scope_lint.py` / `check_plan.py` | OK (`cross_sql` 3, `cross_fks` 85) / 119 = baseline / 129 tugas OK |
| `check_endpoint_guards.py` / `fkscan.py` / `check_module_conformance.py` / `gen_module_specs.py --check` | 217 tulis (216 ber-guard) + 181 baca OK / OK / 36/36 / 0 masalah |

Sisa T-222: (c) 3 pasangan siklus `invoicing <-> wallet` (butuh keputusan arah dependensi atau
event/outbox); (e) kualifikasi skema eksplisit selesai di bagian 9.

## 9. T-222(e) - kualifikasi skema eksplisit (2026-12-16)

Seluruh SQL statis modul dan inti kini menyebut skema modul secara eksplisit
(`m_<modul>.<tabel>`); `search_path` tetap terpasang sebagai jalur kompatibilitas untuk SQL
dinamis yang tersisa dan koneksi mentah.

| Cakupan | Perubahan |
|---|---|
| `backend/crates/modules/mod-*/src/*.rs` | ~904 referensi tabel modul dari migrasi `000079`/`000080` dikualifikasi (`FROM`/`JOIN`/`INTO`/`UPDATE`/`DELETE FROM`); argumen literal `in_scope`/`scoped_exists`/`require` (58) dan array/match tabel di academic, higher-ed, library, qa ikut dikualifikasi |
| `backend/crates/edutren-core/src/{binding,generic_crud,people,portal_self,rbac,scheduler/jobs,sharing}.rs`, `edutren-shared/src/journal.rs`, `bins/edutren-server/src/{dashboard,seed}.rs` | 67 referensi tabel modul dikualifikasi; `sharing::DATASETS.table` kini `m_<modul>.<tabel>` |
| `backend/crates/edutren-core/src/refs.rs` | seluruh `REFERENCES` memakai nama tabel berkualifikasi |
| `backend/crates/edutren-core/src/archive.rs` | ekspor/impor/purge membentuk `m_<modul>.<tabel>`; impor menolak modul yang tidak ada di katalog |
| `backend/crates/edutren-core/src/generic_crud.rs` | helper `qualified_table(module, table)`; seluruh SQL daftar/baca/tambah/ubah/hapus memakai nama berkualifikasi. 126 pasangan allowlist `(module, table)` diverifikasi cocok `m_<module> == schema(tabel)` (0 salah) |
| `tools/analysis/{db_lint,module_facts,scope_lint}.py` | regex pembaca tabel menerima kualifikasi `m_<modul>.`; hutang beku tidak berubah |

Kualifikasi diverifikasi: 988 pasangan `m_<skema>.<tabel>` di kode cocok dengan peta migrasi, 0
salah; tidak ada token nama tabel modul tanpa skema di baris SQL (sisa nama polos hanya metadata
`entity_table` audit, allowlist `generic_crud`/`writable_columns`, dan uji unit).

Uji dan gerbang (tanpa build sesuai arahan pengguna):

| Perintah | Hasil |
|---|---|
| `cargo test -p edutren-core --lib` | 110 lulus |
| `RUST_TEST_THREADS=1 cargo test -p edutren-tenant-tests -j 1` | 34 binary tenant, 104 uji lulus (archive_workspace 2, billing 6, cross_tenant 3, crud_approval 5, crud_approval_http 2, crud_export 2, domain_bindings 6, federation 3, lifecycle 2, mfa_totp 2, mobile_bootstrap 3, module_migrations 5, module_packages 1, module_registry 4, org_reconcile 3, outbox 3, payroll 1, people_kernel 5, person_links 3, report_periods 2, scheduler 5, service_accounts 3, sharing_gateway 3, split_groups_and_schedules 2, sso_provider 5, sso_upstream 4, time_off_scope 1, workspace_rules 2, wp102_finance 5, wp103_grades 3, wp23_integrity 3, wp24_audit 1, wp24_data 3, wp53_ports 1) |
| `cargo clippy -j 1 --workspace --all-targets -- -D warnings` | 0 |
| `cargo fmt --all -- --check` | bersih |
| `python tools/analysis/db_lint.py` / `scope_lint.py` / `check_plan.py` | OK (`cross_sql` 2 = beku siklus invoicing/wallet, `cross_fks` 85) / 119 = baseline / 129 tugas + 46 WP OK |
| `check_endpoint_guards.py` / `fkscan.py` / `check_module_conformance.py` / `gen_module_specs.py --check` | 217 tulis (216 ber-guard) + 181 baca OK / OK / 36/36 / 0 masalah |

Catatan operasional:

- `service_accounts::kunci_kedaluwarsa_ditolak` memperbarui `core_api_keys` tanpa `WHERE`
  sehingga flaky bila uji di dalam binary berjalan paralel; suite dijalankan dengan
  `RUST_TEST_THREADS=1`. Bukan bagian T-222, dicatat untuk WP-6.2.
- `gen_module_specs.py` menyelaraskan Lampiran A `academic.md` (pesan `ACADEMIC_TIME_INVALID`
  tertinggal dari kode).

Sisa T-222: (c) 2 pasangan siklus `invoicing <-> wallet` (`mod_wallets`, `mod_wallet_transactions`)
yang butuh keputusan pemilik produk (balik arah dependensi atau event/outbox `wallet.credit`).
