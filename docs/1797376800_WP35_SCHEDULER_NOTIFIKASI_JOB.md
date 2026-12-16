# WP-3.5 — Scheduler Ber-kunci DB, Layanan Notifikasi, dan Job Inti

- **Tanggal**: 2026-12-15
- **Milestone**: M3
- **Tugas**: T-080, T-081, T-082
- **Keputusan terkait**: K-30 (scheduler ber-kunci DB, cron UTC, pengiriman lewat outbox)

## Tujuan

Pekerjaan berkala (pengingat tagihan, rekonsiliasi, penyusutan, pembersihan) berjalan aman di
lebih dari satu instance tanpa saling menimpa, dan notifikasi (in-app, email, push) terkirim
lewat outbox dengan percobaan ulang yang sama seperti integrasi lain.

## Yang dikerjakan

### T-080 — Kerangka scheduler

- Migrasi `20261210000051_scheduler_notifications_jobs.sql`:
  - `core_scheduled_jobs` (`code`, `name`, `module_code`, `cron`, `enabled`, `next_run_at`,
    `locked_by`, `locked_until`, `last_run_at`, `last_status`, `attempts`, `last_error`, `run_count`).
  - `core_job_runs` (`job_id`, `status`, `started_at`, `finished_at`, `duration_ms`, `rows_affected`, `error`).
- `edutren-core/src/scheduler/mod.rs`:
  - `JobRegistry` (`Arc<RwLock<BTreeMap>>`) — job inti didaftarkan saat start; gateway dapat
    menambah job modul lewat `register` sebelum runner berjalan.
  - `next_after` menerima cron 5 kolom gaya Unix dan menormalkannya ke 6 kolom (detik = 0)
    yang diminta crate `cron`; evaluasi **UTC**.
  - `claim` memakai `FOR UPDATE SKIP LOCKED` + `locked_until` (lease `SCHEDULER_LEASE_SECS`,
    bawaan 300 detik), sehingga dua instance tidak menjalankan job yang sama (diuji dengan dua
    `tick` serentak pada satu process; kunci tetap di level DB).
  - Job gagal dicatat di `core_job_runs` **dan** `last_status`/`last_error`, lalu dijadwalkan
    ulang dengan backoff eksponensial 1, 2, 4, … menit (batas 1 jam).
  - `sync_definitions` meng-upsert definisi job dari registri tanpa menimpa `cron`/`enabled`
    yang sudah diatur operator.
  - Log terstruktur (`tracing`) per job: kode, durasi, jumlah baris, galat.
- `AppState` mendapat `jobs: JobRegistry` dan `instance_id` (`HOSTNAME:pid`); server memanggil
  `scheduler::spawn` setelah katalog modul tersinkron.
- Konfigurasi: `SCHEDULER_INTERVAL_SECS` (bawaan 30), `SCHEDULER_LEASE_SECS` (bawaan 300),
  `SMTP_HOST/PORT/USERNAME/PASSWORD/FROM`, `FCM_SERVER_KEY`.

### T-081 — Layanan notifikasi

- Migrasi `000051` menambah `core_notifications.event_code`/`dedupe_key`/`payload` dengan indeks
  unik `(scope_id, dedupe_key)`, serta tabel `core_notification_preferences`,
  `core_push_tokens`, dan `core_notification_templates` + tiga template awal.
- `edutren-core/src/notifications.rs`:
  - `Channel` (`IN_APP`, `EMAIL`, `PUSH`) dengan parse ketat.
  - `render_template` mengisi `{{kunci}}`; placeholder tanpa nilai dibiarkan terlihat.
  - `publish` — dipanggil di dalam transaksi tenant pemanggil: menyisipkan satu baris in-app
    (dengan dedupe), lalu menaruh email/push di `core_integration_outbox` target
    `notifications`. Preferensi pengguna menentukan kanal; kanal per peran hanya in-app
    (tidak ada penerima tunggal).
  - `GET/PUT /api/v1/notifications/preferences` — preferensi per pengguna per ruang kerja.
  - `POST /api/v1/notifications/push-tokens` — token perangkat; token unik diperbarui
    (dipindah ke pengguna/ruang kerja terakhir), diaudit.
- Hook approval (`mod-approvals`): `issue_request_with_category` mengirim
  `approval.request.created` ke peran approver tahap pertama (dari `mod_approval_steps`,
  cadangan `INSTITUTION_ADMIN`); `decide_request` mengirim `approval.request.decided` ke
  pemohon setiap keputusan tahap. Keduanya memakai transaksi keputusan yang sama.
- Worker gateway (`bins/edutren-server/src/notifications.rs`): email lewat SMTP (`lettre`,
  STARTTLS atau relay port 465) dan push lewat FCM HTTP; bila `SMTP_HOST`/`FCM_SERVER_KEY`
  kosong, pengiriman **dilewati tanpa galat** (instalasi tanpa email/push tetap jalan).
  Kegagalan transport menjadi galat outbox → percobaan ulang/dead-letter T-030.

### T-082 — Job terjadwal inti

Setiap job menerima `now` eksplisit (`Utc::now()` hanya di handler registri) sehingga uji
memakai jam tetap.

| Kode | Jadwal | Perilaku |
|---|---|---|
| `invoicing.due_reminders` | harian 01:00 | tagihan `UNPAID`/`PARTIAL` dengan `due_date` ≤ 3 hari; satu notifikasi per tagihan per tenggat (`dedupe_key`), tipe `WARNING` |
| `invoicing.reconcile` | tiap jam | `paid_minor`/`status` dihitung ulang dari `mod_invoice_payments` (`paid_at <= now`); hanya baris menyimpang yang ditulis |
| `wallet.daily_reset` | harian 17:05 | memverifikasi tidak ada dompet menyimpan `spent_today_minor` dengan `spending_date` basi; selisih dicatat sebagai peringatan (penghitung dibaca ulang saat dipakai) |
| `assets.depreciation` | tanggal 1, 17:30 | menyusutkan garis lurus bulan sebelumnya, dibatasi sisa nilai perolehan; idempoten `UNIQUE (asset_id, period)` |
| `core.idempotency_cleanup` | tiap jam :15 | menghapus `core_idempotency_keys` lebih tua dari 24 jam |

- Migrasi `20261210000052_invoice_due_date.sql` menambah `mod_invoices.due_date` (NOT NULL,
  backfill `created_at` tanggal Jakarta + 30 hari) dan indeks parsial untuk job pengingat.
- Migrasi `20261210000054_invoice_due_date_default.sql` memberi tenggat bawaan 30 hari agar
  jalur tulis tagihan yang belum mengenal kolom ini tetap berjalan.
- Migrasi `20261210000053_asset_depreciations.sql` membuat `mod_asset_depreciations`
  (RLS + `FORCE`, kebijakan anak lewat `mod_assets`).

## Uji

- Unit: `edutren-core` — normalisasi cron/`next_after`, backoff `retry_delay_secs`,
  `previous_month` lintas tahun, tanggal Jakarta, template/`Channel`.
- Uji DB `backend/tests/tenant/tests/scheduler.rs`:
  - dua `tick` serentak → job hanya sekali, `core_job_runs` `SUCCEEDED`, kunci lepas;
  - job gagal → `FAILED`, `attempts` naik, jadwal ulang ≤ backoff;
  - preferensi email mati → tidak ada antrean, dinyalakan → satu antrean, dedupe menolak ganda;
  - job inti pada data uji dengan jam tetap (pengingat + dedupe, rekonsiliasi, dompet basi,
    penyusutan idempoten, pembersihan kunci);
  - approval: approver menerima `approval.request.created`, pemohon `approval.request.decided`.

## Gate (tanpa build)

| Perintah | Hasil |
|---|---|
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --workspace --all-targets -j 1 -- -D warnings` | 0 |
| `cargo test -p <paket> --lib -j 1` (semua paket) | ok (edutren-core 60 — 8 baru; edutren-shared 42; modul 1–10; `edutren-server` tanpa target lib) |
| `cargo test -p edutren-tenant-tests --test scheduler -- --test-threads=1` | 5/5 |
| 16 berkas uji DB tenant | 46/46 (billing 6, scheduler 5, crud_approval 5, module_registry 4, outbox 3, cross_tenant 3, wp23 3, wp24_data 3, dst.) |
| `bun run check-types` | 5/5 |
| `inventory.py` + `check_endpoint_guards.py` | 200/200 tulis ber-guard+audit, 177/177 baca ber-guard |
| `db_lint.py` | OK |
| `scope_lint.py` | 121 temuan (baseline 122) |
| `check_plan.py` | 129/129 tugas, 46 WP |
| `validate_manifests.py` | OK (6 manifest; peringatan placeholder sha256 `pddikti_connector` sudah ada sebelumnya) |
| `check_event_contracts.py` / `check_module_conformance.py` / `gen_module_openapi.py --check` | 2 event 0 masalah; 35/35 lulus; 257 operasi, 0 basi |

## Catatan dan batasan

- **Cron dievaluasi dalam UTC.** Crate `cron` tidak mendukung prefiks `TZ=`, dan hanya bentuk
  5 kolom yang dinormalkan. `0 1 * * *` berarti 08:00 WIB. Operator menulis jadwal dalam UTC;
  zona lembaga hanya dipakai untuk aritmetika tanggal (pengingat, dompet, penyusutan).
- **Rekonsiliasi gateway** dan **retry PDDIKTI terjadwal** belum menjadi job: keduanya menunggu
  penyedia gateway (K-10, WP-10.2) dan pemisahan transport `mod-pddikti` menjadi fungsi yang
  dapat dipanggil scheduler. `JobRegistry::register` sudah tersedia agar gateway/modul dapat
  mendaftarkannya tanpa mengubah inti.
- **Metrik**: yang ada adalah log terstruktur per job dan tabel `core_job_runs`; belum ada
  ekspor Prometheus karena repo belum punya pipeline metrik.
- **APNs** belum diimplementasikan; push memakai FCM HTTP lama (`FCM_SERVER_KEY`). Kanal
  in-app/email/push dipilih per pengguna; notifikasi per peran hanya in-app.
- **`mod_invoices.due_date`** belum diterima dari API pembuatan tagihan (modul masih memakai
  bawaan 30 hari). Menambah parameter itu adalah perubahan kontrak modul `invoicing`, di luar
  T-082.
- Uji DB di mesin ini dijalankan per berkas dengan `--test-threads=1`; `cargo test --workspace`
  penuh gagal karena batas linker/Podman (`LNK1102`/`PoolTimedOut`), bukan karena kode.
