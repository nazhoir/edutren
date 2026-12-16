# WP-2.4 — Audit semua endpoint tulis, denda tanpa float, paginasi keyset, hash nota

## Informasi Task
- ID: 1796919381
- WP: WP-2.4
- Tugas: T-070, T-100, T-103, T-105
- Status: DONE (T-070: `before_state` hanya pada audit domain; lihat Belum Dikerjakan)
- Dibuat: 2026-12-10T23:16:21+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan

Terverifikasi 2026-12-10 sebelum perubahan:

- **T-070**: `inventory.py` → 185 endpoint tulis, hanya 11 yang memanggil
  `AuditRecorder`; `mod_wallet_transactions` tanpa pelaku; tidak ada endpoint baca
  audit; `core_audit_logs` hanya punya partisi `DEFAULT`.
- **T-100**: `mod-library` memakai `fine_amount: f64` di DTO, `parse_fine(Option<f64>)`,
  dan `fine_amount::float8` (melanggar GUIDELINE §3.4).
- **T-103**: daftar jurnal, tagihan, approval, pegawai berhenti di `LIMIT 200`
  tanpa cara menelusuri sisanya.
- **T-105**: `create_claim` hanya menolak `receipt_key` yang sama; kolom
  `receipt_sha256`, `receipt_number`, `duplicate_of_claim_id` tidak pernah diisi.
  Sistem tidak punya penyimpanan berkas, jadi server tidak pernah melihat isi nota.

## Fitur/Target
- [x] T-070: inventaris menunjukkan Audit = ya untuk semua (184) endpoint tulis; CI
      gagal bila ada endpoint tulis tanpa audit.
- [x] T-070: uji memastikan baris audit tercipta dengan pelaku, data sesudah, dan IP
      (payload rahasia disensor); request gagal tidak dicatat.
- [~] T-070: `before_state` — hanya pada audit domain yang membaca baris lama;
      audit gateway tidak mengisinya (lihat Belum Dikerjakan).
- [x] T-070: `mod_wallet_transactions.actor_user_id`; endpoint baca audit ADMIN
      ber-filter + keyset; partisi bulanan otomatis.
- [x] T-100: `grep -rn "f64" crates/modules | grep -i "fine\|amount"` kosong; denda
      Rp1.500,50 tersimpan tepat 150050 sen.
- [x] T-103: lebih dari 200 baris dapat ditelusuri lengkap; tanpa `OFFSET`.
- [x] T-105: nota sama (hash atau nomor) pada bulan yang sama → relasi duplikat +
      peringatan, bukan penolakan.

## Solusi & Rencana

### T-070 — audit
- `postren-core/src/write_audit.rs`:
  - `audit_write` dipanggil di akhir `module_guard`, sehingga semua rute modul
    (embedded dan proxy sidecar) teraudit tanpa bergantung pada tiap handler.
    Hanya `POST/PUT/PATCH/DELETE` yang berhasil (2xx). Baris:
    `entity_table = api:<modul>`, `entity_id` = `data.id` respons → UUID pertama di
    path → nil, `action = API_<METHOD>`, `after_state = {path, status, request,
    response}`, `ip_address` dari `AuthContext::client_ip` (T-063).
  - Sensor kunci per kata: `password`, `pin`, `secret`, `token`, `answer_key`, `otp`,
    `fingerprint`, `card_uid`, `private_key` (kunci jawaban CBT tidak masuk audit,
    T-050). Modul `counseling` tanpa payload sama sekali (K-19).
  - Body request disalin hanya bila JSON ≤ 64 KiB (header atau hint ukuran); body
    respons dibaca ulang ≤ 4 MiB. Path memakai `OriginalUri` (di dalam `nest`, `uri()`
    kehilangan prefiks modul; ditemukan oleh uji).
  - `GET /api/v1/audit-logs` (`Manage`): filter `entity_table`, `entity_id`,
    `actor_user_id`, `action`, `from`, `to`; keyset `cursor`; tenant difilter
    eksplisit (tabel audit tidak ber-RLS).
  - `spawn_partition_maintenance`: memanggil `postren_ensure_audit_partitions(3)` saat
    start dan tiap 24 jam.
- Migrasi `20261210000019_audit_monthly_partitions.sql`: fungsi `SECURITY DEFINER`
  pembuat partisi `core_audit_logs_YYYYMM` (bulan ini + N); bulan yang sudah punya
  baris di `DEFAULT` dilewati.
- Migrasi `20261210000020_wallet_tx_actor.sql` + `record_tx(…, actor)` di
  `mod-wallet` dan `refund_wallet(…, actor)` di `mod-invoicing`.
- `tools/analysis/inventory.py`: `audit` = handler `AuditRecorder` **atau** rute
  di bawah `module_guard` bila `module_guard` benar-benar memanggil
  `write_audit::audit_write` (dicek dari sumber); kolom `audit_source`.
  `READ_ONLY_POST` = `mod_sign::public_check_file` (hanya hash berkas unggahan,
  tanpa SQL tulis) → endpoint tulis 185 → 184.
- `check_endpoint_guards.py`: gagal bila endpoint tulis tanpa audit.
- Retensi (DB-07): partisi tidak pernah dihapus aplikasi (trigger append-only);
  partisi > 24 bulan di-`DETACH` lalu diarsip oleh operator.

### T-100 — denda (K-20, tahap EXPAND + MIGRATE)
- Migrasi `20261210000021_library_fine_minor.sql`: `fine_amount_minor BIGINT NOT NULL
  DEFAULT 0 CHECK (>= 0)`, diisi `ROUND(fine_amount * 100)`.
- `mod-library`: DTO/request `fine_amount_minor: i64`; tulis kedua kolom (`fine_amount
  = minor / 100`) sampai tugas CONTRACT.

### T-103 — keyset
- `accounting.list_journals`, `invoicing.list`, `approvals.list`, `employees.list`:
  `?cursor=<id>&limit=`, `WHERE id < cursor ORDER BY id DESC LIMIT limit+1`, respons
  `PaginatedResponse {data, meta:{limit, next_cursor, has_more}}`. Default 200 (sama
  dengan perilaku lama, frontend hanya membaca `data`), maksimum 200.
- Migrasi `20261210000022_keyset_indexes.sql`: indeks `(scope_type, scope_id, id)`.

### T-105 — nota
- `CreateRequest` + `receipt_number`, `receipt_base64` (opsional). Server men-decode
  dan menghitung SHA-256 (maks 2 MiB). Klaim lain bulan berjalan (bukan `REJECTED`)
  dengan hash atau nomor sama → `duplicate_of_claim_id`; klaim tetap `PENDING`.
  `ClaimRow` memuat `receipt_sha256`, `receipt_number`, `duplicate_of_claim_id`.
  `receipt_key` identik tetap ditolak (`DUPLICATE_RECEIPT`), perilaku lama.
- Dependensi `base64 0.22` (sudah ada di `Cargo.lock` secara transitif).

Kompatibilitas: respons daftar T-103 menambah `meta` (bukan breaking); `fine_amount`
di API library diganti `fine_amount_minor` (frontend tidak memakainya); field nota
baru opsional. Pembatalan: revert kode; migrasi 19–22 aditif.

## Progress
### Sudah Dikerjakan
- Semua butir bertanda [x].

### Belum Dikerjakan (celah tercatat)
- `before_state` audit gateway: middleware tidak tahu baris lama. Audit domain yang
  sudah ada (approvals, invoicing, expenses, sign, BK) tetap mencatat konteks;
  menambah `before_state` per handler dikerjakan bertahap saat modul disentuh.
- Audit gateway dicatat setelah transaksi handler selesai (koneksi terpisah). Bila
  insert audit gagal, mutasi tetap berlaku dan kegagalan hanya di log `tracing`.
- `core_audit_logs` belum ber-RLS; endpoint baca memfilter tenant secara eksplisit.
- Endpoint inti non-modul (`/auth`, `/org`, `/apps`, `/system`) tidak lewat
  `module_guard` dan belum diaudit gateway (di luar inventaris 184 endpoint modul).
- T-100 tahap CONTRACT (hapus `lib_circulations.fine_amount`) menunggu tidak ada
  pembaca lama.
- T-105: berkas nota tidak disimpan (belum ada object storage); hanya hash-nya.
- T-103 baru empat daftar sesuai TASKS; daftar lain masih `LIMIT`.

## Riwayat Pengerjaan
- 2026-12-10T22:50:00+07:00 — Baseline: `inventory.py` → write 185, audit 11.
- 2026-12-10T23:00:00+07:00 — `write_audit.rs` + `module_guard`; uji negatif gerbang:
  hapus pemanggilan `audit_write` → `check_endpoint_guards.py` "173 masalah"; pulihkan
  → OK.
- 2026-12-10T23:05:00+07:00 — `APP_MODE=migrate` → migrasi 19–22 terpasang.
- 2026-12-10T23:10:00+07:00 — `cargo test -p postren-tenant-tests --test wp24_audit`
  (JWT → `tenant_scope` → `AuthContext` → `module_guard` → `mod-wallet`): awalnya
  gagal dua kali karena bug nyata (path tanpa prefiks `nest`; body tanpa
  `content-length` tidak tersalin), diperbaiki → 1 lulus.
- 2026-12-10T23:14:00+07:00 — `--test wp24_data` → 3 lulus (denda 150050/“1500.50”,
  230 pegawai 3 halaman tanpa duplikat, duplikat nota hash & nomor).
- 2026-12-10T23:15:00+07:00 — `inventory.py` → write 184, guard 184, audit 184;
  `check_endpoint_guards.py` OK; `scope_lint.py` 122/122; `db_lint.py` OK;
  `check_plan.py` OK.
- 2026-12-11T00:05:00+07:00 — Gate penuh (`backend/`): `cargo fmt --all -- --check` → 0;
  `cargo clippy --workspace --all-targets -j 2 -- -D warnings` → 0 (setelah alias tipe
  `AuditTuple` di uji); `cargo test --workspace --no-fail-fast -j 2` → exit 0,
  **182 lulus, 0 gagal, 125 suite**. Dua run sebelumnya gagal karena `PoolTimedOut`
  saat koneksi awal pada uji yang berbeda-beda (termasuk `cross_tenant` dan `outbox`
  yang tidak disentuh WP ini); masing-masing lulus saat diulang, log Postgres tidak
  mencatat koneksi masuk → gangguan port-forward Podman di Windows, bukan regresi.
- 2026-12-11T00:10:00+07:00 — E2E binary asli (`APP_PORT=18095 cargo run --bin
  postren-server`, JWT HS256 dari `JWT_ACCESS_SECRET` tanpa dicetak): audit gateway 4
  baris untuk 4 tulis sukses, ringkasan BK tidak ada di audit, `GET /audit-logs` 200 untuk
  ADMIN dan 403 untuk guru; log start: "audit: partisi bulanan diperiksa".
- 2026-12-11T00:12:00+07:00 — `frontend/`: `bun run check-types` → 5/5 tugas sukses
  (frontend tidak diubah; memastikan perubahan bentuk respons tidak memecah tipe).
