# Desain Database (Database Design) — Edutren

Dokumen ini menjelaskan skema **PostgreSQL 17** sebagaimana dibangun oleh migrasi di `backend/migrations/` dan migrasi
modul di `core_module_migrations`. Angka diambil dari basis data dev pada 2026-12-19 dan dari alat audit. Rincian
per tabel ada di [`docs/system-analysis/03-data-model.md`](../system-analysis/03-data-model.md), yang sedang ditulis
ulang di F0.06.

---

## 1. Konvensi

1. **Kunci primer**: `UUID`. Kode membangkitkan UUIDv7 (83 berkas memanggil pembangkit v7).
2. **Uang**: bilangan bulat `BIGINT` dalam rupiah utuh. Kolom uang di migrasi memakai `BIGINT` (23 kolom), dengan
   sedikit `INTEGER` dan `NUMERIC`. Tidak ada kolom uang bertipe `REAL` atau `DOUBLE PRECISION`. Tipe float hanya
   dipakai untuk koordinat `latitude` dan `longitude` (`core_institutions`, absensi berbasis lokasi). Ini sejalan
   dengan NFR-INT-01.
3. **Kuantitas stok**: `INTEGER` atau `BIGINT` (`quantity`, `stock_qty`). Kuantitas pecahan (mis. 2,5 kg) **belum
   didukung**. Tidak ada dokumen bisnis yang mensyaratkannya. Bila dibutuhkan, perlu keputusan pemilik sebelum tipe
   diubah lewat migrasi baru.
4. **Tenant**: tabel ber-tenant memakai `scope_type` dan `scope_id` (Yayasan atau lembaga). Kebijakan RLS memakai
   konteks tenant yang dibawa per koneksi dari token.
5. **Migrasi**: migrasi inti di `backend/migrations/` (143 berkas SQL, terakhir `20261221000117_storage_email_version_demo.sql`).
   Migrasi lama tidak boleh diubah. Migrasi modul disimpan di `core_module_migrations` dan dijalankan oleh
   `edutren-core/src/migrate`.

---

## 2. Tata Letak Skema

| Skema | Isi | Jumlah (terverifikasi 2026-12-21) |
|---|---|---|
| `public` | Tabel inti dengan awalan `core_`, plus `_sqlx_migrations` | 69 `CREATE TABLE core_*` (dikurangi tabel yang dihapus migrasi K-67) |
| `m_<modul>` | Tabel modul; `MODULE_SCHEMAS` di `backend/crates/edutren-core/src/db.rs` | 51 skema `m_*` (+ `public` = 52 entri), 240 tabel modul (`module_facts.json`) |

Awalan tabel modul mengikuti domain modulnya (mis. `mod_`, `edu_`, `pt_`, `bk_`, `crs_`, `pst_`, `cbt_`, `pos_`, `lms_`, `saf_`, `qa_`, `hr_`, `rpt_`, `lib_`, `cms_`). Awalan `fin_`, `inv_`, dan `gov_` tidak dipakai di migrasi aktual.

Tabel modul tidak boleh mereferensi tabel modul lain lewat FK. Hitungan saat ini: 373 FK total, 91 ke `core_*`,
85 FK lintas modul (`fkscan.py`). Penghapusan 85 FK itu adalah F3.01.

---

## 3. Keamanan Baris (RLS)

- **Tabel modul**: 211 dari 211 memakai `FORCE ROW LEVEL SECURITY`.
- **Tabel inti**: 30 dari 66 memakai `FORCE`. Sisanya adalah tabel global (mis. `core_module_catalog`,
  `core_institution_types`) yang tidak memerlukan isolasi tenant, serta tabel ber-scope yang belum punya RLS. Empat
  tabel ber-scope yang belum punya RLS diidentifikasi di F1.04.
- Peran aplikasi `edutren_app` tidak memiliki `BYPASSRLS`. Peran `edutren`, yang dipakai URL dev dan uji
  tenant, **memiliki** `BYPASSRLS`. Karena itu uji tenant biasa tidak menegakkan RLS. Penegakan RLS diuji di
  `backend/tests/tenant/tests/cross_tenant.rs` dengan `SET ROLE edutren_app`.
- Hutang baca tanpa predikat tenant: **0 temuan** pada 250 tabel ber-scope (`scope_lint.py`, 2026-12-21).
- Hutang RLS pada `db_debt.json`: **0** tabel tanpa RLS, **0** tanpa `FORCE`, **0** tanpa policy (`db_lint.py`).

---

## 4. Kelompok Tabel Inti (`public`)

| Kelompok | Tabel |
|---|---|
| Organisasi | `core_foundations`, `core_institutions`, `core_institution_types`, `core_org_units`, `core_workspace_groups`, `core_workspace_domains`, `core_instance_modules` |
| Pengguna dan peran | `core_users`, `core_context_memberships`, `core_person_roles`, `core_custom_roles`, `core_custom_role_permissions`, `core_role_feature_grants` |
| Autentikasi | `core_refresh_tokens`, `core_login_attempts`, `core_user_mfa`, `core_mfa_recovery_codes`, `core_mfa_role_policies`, `core_activation_tokens` |
| Akun layanan dan SSO | `core_api_keys`, `core_service_accounts`, `core_sso_clients`, `core_sso_sessions`, `core_sso_auth_codes`, `core_sso_login_tickets`, `core_sso_upstream_policies` |
| Profil orang | `core_persons`, `core_person_links`, `core_person_documents`, `core_guardianships` |
| Modul | `core_module_catalog`, `core_module_versions`, `core_module_groups`, `core_module_group_members`, `core_module_placements`, `core_module_ports`, `core_module_operations`, `core_module_migrations`, `core_workspace_modules` |
| Mobile | `core_mobile_brand_configs`, `core_brand_assets`, `core_mobile_feature_policies`, `core_mobile_ota_channels`, `core_push_tokens` |
| Pemberitahuan dan pengaturan | `core_notifications`, `core_notification_templates`, `core_notification_preferences`, `core_announcements`, `core_settings`, `core_number_formats`, `core_sequences` |
| Audit dan berbagi | `core_audit_logs` (berpartisi), `core_sharing_policies`, `core_sharing_access_log` |
| Antrean dan jadwal | `core_integration_outbox`, `core_scheduled_jobs`, `core_job_runs`, `core_idempotency_keys` |
| Arsip dan lisensi | `core_tenant_archives`, `core_license_status` |

Relasi utama yang terverifikasi: `core_institutions.foundation_id` → `core_foundations`;
`core_persons` → `core_foundations` dan `core_institutions`; `core_context_memberships` → `core_users`,
`core_foundations`, dan `core_institutions`; `core_workspace_modules` → `core_users`.

Tabel yang **sudah dihapus** oleh migrasi `20261210000093_k67_cleanup.sql` dan tidak boleh dibuat ulang:
`core_workspace_entitlements` (langganan lama) dan `core_foundation_institution_links` (tautan antar-yayasan).

---

## 5. Audit, Partisi, dan Antrean

- **`core_audit_logs`** adalah tabel berpartisi (`relkind = p`), dengan partisi bulanan (`core_audit_logs_202612`,
  `_202701`, `_202702`, `_202703`, dan `_default`). Trigger `trg_audit_logs_append_only` menolak `UPDATE` dan `DELETE`
  (NFR-INT-04).
- **`core_integration_outbox`**, **`core_scheduled_jobs`**, dan **`core_job_runs`** mendukung antrean dan jadwal
  di PostgreSQL. Pengambilan kerja memakai `FOR UPDATE SKIP LOCKED`.
- **`core_idempotency_keys`** menyimpan hasil permintaan dengan `Idempotency-Key` (NFR-INT-03).
- Partisi lain (mis. absensi, POS, jurnal) belum ada dan menjadi target F6.06.

---

## 6. Target dan Tugas Terkait

| Item | Tugas |
|---|---|
| RLS untuk empat tabel ber-scope tanpa RLS | F1.04 |
| Hutang baca tanpa predikat tenant (112) | F1.03 |
| Penghapusan 85 FK lintas modul | F3.01 |
| Partisi tabel transaksi besar, materialized view, PgBouncer | F6.06 |
| Keputusan kuantitas pecahan pada stok | belum ditugaskan (lihat §1.3) |
