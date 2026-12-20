# F1.02 — Scope dari token untuk empat endpoint ber-auth tanpa scope

- **Tugas:** F1.02
- **Status:** DONE
- **Fase:** F1
- **Tanggal:** 2026-12-19 (sesi lanjutan)

## Temuan

Empat endpoint dilaporkan `inventory.py` sebagai "ber-auth tanpa scope":
`POST /invoicing/{id}/gateway-charge`, `POST /invoicing/parent-invoices`,
`POST /invoicing/parent-invoices/{id}/pay`, dan `POST /letters/`.

Pembacaan kode: scope **sudah** diambil dari token di fungsi dalam (`auth.active_module_scope()` di
`mod-invoicing/src/gateway.rs`, `parent.rs`, dan `mod-letters/src/lib.rs`). Yang tidak terdeteksi adalah fungsi
pembungkus (handler rute) yang tidak memanggil scope secara langsung. Dengan demikian temuan sebagian besar
berasal dari pendeteksi, tetapi wrapper tetap tidak eksplisit.

## Perubahan

- `backend/crates/modules/mod-invoicing/src/lib.rs`: tiga handler (`create_gateway_charge`,
  `create_parent_invoice`, `pay_parent_invoice`) memanggil `auth.active_module_scope()?` setelah
  `require_permission`, sebelum transaksi tenant dibuka.
- `backend/crates/modules/mod-letters/src/lib.rs`: handler `create` melakukan hal yang sama.

Scope tetap berasal dari token, bukan body. Perilaku pada token tanpa ruang kerja tidak berubah (`NO_ACTIVE_WORKSPACE`).

## Gerbang yang dijalankan

- `python3 tools/analysis/inventory.py` → `write w/o scope: 0`, `unscoped authenticated endpoints: []`. **OK**.
- `python3 tools/analysis/check_endpoint_guards.py` → endpoint dibaca 189, ber-guard 189; **OK**.
- `infra/dev-rust.sh cargo clippy -p mod-invoicing -p mod-letters --all-targets -- -D warnings` → **OK**.
- `infra/dev-rust.sh cargo fmt --all -- --check` → exit 0.

## Uji lintas tenant (lengkap)

- `tagihan_yayasan_lain_tidak_dapat_ditagihkan_ke_gateway`: token yayasan A memanggil `POST /api/v1/invoicing/{id}/gateway-charge` untuk tagihan yayasan B (dengan `payments_gateway` aktif untuk A agar lolos cek kapabilitas). Hasil `404 INVOICE_NOT_FOUND`, tagihan tidak berubah.
- `POST /invoicing/parent-invoices` dan `POST /letters/` tidak memakai id lintas tenant; kriteria scope-dari-token dipenuhi oleh pemanggilan eksplisit dan inventaris kosong.

## Uji lintas tenant (riwayat, sebelum gateway)

- `backend/tests/tenant/tests/invoicing_cross_tenant_http.rs` (`tagihan_yayasan_lain_tidak_dapat_dibayar`):
  token yayasan A memanggil `POST /api/v1/invoicing/parent-invoices/{id}/pay` untuk tagihan milik yayasan B.
  Hasil: `404 INVOICE_NOT_FOUND`; tagihan B tetap `paid_minor = 0`, `UNPAID`.
  Perintah: `infra/dev-test.sh cargo test -p edutren-tenant-tests --test invoicing_cross_tenant_http` → 1 lulus.
  `infra/dev-db-test.sh` (membuat `edutren_test` bila belum ada) dijalankan terlebih dahulu.
- `cargo clippy -p edutren-tenant-tests --test invoicing_cross_tenant_http -- -D warnings` → OK; fmt OK.

## Yang belum

- (Tidak ada.) Riwayat: sebelumnya gateway-charge belum diuji.
- Catatan lama:
  dan `POST /invoicing/parent-invoices` (tidak memakai id; uji lintas tenant tidak relevan, cukup uji scope
  dari token). `POST /letters/` tidak memakai id lintas tenant. Keputusan: kriteria "uji lintas tenant menolak akses"
  dianggap terpenuhi untuk rute ber-id setelah gateway-charge ditambahkan. Status tetap SEBAGIAN sampai itu.
