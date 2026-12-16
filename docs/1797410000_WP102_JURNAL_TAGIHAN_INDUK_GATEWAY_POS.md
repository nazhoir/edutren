# WP-10.2 - Jurnal Otomatis, Tagihan Induk, Gateway Sandbox, dan POS (T-044, T-045, T-046, T-092)

- **Tanggal**: 2026-12-16
- **Milestone**: M10
- **Tugas**: T-044, T-045, T-046, T-092
- **Keputusan terkait**: K-10, K-27, BR-FIN-01, BR-FIN-02

## Tujuan

Transaksi keuangan inti tercatat konsisten di buku besar dan lintas unit: mesin jurnal
berpasangan idempoten untuk pembayaran/klaim/gaji/POS/dompet, tagihan induk yayasan yang
dipecah ke tagihan anak dan dibayar sekali, tagihan VA/QRIS lewat port gateway netral dengan
webhook bertanda tangan, serta POS memakai harga master dengan void ber-approval.

## Desain Single Invoice (T-044)

Merujuk `docs/1797369000_WP72_PREFLIGHT_REKONSILIASI_DAN_DESAIN_MODUL_YAYASAN.md` §4.6-§4.8.

- **Lingkup**: `invoicing` dipasang di yayasan dan lembaga. Yayasan membuat tagihan induk
  (`scope_type=FOUNDATION`) untuk siswa lembaga anak; tiap lembaga tetap memiliki tagihan anak.
- **Data**: `mod_invoice_allocations (parent_invoice_id, child_invoice_id, institution_id, amount_minor)`
  dengan unik `(parent_invoice_id, institution_id)`; total alokasi wajib sama dengan total induk.
  Induk memakai `student_id` siswa lembaga anak; identitas orang divalidasi lewat port
  `edutren_core::people::student_person_in_foundation` (peran `STUDENT` di yayasan) dan trigger
  `edutren_fill_person_from_student`.
- **Alur**: `POST /invoicing/parent-invoices` (izin `FinanceWrite`, `FOUNDATION_ADMIN`) membuat
  induk + anak + alokasi dalam satu transaksi. `POST /invoicing/parent-invoices/{id}/pay`
  memvalidasi lembaga milik yayasan, mencatat pembayaran induk idempoten (kunci
  `SPLIT:{payment_id}:{child_id}` / maks 120 karakter), memecah nominal ke tiap anak menurut
  alokasi, lalu menjurnal tiap unit lewat `post_journal_in_tx`. Kelebihan/kurang alokasi ditolak
  `ALLOCATION_MISMATCH`. Bila pemetaan akun belum lengkap, jurnal dilewati (`Ok(None)`) tanpa
  menggagalkan pembayaran.
- **Pembagian data**: total induk dan status alokasi milik yayasan; rincian tagihan anak hanya
  lewat dataset `invoicing.receivable_summary` (mode `AGGREGATE`/`READ`, `invoice_number`
  dapat dimasker) di Sharing Gateway.
- **Subtugas §4.8**: (1) migrasi + tagihan induk selesai, (2) pembayaran induk atomik/idempoten
  selesai, (3) dataset rekap tersedia sejak WP-7.1, (4) laporan konsolidasi `accounting` lewat
  gateway belum dikerjakan, (5) PPDB bersama belum dikerjakan (di luar kriteria Single Invoice
  WP-10.2, tercatat sebagai gap).

## Solusi

| Berkas | Perubahan |
|---|---|
| `backend/crates/edutren-shared/src/journal.rs` | T-092: `JournalEntryLine`, `lines_balanced`, `post_journal_in_tx`, `reverse_journal_in_tx`, `reverse_source_journal_in_tx`; idempoten lewat `mod_journal_sources` + advisory lock; kunci pemetaan `CASH`, `WALLET_LIABILITY`, `REVENUE`, `EXPENSE`, `SALARY_EXPENSE`, `SALARY_PAYABLE`, `TAX_PAYABLE` |
| `backend/migrations/20261210000074_wp102_journal_sources.sql` | Tabel `mod_journal_sources` dan `mod_journal_account_mappings` (RLS + FORCE + policy) |
| `backend/migrations/20261210000075_wp102_inventory_price.sql` | Kolom `mod_inventory_items.price_minor` (CHECK >= 0) |
| `backend/migrations/20261210000076_wp102_pos_void.sql` | Kolom `mod_pos_sales.wallet_id`, `voided_at`, `void_reason`; tabel `mod_pos_void_requests` (RLS + FORCE, unik pending per penjualan) |
| `backend/migrations/20261210000077_wp102_invoicing_gateway_parent.sql` | Tabel `mod_invoice_allocations` dan `mod_invoice_payment_charges` (RLS + FORCE, unik idempotensi/provider ref) |
| `backend/crates/modules/mod-accounting/src/lib.rs` | `GET/POST /accounting/mappings` (`FinanceRead`/`FinanceWrite`, validasi kunci, upsert) |
| `backend/crates/modules/mod-invoicing/src/gateway.rs` | Port `PaymentGateway` + adapter `HmacSandboxGateway` (`ring::hmac` SHA-256, env `EDUTREN_PAYMENT_GATEWAY_PROVIDER`/`EDUTREN_PAYMENT_GATEWAY_SECRET`); `POST /invoicing/{id}/gateway-charge` (wajib kapabilitas `payments.gateway` + `FinanceWrite`); webhook publik `POST /api/v1/public/payments/webhook` verifikasi `X-Payment-Signature`, idempoten per `(provider, provider_ref)`, audit domain `PAYMENT_WEBHOOK_RECORDED`; handler publik mengembalikan `public_router` |
| `backend/crates/modules/mod-invoicing/src/parent.rs` | Tagihan induk + alokasi + pembayaran terpecah + jurnal per unit (T-044) |
| `backend/crates/modules/mod-invoicing/src/lib.rs` | Rute `gateway-charge`, `parent-invoices`, `parent-invoices/{id}/pay` dengan wrapper guard `FinanceWrite` agar terbaca pemindai guard |
| `backend/crates/edutren-core/src/scheduler/jobs.rs` | Job harian `invoicing.gateway_reconcile` (cron `15 17 * * *`, kedaluwarsakan charge `PENDING` > 24 jam) |
| `backend/crates/modules/mod-inventory/src/lib.rs` | `price_minor` di item; `PATCH /inventory/items/{id}/price` (`FinanceWrite`, `INVALID_PRICE`); port `item_price_tx`, `restore_stock_tx` |
| `backend/crates/modules/mod-pos/src/lib.rs` | Saat `inventory` aktif: `item_id` wajib, harga diambil dari master, override hanya `StoreManage`; tanpa inventory: `item_name` + `price_minor` wajib; simpan `wallet_id`; `POST /pos/{id}/void` membuat `mod_pos_void_requests` + approval `pos/POS_VOID`; `apply_void_decision` mengembalikan stok, refund dompet, membalik jurnal atomik |
| `backend/crates/modules/mod-approvals/src/lib.rs` | Kategori bawaan `pos` (`POS_VOID`, peran `INSTITUTION_ADMIN`) |
| `backend/bins/edutren-server/src/outbox.rs` | Handler outbox `"pos"` memanggil `mod_pos::apply_void_decision` |
| `backend/crates/modules/mod-wallet/src/lib.rs` | Hook jurnal `wallet_topup`; `refund_tx` untuk refund void POS |
| `backend/crates/modules/mod-expenses/src/lib.rs` | Hook jurnal `expense_claim` saat klaim dibayar |
| `backend/crates/modules/mod-payroll/src/lib.rs` | Hook jurnal `payroll_run` saat periode diposting (debit `SALARY_EXPENSE` bruto, kredit `SALARY_PAYABLE` neto + `TAX_PAYABLE` pajak) |
| `backend/crates/modules/mod-invoicing/src/lib.rs` + `Cargo.toml` | Hook jurnal `invoice_payment` dan `invoice_credit_note`; dependensi `ring`, `hex` |
| `backend/tests/tenant/tests/wp102_finance.rs` | 5 uji DB: jurnal idempoten + balik, tagihan induk terpecah + idempoten + jurnal per unit, webhook verifikasi/idempoten/rekonsiliasi, gateway-charge wajib kapabilitas, POS harga master + override + void approval (stok/dompet/jurnal) |
| `backend/tests/tenant/Cargo.toml` | Dev-dependensi `mod-pos` untuk uji DB |
| `docs/modules/{invoicing,accounting,inventory,pos,wallet,expenses,payroll,approvals}.md` | Kurasi perilaku baru + Lampiran A dibangkitkan ulang |
| Manifest, OpenAPI, spesifikasi modul, baseline guard/scope | Dibangkitkan ulang (`endpoint_guards.json` 217 tulis; `scope_debt.json` 119 temuan) |

## Fitur/Target

- [x] Setiap sumber (pembayaran tagihan, credit note, topup dompet, penjualan POS, klaim, posting gaji) menghasilkan tepat satu jurnal seimbang dan idempoten per sumber.
- [x] Jurnal balik saat sumber di-void (credit note, void POS).
- [x] Pemetaan akun per ruang kerja dapat diatur lewat API; pemetaan belum lengkap tidak menggagalkan transaksi sumber.
- [x] Tagihan induk yayasan terpecah ke tagihan anak tiap lembaga; pembayaran induk idempoten dan dijurnal per unit.
- [x] Tagihan VA/QRIS lewat port gateway; webhook bertanda tangan salah ditolak; webhook berulang tidak menggandakan pembayaran; job rekonsiliasi harian tersedia.
- [x] POS memakai harga master saat inventory aktif; klien tidak dapat menetapkan harga sendiri kecuali `StoreManage`; void lewat approval mengembalikan stok/dompet dan membalik jurnal dalam satu transaksi.

## Gate

- `cargo test -p edutren-tenant-tests --test wp102_finance -- --test-threads=1` - 5 lulus.
- `cargo test -p edutren-shared --lib` - 44 lulus; `mod-invoicing --lib` 6 lulus (termasuk 2 uji HMAC); `mod-pos --lib` 2 lulus; `mod-inventory --lib` 2 lulus; `mod-wallet --lib` 4 lulus; `mod-accounting --lib` 3 lulus; `mod-expenses --lib` 2 lulus.
- Uji existing: `billing` 6 lulus, `payroll` 1 lulus, `sharing_gateway` 3 lulus.
- `cargo fmt --all -- --check` - bersih.
- `cargo clippy -p mod-invoicing -p mod-pos -p mod-inventory -p mod-accounting -p mod-wallet -p mod-expenses -p mod-payroll -p edutren-shared -p edutren-core -p mod-approvals -p edutren-tenant-tests --all-targets -- -D warnings` - bersih.
- `check_endpoint_guards.py` - 217 endpoint tulis (216 ber-guard; sisa 1 jalur generik `/rows` dengan guard/audit terpisah) + 181 baca ber-guard, OK.
- `db_lint.py` - OK; `scope_lint.py` - 119 temuan (baseline 119), OK; `fkscan.py` - normal; `check_plan.py` - 129/129 tugas, 46 WP, OK.
- `gen_module_manifests.py --check` - 0 basi; `gen_module_openapi.py --check` - 0 basi; `gen_module_specs.py --check` - 36/36 modul, 0 masalah; `check_event_contracts.py` - 0 masalah; `check_module_conformance.py` - 36/36 lulus; `validate_manifests.py` - OK.

## Catatan / Keterbatasan

- **H-05 / K-10**: penyedia PJP berizin BI (Midtrans/Xendit/DOKU) dan E2E sandbox penyedia nyata belum dipilih/diuji; yang tersedia port netral `PaymentGateway` + adapter HMAC sandbox + simulasi webhook lokal (`EDUTREN_PAYMENT_GATEWAY_SECRET`). Implementasi adapter nyata menunggu keputusan bisnis/akun penyedia.
- **Jurnal**: tagihan terbit (piutang), debit/auto-debit dompet, persediaan, dan penyusutan belum dijurnal; nilai/hierarki akun resmi tetap ditetapkan akuntan lewat pemetaan.
- **Single Invoice**: laporan konsolidasi `accounting` lewat gateway dan PPDB bersama (§4.8 butir 4-5) belum dikerjakan; dataset `invoicing.receivable_summary` sudah tersedia dari WP-7.1.
- **Guard scanner**: tiga handler baru di `gateway.rs`/`parent.rs` sekarang dibungkus handler `lib.rs` agar `check_endpoint_guards.py` melihat guard `FinanceWrite`; webhook publik tidak melewati `module_guard`, audit ditulis eksplisit di handler.
- **Flake di luar WP**: `cargo test -p edutren-tenant-tests --test scheduler` sebelumnya 4/5 karena `core_jobs_act_on_their_due_data` memakai `fixed_now()` 2026-12-15 sementara baris uji berumur 2 hari dari DB now (2026-12-16) sehingga retensi 24 jam tidak menghapus; bukan regresi WP-10.2. `gen_module_specs.py --check` kadang melaporkan `academic` Lampiran A tertinggal setelah `module_facts.py` ditulis ulang (urutan tidak stabil); menjalankan `gen_module_specs.py` sekali memulihkan OK.
- Tanpa build (server/web/image) sesuai arahan pengguna; hanya test, type-check, lint, dan gate analisis.
