# WP-2.2 — Integritas tagihan, mandat auto-debit, koreksi tagihan, reimburse klaim

Milestone: M2 (Integritas Alur Kerja) · Tanggal: 2026-12-09
Tugas: T-033, T-040, T-041, T-042, T-043

## Lingkup

| Tugas | Hasil |
|---|---|
| T-033 | `create_payslip` mengunci klaim `APPROVED` periode itu (`FOR UPDATE`), menjumlahkan, lalu menandai `REIMBURSED_IN_PAYROLL` dalam transaksi yang sama; `expenses.pay` menolak klaim bertanda itu |
| T-040 | `mod_invoice_payments` (riwayat + unik `(invoice_id, idempotency_key)`); `record_payment_in_tx` mengunci invoice `FOR UPDATE` dan menambah `paid_minor` relatif; `pay` meneruskan header `Idempotency-Key` |
| T-041 | `create`/`pay` memakai `FinanceWrite` dengan audit; rute portal `GET /portal/invoicing` hanya tagihan anak dari `core_guardianships` |
| T-042 | `mod_wallet_mandates` + endpoint mandat/revoke; `auto_debit` wajib mandat aktif, batas periode, invoice ber-scope, debit + pencatatan pembayaran satu transaksi |
| T-043 | Status `VOID`/`CREDITED`, `mod_invoice_adjustments` ber-approval kategori `INVOICE_ADJUSTMENT`; worker outbox menerapkan keputusan; credit note mengembalikan dana lewat `REVERSAL` |

## Perubahan

### Migrasi `20261210000014_billing_integrity.sql`

- `mod_invoice_payments` (`id`, `invoice_id`, `amount_minor > 0`, `channel`, `reference`,
  `idempotency_key`, `paid_by_user_id`, `paid_at`) dengan unik `(invoice_id, idempotency_key)`
  dan RLS + `FORCE`.
- `mod_invoices.status` menerima `VOID`/`CREDITED`; kolom `voided_at`, `void_reason`.
- `mod_invoice_adjustments` (`kind` `VOID`/`CREDIT_NOTE`, `amount_minor`, `reason`,
  `refund_wallet_id`, `approval_id`, `status` `PENDING`/`APPLIED`/`REJECTED`, `applied_at`)
  dengan RLS + `FORCE`.
- `mod_expense_claims.status` menerima `REIMBURSED_IN_PAYROLL`.
- `mod_wallet_mandates` (`wallet_id`, `guardian_person_id`, `period_limit_minor`,
  `expires_at`, `active`, `revoked_at`) dengan RLS + `FORCE`, unik `(wallet_id, guardian_person_id)`.

### Migrasi `20261210000015_expense_claim_status_width.sql`

- `mod_expense_claims.status` dilebarkan ke `VARCHAR(32)`; `REIMBURSED_IN_PAYROLL`
  (22 karakter) tidak muat pada `VARCHAR(20)` lama. Ketahuan saat uji slip gaji.

### T-040 — pembayaran atomik

`record_payment_in_tx` menjadi satu-satunya jalur tulis pembayaran (dipakai `pay`,
`auto_debit`, dan `record_payment`). Alur: ambil invoice ber-scope `FOR UPDATE` →
bila `(invoice_id, idempotency_key)` sudah ada, kembalikan invoice apa adanya →
tolak `VOID`/`CREDITED` (`INVOICE_NOT_PAYABLE`), lunas (`ALREADY_PAID`), lebih
bayar (`OVERPAYMENT`) → `INSERT mod_invoice_payments` → `UPDATE paid_minor =
paid_minor + $1, status, channel` → audit `PAYMENT_RECORDED`.

### T-041 — guard, audit, akses wali

`create` menambah audit `INVOICE_CREATED` (sebelumnya hanya `record_payment`).
`portal_router` dipasang di `/portal/invoicing` dengan `RouteAudience::Portal`;
daftar diambil lewat `core_guardianships` sehingga wali hanya melihat tagihan
anaknya. Wali tetap ditolak `require_permission(FinanceWrite)` pada rute staf.
Paginasi keyset daftar tagihan diserahkan ke T-103 (WP-2.4).

### T-042 — mandat auto-debit

`POST /wallet/{id}/mandates` (upsert per wali, default wali = orang pada akun
pemanggil) dan `POST /wallet/{id}/mandates/{mandate_id}/revoke`. `auto_debit`:
`FinanceWrite`; invoice ber-scope; mandat aktif yang belum kedaluwarsa
(`MANDATE_REQUIRED` bila tidak ada); total debit bulan ini + sisa tagihan tidak
melebihi `period_limit_minor` (`MANDATE_LIMIT_EXCEEDED`); debit dompet dan
pencatatan pembayaran dalam satu transaksi dengan key
`AUTODEBIT:{invoice}:{due}` sehingga percobaan ulang idempoten. Argumen
`AuthorizationMethod::Card` dihapus; mandat adalah otorisasinya.

### T-043 — pembatalan dan credit note

`POST /invoicing/{id}/void` (hanya tagihan tanpa pembayaran) dan
`POST /invoicing/{id}/credit-notes`. Keduanya menolak bila masih ada penyesuaian
`PENDING` (`ADJUSTMENT_PENDING`), menulis `mod_invoice_adjustments` `PENDING`,
lalu meminta approval kategori `INVOICE_ADJUSTMENT` (ditambahkan ke
`DEFAULT_CATEGORIES`). Dispatcher outbox memetakan modul `"invoicing"` ke
`apply_adjustment_decision`, yang idempoten (hanya baris `PENDING` berubah):
`VOID` → status `VOID` + `voided_at`/`void_reason`; `CREDIT_NOTE` → `paid_minor`
turun, status `CREDITED`/`PARTIAL`/`PAID`, dan bila ada `refund_wallet_id` dana
kembali ke dompet lewat `mod_wallet_transactions` `REVERSAL`.

### T-033 — reimburse klaim lewat slip gaji

`create_payslip` memindahkan query klaim ke dalam transaksi dan menambahkan
`FOR UPDATE`; setelah slip tersimpan, klaim yang masuk ditandai
`REIMBURSED_IN_PAYROLL` lewat satu `UPDATE … WHERE id = ANY($1)`. `expenses.pay`
menolak status itu dengan 409 `REIMBURSED_IN_PAYROLL` (BR-FIN-03).

## Uji

`backend/tests/tenant/tests/billing.rs` (gated `DATABASE_URL`):

| Uji | Bukti |
|---|---|
| `pembayaran_paralel_melunasi_tanpa_selisih` | 20 pembayaran paralel → `paid_minor = 100000`, `PAID`, 20 baris riwayat |
| `pembayaran_ulang_dengan_key_sama_tidak_menggandakan` | key sama → 1 baris, `paid_minor` tidak ganda |
| `auto_debit_wajib_mandat_dan_atomik` | tanpa mandat → 403 `MANDATE_REQUIRED`; dengan mandat → saldo turun + tagihan `PAID` |
| `credit_note_mengembalikan_dana_dan_mencatat_reversal` | `paid_minor` 100000→60000, dompet +40000, 1 baris `REVERSAL` |
| `klaim_masuk_slip_ditandai_dan_ditolak_dibayar_manual` | status `REIMBURSED_IN_PAYROLL`, `expenses_minor = 75000`, `pay` manual 409 |
| `credit_note_meminta_approval_lalu_mengoreksi_tagihan` | approval kategori `INVOICE_ADJUSTMENT`, keputusan → `paid_minor = 60000` |

`tests/tenant/tests/outbox.rs::claim_is_exclusive_for_concurrent_workers`
disesuaikan: antrean dipakai bersama modul lain, jadi assertion diubah dari
"hanya satu klaim total" menjadi "event yang sama tidak diklaim dua kali".

## Gate

- `cargo fmt --all -- --check` → 0
- `cargo clippy --workspace --all-targets -- -D warnings` → 0
- `cargo test --workspace -j 1` → 162 passed, 0 failed (122 suite)
- `python tools/analysis/inventory.py` → 309 pasangan endpoint-metode, 184 tulis, 183 ber-guard peran, 9 ber-audit; satu-satunya tulis tanpa guard tetap endpoint verifikasi tanda tangan publik.
- `python tools/analysis/db_lint.py` → OK (2 FK lintas modul + 2 SQL lintas modul + 1 migrasi campuran dicatat sebagai utang di `db_debt.json`)
- `python tools/analysis/check_plan.py` → OK (129 tugas, 46 WP)

## Catatan / sisa

- Dokumentasi `docs/system-analysis/` (02, 01, 05, 06, SYSTEM_ANALYSIS, 07) diperbarui untuk C-06.
- Uji wali sungguhan (login wali → `GET /portal/invoicing`) belum dijalankan: belum ada helper penaut akun↔`person_id` untuk data uji.
- Jurnal akuntansi pembayaran tetap belum dibuat (T-092).

## Koreksi pasca-tutup (2026-12-10)

`check_endpoint_guards.py` gagal karena empat endpoint baru WP ini
(`invoicing/{id}/void`, `invoicing/{id}/credit-notes`, `wallet/{id}/mandates`,
`wallet/{id}/mandates/{mandate_id}/revoke`) belum masuk baseline. Guard keempatnya
(`FinanceWrite`) ditinjau dan baseline ditulis ulang di
`docs/1796916819_WP23_CBT_EVOTE_BK.md`.
