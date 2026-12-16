# WP-1.4 — Predikat Scope pada Query Berbasis ID & Uji Lintas Tenant

## Informasi Task
- ID: 1796814984
- WP: WP-1.4
- Tugas: T-022, T-023
- Status: DONE (matriks penuh per endpoint dicatat sebagai celah)
- Dibuat: 2026-12-09T17:56:24+07:00
- Agent/Pengembang: AI agent (OpenCode)

## Deskripsi Permasalahan
Banyak query `SELECT/UPDATE/DELETE ... WHERE id = $1` pada tabel ber-scope
(`scope_type`, `scope_id`) tidak menyebut scope, sehingga baris milik lembaga lain
dapat terbaca atau terubah bila ID diketahui. `mod-invoicing::get_invoice` bahkan
dipakai `mod-wallet::auto_debit` tanpa scope sama sekali.

## Fitur/Target
- [x] Predikat `scope_type`/`scope_id` pada jalur baca/tulis berisiko.
- [x] Gerbang statis yang gagal bila jumlah query berbasis ID tanpa scope bertambah.
- [x] Harness uji lintas tenant dengan database sungguhan, berjalan di CI.
- [x] 0 respons sukses lintas tenant pada jalur yang diuji.

## Solusi & Rencana
1. Perbaiki helper dan UPDATE berisiko:
   - `mod-invoicing::get_invoice` menerima `&AuthContext` dan menolak tagihan di luar
     ruang kerja aktif (404 `INVOICE_NOT_FOUND`); `record_payment` mengunci UPDATE
     dengan scope; `mod-wallet::auto_debit` memakai versi ber-scope.
   - `mod-assets`: `fetch_asset` ber-scope untuk `get`, `create_ticket`, `create_loan`;
     `return_loan` memakai `EXISTS` ke aset ber-scope.
   - `mod-inventory`: `deduct_stock`/`deduct_stock_tx` menerima `&AuthContext` dan
     memverifikasi item ber-scope sebelum memotong stok; `fetch_warehouse` ber-scope;
     `mod-pos::create_sale` meneruskan auth.
   - `mod-expenses`: `fetch_claim` ber-scope; `pay` mengunci UPDATE dengan scope.
   - `mod-time-off`: `decide` menolak self-approval (BR-GOV-01) dan mengunci UPDATE
     dengan scope; pembacaan ulang ber-scope.
   - `mod-recruitment`: `fetch_applicant` ber-scope (celah nyata di `convert` — pelamar
     tenant lain sebelumnya lolos dan detailnya jatuh ke default kosong); UPDATE
     `HIRED` ber-scope.
   - `mod-academic::fetch_group`, `mod-teaching-modules::fetch`, `mod-library::return_copy`,
     `mod-accounting::reverse_journal`, `mod-approvals::resubmit`, `mod-letters::sign_letter`,
     `mod-pddikti::dispatch_job`, `mod-wallet` (tarik/tabungan & transfer internal).
2. Tambah `tools/analysis/scope_lint.py`: membaca tabel ber-scope dari migrasi,
   memindai SQL di `backend/crates/modules`, dan membandingkan temuan dengan
   `scope_debt.json` (per berkas). Gerbang gagal bila bertambah; `--update`
   menurunkan baseline setelah perbaikan. Terpasang di job CI `analysis`.
3. Tambah crate uji `backend/tests/tenant` (T-023): menjalankan migrasi pada
   `DATABASE_URL`, membuat dua ruang kerja acak, lalu:
   - `invoice_dari_tenant_lain_tidak_terbaca`: `get_invoice` dengan token A untuk
     tagihan B → `NotFound`; token B → `Ok`.
   - `stok_tenant_lain_tidak_terpotong`: `deduct_stock` token A untuk barang B →
     `NotFound` dan jumlah stok tidak berubah; token B → stok berkurang.
   Uji dilewati dengan pesan bila `DATABASE_URL` tidak tersedia.
4. Kompatibilitas: bentuk request/response tidak berubah; perbedaan hanya 404 untuk
   ID di luar ruang kerja. `get_invoice` adalah API internal (satu pemanggil).
5. Pembatalan: kembalikan signature `get_invoice(state, id)` dan `deduct_stock`,
   hapus `scope_lint.py`/`scope_debt.json`, hapus crate `tests/tenant`.

## Progress
### Sudah Dikerjakan
- 14 UPDATE tanpa scope ditinjau; 9 di antaranya diberi predikat scope, 5 sisanya
  penulisan baris yang baru dibuat di transaksi yang sama.
- Helper baca ber-scope di 9 modul (lihat daftar di atas).
- `scope_lint.py` + `scope_debt.json`: 139 temuan → 125, semuanya SELECT pembacaan
  ulang baris yang baru dibuat/diubah pada fungsi yang sama (contoh: `create_period`,
  `set_page_status`, `create_krs`). Angka dibekukan; RLS WP-1.5 menutup sisanya
  secara sistemik.
- Crate `backend/tests/tenant` + 2 uji; masuk workspace dan CI.

### Belum Dikerjakan (celah tercatat)
- Matriks penuh "setiap endpoint ber-{id} dipanggil dengan ID tenant lain" belum
  otomatis; harness saat ini menguji satu jalur baca (`get_invoice`) dan satu jalur
  tulis (`deduct_stock`). Perluasan menunggu data seed dua tenant lengkap.
- 125 pembacaan ulang tanpa predikat tetap ada sampai RLS (WP-1.5) atau pembersihan
  bertahap; gerbang mencegah pertambahan.

## Bukti
- `cargo fmt --all -- --check` → exit 0.
- `cargo check --workspace --all-targets` → exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings` → exit 0.
- `cargo test --workspace -j 1` → **148 lulus / 0 gagal / 120 suite**, exit 0.
- `cargo test -p edutren-tenant-tests -j 1` → 2 lulus (uji lintas tenant), exit 0.
- `python tools/analysis/scope_lint.py` → 120 tabel ber-scope, 125 temuan = baseline, OK.
- `python tools/analysis/db_lint.py` → OK.
- `python tools/analysis/check_plan.py` → 129 tugas / 46 WP, OK.
- `python tools/analysis/check_endpoint_guards.py` → 179 baseline, 178 ber-guard, OK.

## Riwayat Pengerjaan
- 2026-12-09T17:56:24+07:00 — predikat scope, gerbang statis, harness lintas tenant;
  semua gerbang hijau.
- 2026-12-09T17:57:10+07:00 — harness uji diperbaiki (NIK maksimum 20 karakter,
  urutan hapus barang→gudang); 2 uji lulus.
