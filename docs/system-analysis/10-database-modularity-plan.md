# 10 — Rencana Database untuk Modul yang Dapat Dilepas-Pasang

Kebutuhan: modul dapat dipasang dan dicopot, sehingga database tidak boleh membuat modul saling terikat secara tidak terlihat. Dokumen ini memetakan **kondisi aktual** (hasil pemindaian migrasi dan kode), menetapkan **keputusan arsitektur**, dan merinci **langkah migrasi bertahap** dari database sekarang ke rancangan target.

Status 2026-12-21: skema `m_<modul>` per modul sudah ada (**51 skema `m_*`**, 240 tabel modul di `module_facts.json`), `core_module_migrations` sudah dipakai (K-32), dan `db_debt.json` mencatat **85 FK lintas modul**, **0 SQL lintas modul**, **0 RLS hilang**, serta **6 migrasi campur modul**. Angka rinci per pasangan di bawah merupakan snapshot pengukuran 2026-12-09 (saat masih 34 modul di `public`) dan dipertahankan sebagai konteks historis sampai F3.01 memperbarui pemetaan per pasangan.

Konteks: [08-modular-platform-blueprint.md](./08-modular-platform-blueprint.md); format modul: [09-module-manifest-spec.md](./09-module-manifest-spec.md). Tugas: F3.01–F3.09 di [TASKS.md](../implementation-plan/TASKS.md).

Penanda: **[AKTUAL]** terverifikasi, **[RANCANGAN]** usulan, **[KEPUTUSAN]** perlu persetujuan.

---

## 1. Kondisi Aktual

Sumber: pemindaian otomatis 36 file migrasi dan seluruh crate `mod-*`.

| Aspek | Fakta |
|---|---|
| Tabel | 146 nama tabel (145 setelah partisi default), semuanya di skema `public`; namespace hanya lewat prefiks (`mod_`, `edu_`, `lms_`, `cbt_`, `bk_`, `saf_`, `ind_`, `lib_`, `pt_`, `pddikti_`, `repo_`, `jrn_`, `qa_`, `lppm_`, `cms_`, `core_`) |
| Migrasi | satu garis lurus bernomor, dijalankan otomatis untuk **semua** modul saat server start (`sqlx::migrate!("../../migrations")` di `main.rs:72`); tabel semua 34 modul selalu ada walau modulnya tidak diaktifkan |
| Pencatatan | satu tabel `_sqlx_migrations` global; tidak ada pencatatan per modul |
| Pemilik | tidak ada metadata "tabel ini milik modul X"; hanya konvensi prefiks |
| FK ke inti | 91 (`fkscan.py`, 2026-12-19) |
| FK **lintas modul** (non-inti) | **85** (`fkscan.py`, 2026-12-19; total FK 373). Pengukuran lama: 45 FK pada 26 pasangan |
| Pembacaan SQL langsung ke tabel modul lain | **21 tabel pada 19 pasangan** (pengukuran lama, belum diukur ulang) (mis. `wallet` membaca `mod_id_cards`, `payroll` membaca `mod_expense_claims`, `time_off` membaca `mod_attendance`) |
| Dependensi tidak sinkron dengan FK | `lppm_activities` punya FK ke `qa_spmi_standards` tanpa menyatakan dependensi; `accounting` dan `pos` menyatakan dependensi keras yang tidak dipakai (blueprint §4.3) |
| Tenancy | kolom `scope_type`/`scope_id` + RLS `edutren_scope_allowed`; FORCE RLS pada 211 dari 211 tabel modul dan 30 dari 66 tabel inti; peran `edutren` memiliki `BYPASSRLS`; C-04 sebagian (F1.03–F1.04) |
| Query | string SQL runtime (`sqlx::query_as(r#"..."#)`), bukan makro compile-time; tabel dirujuk tanpa nama skema |

### 1.1 Keterikatan: entitas yang dirujuk banyak modul

Dari 45 FK lintas modul, **33 (73%) menunjuk `mod_students` (21) atau `mod_employees` (12)**:

| Target | Jumlah FK | Modul yang merujuk |
|---|---:|---|
| `students` | 21 | academic (3), boarding (4), cbt (1), counseling (5), elearning (1), industry (1), invoicing (1), library (2), student_affairs (3) |
| `employees` | 12 | academic (3), appraisals (1), counseling (1), expenses (1), payroll (1), recruitment (1), student_affairs (1), time_off (3) |
| `academic` | 6 | cbt (1), elearning (1), higher_ed (2, satu `ModuleCode` yang sama), teaching_modules (2) |
| `website` | 2 | blog (2, satu crate) |
| `approvals`, `sign`, `inventory`, `quality_assurance` | 1 masing-masing | expenses, letters, pos, lppm |

Artinya `students` dan `employees` bukan sekadar modul biasa: keduanya adalah **entitas inti** de facto. Karena itu keputusan tentang keduanya (bagian 4) menentukan hampir seluruh kemampuan lepas-pasang.

### 1.2 Hal yang sudah baik (dipertahankan)

- Kolom tenant seragam dan indeks `scope_id` pada tabel modul.
- Constraint dan trigger yang menegakkan aturan bisnis (jurnal append-only, dokumen tersegel, audit append-only, `EXCLUDE gist` jadwal, rombel induk unik).
- Uang `BIGINT`, UUIDv7, CHECK untuk status.
- `person_id` dan fungsi `edutren_ensure_person` sudah menautkan pegawai/siswa/pelamar ke `core_persons`.
- Pola `ON DELETE CASCADE` pada anak–induk dalam satu modul.

---

## 2. Keputusan Arsitektur (ADR)

| No | Keputusan | Alasan | Status |
|---|---|---|---|
| DB-A1 | **Satu database multi-tenant, baris dipisah `scope_type/scope_id`**; opsi database khusus tenant besar lewat tabel penempatan, bukan skema-per-tenant | ratusan–ribuan lembaga × 34 modul membuat skema-per-tenant tidak terkelola; self-hosted tetap satu tenant | [KEPUTUSAN D-09] |
| DB-A2 | **Skema PostgreSQL per modul** (`m_<modul>`) + skema `core` | namespace nyata, hak akses per modul, `pg_dump -n`, pencopotan instance = `DROP SCHEMA` | [RANCANGAN] |
| DB-A3 | **Kepemilikan tabel jelas**: setiap tabel dimiliki tepat satu modul (atau inti), dinyatakan di manifest (`data.tables`) | lint dan uji pasang/copot bergantung padanya | [RANCANGAN] |
| DB-A4 | **FK lintas modul dilarang kecuali** dependensi keras ke `public_tables` yang dideklarasikan, atau ke entitas inti | FK ke tabel modul yang bisa tidak ada merusak pasang/copot | [RANCANGAN] |
| DB-A5 | **Referensi lunak** (`ref_type`, `ref_id` tanpa FK, divalidasi lewat port, direkonsiliasi lewat event) untuk dependensi lunak | modul tetap hidup saat rekan tidak terpasang | [RANCANGAN] |
| DB-A6 | **Entitas inti orang** di `core` dirujuk semua modul lewat `person_id` (bagian 4) | menyelesaikan 73% keterikatan | [KEPUTUSAN] |
| DB-A7 | **Migrasi per modul**, dijalankan saat pasang/upgrade pada tingkat instance; migrasi inti dijalankan saat start | modul yang tidak dipasang tidak membawa tabel | [RANCANGAN] |
| DB-A8 | **Expand/contract** untuk setiap perubahan skema; migrasi produksi maju-saja (tanpa `down`), `down` hanya untuk pengembangan dan pencopotan modul | zero-downtime, keamanan data | [RANCANGAN] |
| DB-A9 | **Pencopotan di ruang kerja = data ruang kerja itu saja**; skema dijatuhkan hanya pada pencopotan instance bila tidak ada pemakai | skema dibagi banyak tenant | [RANCANGAN] |
| DB-A10 | **Data yang tidak boleh hilang** (jurnal posted, dokumen tersegel, audit, transaksi keuangan) dilindungi `protected_tables` dan retensi | BR-FIN-01, BR-GOV-02 | [RANCANGAN] |
| DB-A11 | **Integrasi data lewat event/outbox, port, dan read model**, bukan join lintas modul | lepas-pasang dan kemungkinan sidecar di node lain | [RANCANGAN] |
| DB-A12 | **RLS standar + `FORCE`** dibangkitkan dari manifest; role aplikasi non-owner (F1.04) | isolasi tenant yang sungguhan | [RANCANGAN] |
| DB-A13 | **Hak akses per modul**: sidecar memakai role yang hanya memiliki skema modulnya dan akses terbatas ke `core` | modul bermasalah tidak dapat membaca modul lain | [RANCANGAN] |

---

## 3. Skema dan Registri Target

### 3.1 Tata letak

```
core            identitas, org, tenancy, registri modul, domain, kebijakan berbagi, audit, outbox,
                file, notifikasi, scheduler, urutan nomor, idempotensi, pengaturan
m_students      profil peserta didik (modul)
m_employees     profil pegawai (modul)
m_invoicing     tagihan, item, pembayaran
m_accounting    …
m_<modul>       satu skema per modul (34 saat ini + modul platform)
```

Tahap awal tidak menulis ulang SQL: `search_path` role aplikasi diatur sehingga tabel tanpa nama skema tetap ditemukan; penyebutan skema eksplisit dilakukan bertahap (bagian 9).

### 3.2 Tabel registri (inti) [RANCANGAN]

```sql
-- katalog modul dan versi (isi dari manifest)
core_module_catalog   (module_id TEXT PK, kind TEXT, publisher TEXT, category TEXT, created_at)
core_module_versions  (module_id, version, manifest JSONB, package_sha256, signature,
                       status CHECK ('AVAILABLE','DEPRECATED','YANKED'), published_at,
                       PRIMARY KEY (module_id, version))

-- tingkat instance: apa yang sudah disediakan dan versinya
core_instance_modules (module_id PK, installed_version, state CHECK ('INSTALLED','UPGRADING','FAILED'),
                       runtime_model, schema_name, installed_at, installed_by)

-- riwayat migrasi per modul (menggantikan peran _sqlx_migrations untuk modul)
core_module_migrations(module_id, version, name, checksum, applied_at, execution_ms,
                       PRIMARY KEY (module_id, version, name))

-- tingkat ruang kerja: memperluas core_workspace_modules [AKTUAL]
ALTER TABLE core_workspace_modules
  ADD COLUMN installed_version TEXT,
  ADD COLUMN state TEXT NOT NULL DEFAULT 'ACTIVE'
      CHECK (state IN ('INSTALLING','ACTIVE','INACTIVE','ARCHIVED','PURGED','FAILED')),
  ADD COLUMN data_policy TEXT NOT NULL DEFAULT 'DEACTIVATE'
      CHECK (data_policy IN ('DEACTIVATE','ARCHIVE','PURGE')),
  ADD COLUMN settings JSONB NOT NULL DEFAULT '{}';
-- is_enabled [AKTUAL] diturunkan dari state = 'ACTIVE' (kompatibilitas satu rilis)

-- operasi (jejak dan dapat dilanjutkan)
core_module_operations(id UUID PK, scope_type, scope_id, module_id, op CHECK ('INSTALL','UPGRADE','DISABLE','ENABLE','ARCHIVE','PURGE','RESTORE'),
                       from_version, to_version, status CHECK ('PLANNED','RUNNING','DONE','FAILED','ROLLED_BACK'),
                       plan JSONB, steps JSONB, requested_by UUID, started_at, finished_at, error TEXT)

-- arsip hasil pencopotan
core_module_archives  (id UUID PK, scope_type, scope_id, module_id, module_version, schema_version,
                       file_id UUID, checksum, row_counts JSONB, created_at, expires_at)

-- grup
core_module_groups        (group_id TEXT PK, kind CHECK ('bundle','suite'), manifest JSONB)
core_workspace_groups     (scope_type, scope_id, group_id, installed_at, PRIMARY KEY (scope_type,scope_id,group_id))

-- kapabilitas lembaga dan jenis
core_institution_types        (code PK, category, name, active)
core_institution_capabilities (institution_id, capability, enabled, PRIMARY KEY (institution_id, capability))

-- domain (blueprint §6.2) dan berbagi data (blueprint §8.2)
core_domain_bindings, core_sharing_policies, core_sharing_access_log
-- fitur mobile (blueprint §11.3)
core_mobile_feature_policies
```

Catatan: `core_workspace_modules` (kolom saat ini: `scope_type`, `scope_id`, `module_code`, `is_enabled`, `installed_by_user_id`, `installed_at`, `updated_at`, unik `(scope_type, scope_id, module_code)`) dan `core_module_placements` [AKTUAL] dipertahankan dan diperluas, bukan diganti.

### 3.3 Role dan hak akses

| Role | Hak |
|---|---|
| `edutren_migrator` | pemilik skema; menjalankan migrasi inti dan modul; tidak dipakai saat runtime |
| `edutren_app` | `NOSUPERUSER NOBYPASSRLS`; DML pada skema modul yang terpasang; `search_path` mencakup `core` dan skema modul terpasang |
| `edutren_mod_<modul>` (sidecar) | hanya skema modulnya + `SELECT` terbatas pada tampilan/fungsi `core` yang dideklarasikan (mis. `core.people_lookup`) |

---

## 4. Entitas Inti Orang (DB-A6) [KEPUTUSAN]

Masalah: 73% FK lintas modul menunjuk `students` atau `employees`. Opsi:

| Opsi | Cara | Kelebihan | Kekurangan |
|---|---|---|---|
| **A. Modul inti yang tak dapat dicopot** | `students` dan `employees` dianggap "modul kernel": boleh dipasang/dicopot tetapi diblokir selama ada dependen; tabelnya `public_tables` | perubahan terkecil; sesuai kode sekarang | `students` tidak bisa dicopot dari lembaga yang memakai LMS; modul lain tetap terikat pada struktur tabel modul itu |
| **B. Person di inti + profil di modul** (rekomendasi) | `core.persons` (sudah ada `core_persons`) menjadi satu-satunya rujukan orang; modul lain memegang `person_id`. Peran (peserta didik, pegawai, wali) dinyatakan di `core.person_roles(person_id, role_type, org_unit_id, status, since, until)`. Modul `students`/`employees` menyimpan atribut khusus (kelas, jabatan) di tabel profil yang merujuk `person_id` | modul lain tidak bergantung pada modul `students`/`employees`; mendukung satu orang berperan ganda (guru sekaligus wali, mahasiswa sekaligus asisten); cocok dengan BR-IDN-01 dan lintas lembaga | perlu migrasi bertahap atas 33 FK |
| **C. Referensi lunak penuh** | tanpa FK, validasi lewat port | paling longgar | integritas referensial hilang; banyak kode validasi |

Rekomendasi **B** (diterima untuk dikerjakan bertahap; keputusan K-23 menunggu persetujuan akhir), dengan aturan:
1. Kolom `student_id`/`employee_id` pada modul lain diganti `person_id` (FK ke `core_persons`), ditambah **role check** lewat port `people.assert_role(person_id, role, scope)` pada penulisan.
2. Tampilan nama/identitas memakai **snapshot** pada baris (mis. `student_name`) atau join melalui fungsi `core.people_lookup` yang hanya mengembalikan kolom minimal (sesuai BR-CARD-02: tanpa NIK/alamat).
3. `person_roles` memuat kelas/rombel? **Tidak**: rombel tetap milik `academic` (`study_group_memberships.person_id`), agar `students` tidak dibutuhkan untuk akademik.
4. Entitas inti lain bila diperlukan: `core.org_units` (fakultas, prodi, asrama sebagai satuan organisasi), `core.academic_periods` (periode dipakai `academic`, `attendance`, `payroll`, `qa`; saat ini milik `academic`). Keputusan per entitas didokumentasikan di ADR terpisah.

5. **Lembaga mandiri yang bergabung ke yayasan kemudian** (blueprint §8.6): profil orang tetap dimiliki lembaga; rekonsiliasi membuat **tautan** `core_person_links(foundation_person_id, institution_person_id, matched_by, status)` tanpa memindahkan kepemilikan. Pembaruan lintas lembaga hanya lewat kebijakan berbagi. Saat lembaga lepas, tautan dihapus dan tiap pihak tetap memegang salinannya sendiri.

Kompatibilitas: `mod_students.person_id` dan `mod_employees.person_id` sudah ada dan terisi oleh `edutren_ensure_person` pada pembuatan baru; backfill diperlukan untuk baris lama (kolom masih nullable).

---

## 5. Aturan Referensi Antar Modul

```
Referensi X → Y ?
 ├─ Y entitas inti (person, org_unit, period, user, file)  → FK ke core, boleh
 ├─ X dan Y satu modul                                      → FK, boleh
 ├─ X requires Y (dependensi keras) dan target ∈ Y.public_tables
 │     → FK boleh (Y diblokir dicopot selama X terpasang); catat di manifest
 ├─ X recommends Y (dependensi lunak)
 │     → referensi lunak: (ref_type, ref_id) tanpa FK + port/event; tampilan lewat snapshot
 └─ selain itu                                              → dilarang (lint CI)
```

Pembacaan data modul lain:
- **Sinkron**: lewat **port** (kontrak fungsi/endpoint internal), bukan `SELECT` ke tabel orang lain.
- **Asinkron**: lewat **event** + **proyeksi lokal** (tabel read-model milik modul pembaca yang diisi event).
- Jangan menjalankan `INSERT/UPDATE` ke tabel milik modul lain (saat ini `time_off` menulis `mod_attendance`; menjadi port `attendance.record_leave`).

### 5.1 Klasifikasi 45 FK lintas modul saat ini

| Pasangan | Jumlah FK | Jenis | Tindakan |
|---|---:|---|---|
| academic → students | 3 | kernel orang | beralih ke `person_id` (DB-A6) |
| academic → employees | 3 | kernel orang | idem |
| appraisals → employees | 1 | kernel orang | idem |
| boarding → students | 4 | kernel orang | idem |
| cbt → students | 1 | kernel orang | idem |
| counseling → students / employees | 5 / 1 | kernel orang | idem |
| elearning → students | 1 | kernel orang | idem |
| expenses → employees | 1 | kernel orang | idem |
| industry → students | 1 | kernel orang | idem |
| invoicing → students | 1 | kernel orang | idem |
| library → students | 2 | kernel orang | idem |
| payroll → employees | 1 | kernel orang | idem |
| recruitment → employees | 1 | kernel orang (konversi) | idem; `converted_employee_id` → `converted_person_id` |
| student_affairs → students / employees | 3 / 1 | kernel orang | idem; pembina ekskul → `person_id` |
| time_off → employees | 3 | kernel orang | idem |
| cbt → academic | 1 | hard dependency | pertahankan; `academic.study_groups` jadi `public_tables` |
| elearning → academic | 1 | hard dependency | idem |
| teaching_modules → academic | 2 | hard dependency | idem |
| higher_ed → academic | 2 | satu `ModuleCode` | pertahankan; ditinjau di F4.02 |
| blog → website | 2 | satu crate | pertahankan |
| expenses → approvals | 1 | hard dependency | pertahankan; `approval_requests` jadi `public_tables` (atau referensi lunak + event) |
| letters → sign | 1 | **soft** (kolom nullable) | ubah jadi referensi lunak (`sign_document_id` tanpa FK) |
| pos → inventory | 1 | **soft** (`item_id` nullable sejak BR-OPS-01) | referensi lunak |
| lppm → quality_assurance | 1 | **tidak dideklarasikan** | referensi lunak atau nyatakan `requires` |

Hasil: dari 45 FK, **33 berpindah ke `person_id` inti**, **8 dipertahankan sebagai dependensi keras yang dideklarasikan** (6 academic + 2 blog) plus `expenses→approvals` (1), dan **3 menjadi referensi lunak** (letters, pos, lppm). (33 + 8 + 1 + 3 = 45.)

### 5.2 Pembacaan SQL langsung yang harus diganti (21 tabel)

| Modul pembaca | Tabel modul lain | Pengganti |
|---|---|---|
| academic, appraisals, counseling, expenses, payroll, time_off | `mod_employees` | `core.people_lookup` / port `people` |
| academic, boarding, counseling, invoicing, repository | `mod_students` | idem |
| cbt | `edu_study_group_memberships` | port `academic.group_members` (hard dependency) |
| teaching_modules | `edu_schedules`, `edu_study_groups`, `lms_courses`, `lms_lessons` | port `academic.*`, `elearning.publish_lesson` |
| expenses | `mod_approval_requests` | port `approvals.status` |
| payroll | `mod_expense_claims` | port `expenses.reimbursable(period)` + event |
| repository | `pt_theses` | port `academic.theses` atau event `academic.thesis.final.v1` |
| time_off | `mod_attendance` | port `attendance.record_leave` dan `attendance.has_records` |
| wallet | `mod_id_cards` | port `cards.is_active(uid)` |

---

## 6. Migrasi Per Modul

### 6.1 Struktur

```
core/migrations/            dijalankan saat gerbang start (maju-saja), tercatat di _sqlx_migrations [AKTUAL]
modules/<id>/migrations/    V1.0.0__init.sql, V1.1.0__add_x.sql, …  (dalam paket modul)
```

- Setiap berkas hanya boleh membuat/ubah objek di skema modul (`m_<id>`) dan memakai tabel inti yang dideklarasikan.
- Runner: membaca daftar migrasi dari paket, memeriksa `core_module_migrations`, menerapkan yang belum (satu transaksi per berkas; DDL PostgreSQL bersifat transaksional), mencatat checksum; kunci advisory per modul mencegah dua instance menjalankan bersamaan. Pada Rust, dapat memakai `sqlx::migrate::Migrator` yang memuat dari direktori saat runtime atau runner sendiri; verifikasi API pada versi sqlx yang dipakai.
- **Checksum berubah** pada migrasi yang sudah diterapkan → pasang/upgrade ditolak.
- **Kompatibilitas versi**: modul `X@a.b` hanya diterapkan bila `core.min_core` terpenuhi; upgrade inti tidak boleh merusak modul yang terpasang (N−1).

### 6.2 Expand/contract

| Langkah | Contoh: `invoices.student_id` → `person_id` |
|---|---|
| Expand | tambah kolom `person_id` nullable + indeks; tulis ganda (`student_id` dan `person_id`); backfill dari `mod_students.person_id` |
| Migrate | pembaca beralih ke `person_id`; uji paritas |
| Contract | `person_id NOT NULL`; hapus FK dan kolom `student_id` pada rilis berikutnya |

### 6.3 Pasang dan copot terhadap database

| Operasi | Instance | Ruang kerja |
|---|---|---|
| Pasang | buat skema `m_x` bila belum ada, jalankan migrasi, buat role/izin, daftarkan RLS | baris `core_workspace_modules`, seed data awal |
| Nonaktifkan | — | `state = INACTIVE` (data utuh) |
| Arsipkan | — | `export` seluruh baris ruang kerja → NDJSON per tabel + manifest (versi skema, jumlah baris, checksum) → `core_module_archives`; `state = ARCHIVED` |
| Hapus permanen | hanya bila tidak ada ruang kerja pemakai: `DROP SCHEMA m_x CASCADE` setelah cadangan | hapus baris ruang kerja berurutan menurut graf FK (anak lebih dulu), kecuali `protected_tables`; verifikasi jumlah baris; `state = PURGED` |
| Pasang ulang dari arsip | pastikan versi skema arsip kompatibel | impor arsip (idempoten per `id`) |

Aturan penghapusan: tidak pernah menghapus tabel `ledger`/`protected` (jurnal posted, dokumen tersegel, audit, pembayaran) kecuali kebijakan retensi hukum telah lewat dan disetujui admin yayasan; sebagai gantinya data tetap tersimpan sebagai arsip baca-saja.

---

## 7. Tenancy, RLS, dan Indeks (standar)

Dibangkitkan dari manifest (`tenant_column: scope`) oleh generator migrasi:

```sql
-- kolom
scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION','INSTITUTION')),
scope_id   UUID        NOT NULL,
-- RLS
ALTER TABLE m_x.t ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_x.t FORCE  ROW LEVEL SECURITY;               -- bagian dari F1.04
CREATE POLICY tenant_isolation ON m_x.t
  USING (core.scope_allowed(scope_type, scope_id));          -- fungsi inti, STABLE
-- indeks
CREATE INDEX ON m_x.t (scope_type, scope_id, id);            -- keyset (UUIDv7)
```

Tabel anak tanpa kolom tenant memakai kebijakan `EXISTS` ke induk (pola yang sudah ada [AKTUAL]) — tetapi lebih baik tetap membawa `scope_*` agar kebijakan murah dan ekspor/purge per ruang kerja sederhana. Kolom standar lain: `created_at`, `updated_at`, `created_by`, `deleted_at` (bila soft delete diperlukan).

---

## 8. Berbagi Data Yayasan dan Database

Prinsip (blueprint §8): tidak ada query lintas scope di modul. Mekanisme:
1. Modul mendeklarasikan **dataset** dan menyediakan **read model** (fungsi/tampilan) per dataset yang membaca hanya data ruang kerja pemiliknya.
2. **Sharing Gateway** (inti) memeriksa `core_sharing_policies` (persetujuan dua sisi, mode, masker kolom, filter baris, masa berlaku), memanggil read model dalam konteks tenant **pemilik data**, menerapkan masker, lalu mencatat `core_sharing_access_log`.
3. Mode `AGGREGATE` mengembalikan agregat (hitung, jumlah) tanpa baris individu; `READ` memakai `field_mask`; `READ_WRITE` hanya untuk dataset yang eksplisit mengizinkan dan melalui port tulis modul pemilik.
4. Lintas instance: tidak dilanjutkan (K-67; tidak ada federasi antar-instalasi).

Pelepasan lembaga dari yayasan (BR-ORG-05): data lembaga tidak berpindah; hanya kebijakan berbagi dicabut dan akses yayasan berakhir; salinan agregat yang sudah dihasilkan yayasan tunduk pada kebijakan retensi.

---

## 9. Rencana Migrasi dari Database Sekarang

Prinsip: **bertahap, kompatibel, dapat dibatalkan**; tidak ada tahap yang mengubah perilaku fungsional sebelum ada uji pelindung.

| Fase | Isi | Risiko dan pengaman | Tugas |
|---|---|---|---|
| **P0** | Baseline: jalankan seluruh test dan migrasi dari nol; snapshot database uji berisi data tiap modul; uji lintas tenant | tanpa baseline tidak ada pembanding paritas | F0.11, F1.04 |
| **P1** | Metadata kepemilikan: manifest 36 modul awal (per 2026-12-21 sudah menjadi **63 kode modul** / 67 manifest) dengan `data.tables` (pemetaan prefiks → modul dari pemindaian ini); tabel registri (`core_module_catalog` dst.); `core_module_migrations` diisi dari migrasi yang ada (backfill, ditandai `legacy`) | hanya menambah tabel | F3.04, F3.09 |
| **P2** | **Lint DB** di CI: daftar FK lintas modul dibekukan sebagai "daftar hutang" (85 entri per `fkscan.py` 2026-12-19); FK baru lintas modul gagal CI; pembacaan SQL lintas modul baru gagal CI | mencegah hutang bertambah | F3.01 |
| **P3** | Kernel orang: backfill `person_id` pada seluruh baris `mod_students`, `mod_employees`, `mod_applicants`; `core_person_roles`; port `people.*` | backfill besar → batch, tanpa kunci panjang | F2.05 |
| **P4** | Expand/contract per pasangan FK kernel (33 FK) berurutan menurut jumlah pemakai; mulai dari modul yang paling sedikit terikat (industry, library, invoicing), akhiri dengan academic dan counseling | paritas data dan dua-tulis; rollback = kembali membaca kolom lama | F3.01 |
| **P5** | Ubah 3 FK lunak (letters, pos, lppm) menjadi referensi lunak; ganti 21 pembacaan SQL lintas modul dengan port/event | setiap penggantian disertai uji kontrak | F3.01, F3.01 |
| **P6** | **Pindah skema**: `ALTER TABLE … SET SCHEMA m_x` per modul (operasi metadata cepat); atur `search_path` role aplikasi sehingga SQL tanpa nama skema tetap bekerja; tambahkan tampilan kompatibilitas bila ada alat luar yang memakai nama lama | `search_path` menghindari penulisan ulang sekaligus atas 626 titik panggilan `sqlx::query*` (534 baris SQL di crate modul); kualifikasi skema dilakukan bertahap | F3.01 |
| **P7** | Runner migrasi per modul + pemasangan modul pada tingkat instance (skema dibuat saat pasang, bukan saat start); migrasi baru modul masuk ke paket, bukan folder global | `sqlx::migrate!` global tinggal untuk inti | F3.09 |
| **P8** | Arsip/ekspor/purge per ruang kerja; uji pasang–copot–pasang; role sidecar per modul | uji pada salinan data; cadangan wajib sebelum purge | F2.01, F3.09 |
| **P9** | Pencabutan tampilan kompatibilitas dan `search_path` lebar; semua kueri memakai skema eksplisit | akhir migrasi | F3.01 |

Catatan teknis penting:
- Kueri SQL adalah string runtime: 0 pemakaian makro `query!`/`query_as!`/`query_scalar!` dan 626 titik panggilan `sqlx::query*` [AKTUAL], sehingga memindahkan tabel antar skema tidak memerlukan regenerasi metadata compile-time.
- `ALTER TABLE … SET SCHEMA` memindahkan indeks, constraint, dan trigger bersama tabelnya; fungsi/trigger yang dirujuk namanya perlu diperiksa (mis. `edutren_block_sealed_change`, `edutren_journal_append_only` pada `20261207000010`).
- Partisi `core_audit_logs` tetap di inti.

---

## 10. Uji dan Perkakas

| Uji/perkakas | Isi |
|---|---|
| Migrasi dari nol dan dari snapshot N−1 | berjalan di CI untuk inti dan setiap modul |
| Pasang → nonaktifkan → pasang ulang → arsipkan → pasang dari arsip | data identik (hash per tabel) |
| Lint DB | `tools/analysis/db_lint.py` terhadap daftar beku `tools/analysis/db_debt.json`: tabel tanpa pemilik, tabel ber-tenant tanpa RLS/FORCE, FK lintas modul tak terdeklarasi, `f64` untuk uang, SQL lintas modul, migrasi campur modul |
| Uji lintas tenant | F1.04, dijalankan juga setelah setiap pemindahan skema |
| Uji kontrak port/event | skema JSON dan perilaku konsumen idempoten |
| Pemantauan | ukuran per modul/ruang kerja, bloat, migrasi tertunda, operasi yang gagal |
| Cadangan | `pg_dump -n m_x` untuk modul, PITR untuk seluruh basis; uji pemulihan modul tunggal (F3.09) |

---

## 11. Risiko dan Pertanyaan Terbuka

| No | Risiko / pertanyaan | Penanganan |
|---|---|---|
| R1 | Backfill `person_id` pada data nyata dapat berbeda (NIK kosong, duplikat) | profil data lebih dulu; laporan anomali; tidak mengubah data tanpa persetujuan |
| R2 | Dua-tulis selama expand dapat menimbulkan selisih | uji paritas otomatis; jendela singkat; tampilan pembanding |
| R3 | Pemisahan skema memerlukan penyesuaian alat luar (BI, skrip) | tampilan kompatibilitas sementara; komunikasi |
| R4 | Purge per ruang kerja pada tabel besar | batch, kunci ringan, jendela pemeliharaan |
| R5 | Sidecar di node lain membutuhkan koneksi DB sendiri | role per modul; koneksi lewat pooler; pertimbangkan akses hanya lewat API inti untuk modul pihak ketiga (D-01) |
| Q1 | Entitas inti tambahan (`org_units`, `academic_periods`)? | ADR per entitas (bagian 4) |
| Q2 | Satu database untuk semua tenant atau opsi database khusus (D-09)? | menentukan tabel penempatan |
| Q3 | Retensi hukum atas data keuangan/akademik/BK (D-07) | menentukan `protected_tables` dan `retention_days` |
| Q4 | Modul pihak ketiga boleh punya skema sendiri? (D-01) | bila ya: sandbox role, kuota, tinjauan migrasi |
