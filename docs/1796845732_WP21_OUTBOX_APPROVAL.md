# WP-2.1 — Worker outbox, penyelesaian approval per modul, kategori default, pembatalan, cuti terkunci

Milestone: M2 (Integritas Alur Kerja) · Tanggal: 2026-12-09
Tugas: T-030, T-031, T-032, T-034, T-035

## Lingkup

| Tugas | Hasil |
|---|---|
| T-030 | Migrasi antrean (`attempts`, `next_attempt_at`, `last_error`, `locked_at`); `postren-core/src/outbox.rs` dengan klaim `FOR UPDATE SKIP LOCKED`, backoff eksponensial, dead-letter 5 percobaan; worker `tokio` di gateway |
| T-031 | Dispatcher worker: `expenses` → status klaim, `employees` → terbit SK + status pegawai, `time_off` → saldo/presensi; handler idempoten |
| T-032 | Kategori default per modul dibuat otomatis saat request tanpa kategori (`SK_REVIEW`, `EXPENSE_CLAIM`, `LEAVE`, satu langkah `INSTITUTION_ADMIN`); self-approval sudah ditolak `SELF_APPROVAL_FORBIDDEN` |
| T-034 | `POST /approvals/{id}/cancel` oleh pemohon saat `PENDING`/`REVISION_REQUESTED`; `CANCELLED` masuk CHECK; audit `CANCEL` |
| T-035 | Cuti masuk engine approval kategori `LEAVE`; guard `Approve`/`HrWrite`; `UPDATE … WHERE status = 'PENDING'` + `rows_affected`; jenis tanpa kuota tidak memotong saldo |

## Perubahan

### Migrasi `20261210000013_outbox_worker.sql`

- `core_integration_outbox`: `attempts`, `next_attempt_at`, `last_error`, `locked_at`.
- Indeks `idx_integration_outbox_ready (next_attempt_at) WHERE status = 'PENDING'`
  menggantikan indeks `(target, created_at)` sebagai antrean siap proses.
- `mod_approval_requests_status_check` ditambah `CANCELLED`.
- `mod_leave_requests.approval_id` (FK ke `mod_approval_requests`).
- `mod_employees.sk_letter_id` dan `sk_issued_at` (jejak SK hasil approval).

### T-030 — antrean tahan lama

`ApprovalEnvelope` mendapat `foundation_id`/`institution_id` opsional
(`serde(default)`) agar worker dapat membuka konteks tenant dari event; payload
lama tanpa kedua kunci tetap dapat dideserialisasi.

- `claim`: satu pernyataan `UPDATE … FROM (SELECT … FOR UPDATE SKIP LOCKED)`,
  menaikkan `attempts` saat klaim; kunci lebih dari 120 detik dianggap
  kedaluwarsa sehingga worker yang mati tidak menyandera event.
- `fail`: `PENDING` dengan `next_attempt_at = now + 15·2^attempts` detik
  (maksimum 1 jam), lalu `FAILED` pada percobaan ke-5 (dead-letter, baris tetap
  tersimpan beserta `last_error`).
- `complete`: `PROCESSED`, `processed_at`, `locked_at`/`last_error` dibersihkan.
- `queue_depth`: metrik `count(*) WHERE status = 'PENDING'`.
- Worker `bins/postren-server/src/outbox.rs`: polling 5 detik, satu event per
  siklus, log error tanpa menghentikan loop.

### T-031 — efek keputusan

`mod_approvals::decide` sekarang menulis event keputusan (`decision = APPROVED|
REJECTED`) ke outbox setelah transaksi sukses. Dispatcher gateway memetakan:

| Modul | Handler | Efek |
|---|---|---|
| `expenses` | `mod_expenses::apply_approval_decision` | `mod_expense_claims.status` `PENDING` → `APPROVED`/`REJECTED`, audit `APPROVAL_SYNC` |
| `employees` | `mod_employees::apply_sk_decision` | `PENDING_SK` → terbit SK (`mod_letters::issue_letter`) + `ACTIVE` + `sk_letter_id`, atau `REJECTED_SK`; audit `SK_ISSUED` |
| `time_off` | `mod_time_off::apply_decision` | satu transaksi: saldo (bila berkuota), guru pengganti, presensi `LEAVE`; audit `LEAVE_DECIDE` |

Semua handler hanya mengubah baris yang masih `PENDING`/`PENDING_SK`, sehingga
event ganda atau percobaan ulang tidak menghasilkan efek kedua. `letters` dan
`invoicing` belum punya produsen event; dispatcher mencatat peringatan lalu
menandai event selesai.

### T-032 — kategori default

`mod_approvals::DEFAULT_CATEGORIES` + `ensure_default_category`: `issue_request`
tanpa `category_code` memakai kategori default modul, membuat kategori dan
langkahnya secara lazy (`ON CONFLICT DO NOTHING`) di transaksi yang sama.
Kategori eksplisit tetap divalidasi `min_amount_minor` dan harus ada.

### T-034 — pembatalan

`POST /approvals/{id}/cancel`: pemohon saja (`SelfService`), status `PENDING`
atau `REVISION_REQUESTED`, `CANCELLED` final, audit `CANCEL`. `decide` hanya
menerima `PENDING`, jadi request yang dibatalkan tidak dapat diputuskan.

### T-035 — cuti

- `create_request` membuat request approval kategori `LEAVE` setelah baris cuti
  tersimpan, lalu menyimpan `approval_id`.
- `decide` memakai `mod_approvals::decide_request` (urutan langkah + larangan
  self-approval) dan menerapkan efek hanya saat keputusan final. Data lama tanpa
  `approval_id` langsung diterapkan (kompatibilitas).
- Guard peran: `Approve` **atau** `HrWrite` (SDM tidak punya `Approve`).
- `apply_decision` mengunci baris `FOR UPDATE` dengan `status = 'PENDING'`,
  `UPDATE … WHERE status = 'PENDING'` + cek `rows_affected`; dua keputusan
  serentak hanya satu yang memotong saldo.
- Jenis cuti tanpa baris saldo tidak memotong apa pun dan tetap disetujui
  (BR-HR-03); sebelumnya `rows_affected = 0` membuatnya gagal.

## Bukti

```
cargo fmt --all -- --check                            → 0
cargo clippy --workspace --all-targets -- -D warnings → 0
cargo test --workspace -j 1                           → 156 passed, 0 failed (121 suite)
cargo test -p postren-tenant-tests --test outbox      → 3 passed (klaim eksklusif, jadwal, dead-letter)
APP_MODE=migrate cargo run --quiet --bin postren-server → 40 migrasi
```

Verifikasi `postren_dev`:

```
kolom attempts/next_attempt_at/last_error/locked_at pada core_integration_outbox → 4
mod_approval_requests_status_check                                              → memuat CANCELLED
mod_employees.sk_letter_id, sk_issued_at                                        → ada
mod_leave_requests.approval_id                                                  → ada
```

## Batas yang tercatat

1. `letters`/`invoicing` belum memiliki produsen event approval, jadi handler
   keduanya belum ada; dispatcher hanya mencatat dan menandai selesai.
2. Kategori default memakai peran `INSTITUTION_ADMIN` karena itu satu-satunya
   kode peran yang ada pada data dev; konfigurasi alur per kategori lewat UI
   belum ada.
3. Notifikasi approver masih **Missing** (di luar WP ini).
4. Dead-letter belum punya endpoint/CLI pemulihan; baris `FAILED` diperiksa
   manual lalu diubah ke `PENDING`.
5. `time_off::decide` menerapkan efek langsung setelah `decide_request` **dan**
   worker menerapkannya lagi dari outbox; aman karena idempoten, tetapi
   menghabiskan satu putaran antrean.
6. `mod-approvals::issue_request` kini membuka transaksi sendiri; pemanggil yang
   berada di transaksi lain memakai koneksi kedua (`DATABASE_MAX_CONNECTIONS`
   ≥ 2, default 20).
7. Penerbitan SK (`apply_sk_decision`) memanggil `mod_letters::issue_letter`
   yang punya transaksi sendiri, lalu memperbarui status pegawai di transaksi
   berikutnya. Bila worker gagal tepat di antara keduanya, percobaan ulang dapat
   menerbitkan SK kedua; pemeriksaan `status = 'PENDING_SK'` mencegah efek lain.

## Koreksi pasca-tutup (2026-12-10)

Audit ulang menemukan dua gerbang CI merah yang tidak tercatat saat WP ini ditutup:
`scope_lint.py` regresi (`mod-time-off` `create_request`: UPDATE `approval_id` dan
SELECT hasil tanpa predikat scope) dan `check_endpoint_guards.py` (endpoint
`POST /approvals/{id}/cancel` belum di baseline). Keduanya diperbaiki di
`docs/1796916819_WP23_CBT_EVOTE_BK.md` (bagian Pemulihan gate).
