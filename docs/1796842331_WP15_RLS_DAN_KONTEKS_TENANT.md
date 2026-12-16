# WP-1.5 — Role Database Non-Owner, FORCE RLS, dan Konteks Tenant per Request

## Informasi Task
- ID: 1796842331
- WP: WP-1.5
- Tugas: T-020, T-021
- Status: DONE (jalur sidecar belum dijalankan end-to-end; dicatat sebagai celah)
- Dibuat: 2026-12-09T18:52:11+07:00
- Agent/Pengembang: AI agent (OpenCode)

## Deskripsi Permasalahan
Koneksi aplikasi memakai role pemilik tabel (`edutren`) sehingga kebijakan RLS
tidak pernah dievaluasi. Banyak handler memakai `&state.pool` tanpa menyetel
`app.current_*`; bila RLS dinyalakan apa adanya, handler tersebut membaca 0 baris.
Akibatnya isolasi tenant sepenuhnya bergantung pada predikat scope di aplikasi
(T-022), dan satu query yang lupa scope = kebocoran lintas lembaga.

## Fitur/Target
- [x] Dua role: `edutren_app` (DML, `NOSUPERUSER NOBYPASSRLS`) dan
      `edutren_migrator` (pemilik skema, menjalankan migrasi).
- [x] `FORCE ROW LEVEL SECURITY` pada seluruh 129 tabel ber-RLS.
- [x] `DATABASE_URL` (app) terpisah dari `MIGRATION_DATABASE_URL` (migrator) pada
      compose, installer, dan `.env.example`.
- [x] Konteks tenant otomatis per koneksi dari klaim JWT; `&state.pool` tetap
      terfilter RLS tanpa membuka transaksi sendiri.
- [x] Koneksi `edutren_app` tanpa konteks membaca 0 baris dari tabel modul.

## Solusi & Rencana
1. Migrasi `20261210000011_rls_app_role.sql`:
   - membuat role `edutren_app`/`edutren_migrator` bila belum ada, memberi
     `GRANT` DML + sequence + execute, dan `ALTER DEFAULT PRIVILEGES` untuk tabel
     baru;
   - loop dinamis `ALTER TABLE … FORCE ROW LEVEL SECURITY` untuk semua tabel
     yang sudah ber-RLS.
2. `edutren-core/src/tenant.rs`: task-local `TenantContext` (`foundation_id`,
   `institution_id`, `bypass`).
3. `create_pg_pool` memakai `before_acquire` untuk menulis GUC `app.current_*`
   per checkout dari konteks task yang sedang berjalan (jalur yang memang
   diizinkan T-021: "set_config di after_connect/per-checkout").
4. `middleware::tenant_scope` (layer aplikasi) men-decode token dan mengisi
   task-local; `middleware::public_scope` memberi bypass hanya pada router
   publik (verifikasi tanda tangan, website, OAI) — rute publik lain memakai
   `begin_system_tx` secara sadar.
5. `main.rs`: migrasi dijalankan pada `MIGRATION_DATABASE_URL` di dalam scope
   bypass (migrator tetap tunduk FORCE, jadi data migration butuh bypass).
6. Sidecar (`module-host`) menerima token yang diteruskan inti; `tenant_scope`
   dipasang juga di sana dan `public_scope` pada router publiknya.
7. `installer.rs`: menyediakan dua password acak, membuat kedua role, memindahkan
   kepemilikan database ke `edutren_migrator`, dan menulis kedua URL ke env.
8. `infra/postgres/init-rls-roles.sh` + compose selfhosted/saas: role dibuat saat
   volume database pertama kali diinisialisasi; password wajib lewat env.
9. `tools/analysis/db_lint.py` mengenali FORCE dinamis sehingga daftar beku
   `db_debt.json` turun ke `rls_no_force=0`.

## Progress
### Sudah Dikerjakan
- Migrasi, role, FORCE, pemisahan URL, installer, compose, init script.
- Konteks tenant per koneksi, middleware tenant/publik, migrasi ber-bypass.
- Sidecar diberi konteks tenant + bypass publik.
- `backend/tests/tenant` ditambah uji `role_aplikasi_tanpa_konteks_melihat_nol_baris`
  (3 uji total, database sungguhan).
- Verifikasi database kosong: 38 migrasi, 129 tabel FORCE, role `f,f`, role
  aplikasi melihat 0 baris tanpa konteks.

### Belum Dikerjakan (celah tercatat)
- Jalur sidecar belum dijalankan end-to-end di mesin ini (tidak ada proses
  sidecar aktif); penambahan layer tercakup `cargo check`/`clippy` saja.
- 5 tabel ber-scope belum ber-RLS (`core_context_memberships`,
  `core_mobile_brand_configs`, `core_workspace_domains`,
  `core_workspace_entitlements`, `core_workspace_modules`) — tetap dibekukan di
  `db_debt.json`; tabel konfigurasi lintas tenant ini perlu kebijakan khusus.
- `begin_system_tx` masih menjadi jalur bypass; penggunanya perlu dijaga agar
  tetap terbatas pada auth, lookup lintas tenant, dan rute publik.
- Matriks uji lintas tenant per endpoint masih 2 jalur (T-023).

## Bukti
- `cargo fmt --all -- --check` → exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings` → exit 0.
- `cargo test --workspace -j 1` → **149 lulus / 0 gagal / 120 suite**, exit 0.
- `cargo test -p edutren-tenant-tests -j 1` → 3 lulus, exit 0.
- Database kosong `edutren_fresh_rls`: `_sqlx_migrations` = 38, tabel
  `relrowsecurity AND relforcerowsecurity` = 129, `edutren_app`/`edutren_migrator`
  = `rolsuper=f, rolbypassrls=f`, `SET ROLE edutren_app; SELECT count(*) FROM
  mod_invoices` = 0.
- `python tools/analysis/db_lint.py --write` →
  `rls_no_force=0` (dari 129), `rls_missing=5`; pemeriksaan ulang `Status: OK`.
- `python tools/analysis/scope_lint.py` → 125 temuan = baseline, OK.
- `python tools/analysis/check_plan.py` → 129 tugas / 46 WP, OK.
- `python tools/analysis/check_endpoint_guards.py` → 179 baseline, 178 ber-guard, OK.

## Riwayat Pengerjaan
- 2026-12-09T18:52:11+07:00 — role non-owner + FORCE RLS + konteks tenant per
  koneksi; database kosong terverifikasi; semua gerbang hijau.
