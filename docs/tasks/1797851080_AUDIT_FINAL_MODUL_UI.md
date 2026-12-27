# Audit Final Modul & UI Edutren

Tanggal pencatatan: 2026-12-21 (timestamp `1797851080`)
Cakupan: 67 manifest modul (`edutren`) + sinkronisasi lisensi/kode unik lembaga (`edutren-website`).

## 1. Ringkasan Cakupan Modul & Layar

Hasil pemeriksaan struktur lintas lapisan (`module_manifests.json`, `frontend/apps/web/src/lib/shared/modules/*.ts`, `viewSlugs.ts`, `customScreens.ts`, `screenSpecs.ts`, `panelSpecs.ts`, `icons.ts`, `format.ts`):

- Total manifest modul: **67** (4 platform: `files`, `notifications`, `payments_gateway`, `webhooks`; 63 domain & konektor).
- Definisi `ModuleUi` non-platform: **63/63** (0 kurang).
- Duplikasi `key` tampilan: **0**.
- Duplikasi `slug` URL tampilan: **0**.
- `CUSTOM_SCREENS`: **39/39** terpasang (sebelumnya 4/39; ditambah 5 layar khusus utama + 30 layar `SmartModuleScreen` berbasis spesifikasi).
- `DETAIL_PANELS`: **25/25** terpasang (sebelumnya 4/25; ditambah 5 panel khusus utama + 16 panel `SmartDetailPanel` berbasis spesifikasi).
- Panggilan `apiGet` dengan garis miring `/` pada argumen kedua: **0**.
- Double-unwrap `res.data?.data` pada komponen baru/diperbarui: **0**.
- Ikon tidak terdaftar di `icons.ts` pada komponen baru/diperbarui: **0**.
- Kunci `related` / `viewHref` di layar baru terhadap `ModuleUi`: **0** yang tidak cocok (setelah memperbaiki `attendance/recap`: `presensi` → `catatan`).

## 2. Daftar Layar & Panel yang Ditambahkan pada Penyelesaian Akhir

### Layar khusus utama (`frontend/apps/web/src/lib/app/screens/`)
- `ApprovalInbox.svelte` (`approvals/inbox`) — antrean persetujuan lintas modul terhubung ke `/approvals` dan `/approvals/{id}/decide`.
- `WalletCounter.svelte` (`wallet/counter`) — loket top-up & penarikan saldo dompet/kartu non-tunai.
- `PosCashier.svelte` (`pos/cashier`) — layar kasir POS dengan pemilihan tunai, QRIS, dan kartu non-tunai.
- `LibraryCirculation.svelte` (`library/circulation`) — peminjaman dan pengembalian eksemplar buku.
- `BulkBilling.svelte` (`invoicing/bulk-billing`) — ringkasan tagihan aktif, terbayar, dan sisa tagihan.

### Layar berbasis spesifikasi (`SmartModuleScreen.svelte` + `screenSpecs.ts`)
Mencakup seluruh 30 layar sisanya dalam mode `board`, `summary`, `calendar`, dan `workspace`:
- Papan/pipeline (3): `courses/board`, `recruitment/pipeline`, `journal/board`.
- Ringkasan/laporan/dasbor (12, baca-saja): `courses/competency`, `academic/khs`, `attendance/recap`, `counseling/dashboard`, `counseling/report`, `boarding/occupancy`, `boarding/tahfidz`, `accounting/reports`, `pddikti/dashboard`, `lppm/bkd`, `inventory/stock`, `pos/report`.
- Kalender/agenda (3): `academic/calendar`, `academic/timetable`, `time_off/calendar`.
- Operasional/ruang kerja (12): `students/transfer`, `academic/setup`, `academic/workload`, `academic/grading-policy`, `academic/assessment`, `academic/gradebook`, `academic/report-periods`, `academic/promotion`, `boarding/prayer`, `teaching_modules/ai`, `employees/multi-unit`, `pos/stock`.
- Untuk seluruh layar yang dapat ditulis (non-summary), tersedia tab **Tabel & formulir** yang memanggil `DynamicModuleView` dengan prop `skipCustom` sehingga operasi tambah, ubah, hapus, impor, ekspor, dan aksi alur kerja tetap penuh tanpa duplikasi kode.

### Panel detail khusus & berbasis spesifikasi
- Panel utama: `PageBuilderPanel.svelte` (`website/page-builder`), `SignVerificationPanel.svelte` (`sign/verification`), `EvoteResultsPanel.svelte` (`evote/results`), `PermitQrPanel.svelte` (`boarding/permit-qr`), `PayslipPanel.svelte` (`payroll/payslip`).
- Panel berbasis spesifikasi (`SmartDetailPanel.svelte` + `panelSpecs.ts`, 16 panel): `courses/batch`, `courses/session-attendance`, `courses/certificate`, `students/summary`, `academic/group-summary`, `teaching_modules/preview`, `accounting/journal-lines`, `approvals/steps`, `letters/template-preview`, `pddikti/job-errors`, `qa/lkps`, `employees/assignments`, `payroll/run-summary`, `assets/depreciation`, `cbt/question-preview`, `cbt/proctor`.

## 3. Kesalahan / Bug yang Ditemukan & Sudah Diperbaiki

1. **Satuan mata uang 100× salah pada `WalletCounter.svelte`** — input Rupiah sebelumnya dikirim mentah sebagai `amount_minor` padahal `mod-wallet` menyimpan nominal dalam sen (`balance_minor / 100`). Diperbaiki menjadi `rupiahAmount * 100`.
2. **Pemanggilan fungsi `moneyId(` tersisa di `WalletCounter.svelte`** — 5 lokasi masih memanggil `moneyId(` yang tidak ada di `format.ts`. Diperbaiki menjadi `rupiah(`.
3. **Double-unwrap `res.data?.data` di `WebsiteCmsPanel.svelte`** — `session.client.apiWrite()` sudah membuka bungkus `body.data`, sehingga `res.data?.data?.id`, `res.data?.data?.dns`, dan `res.data?.data?.message` selalu `undefined`. Diperbaiki menjadi `res.data?.id`, `res.data?.dns`, dan `res.data?.message`.
4. **Ikon hilang dari `icons.ts`** — `copy`, `external-link`, `check-square`, dan `shopping-cart` belum tersedia. Ditambahkan `copy` dan `external-link` ke `icons.ts`; diganti `check-square` → `clipboard-check` (`ApprovalInbox.svelte`) dan `shopping-cart` → `cart` (`PosCashier.svelte`).
5. **Ketidaksesuaian kontrak `PosCashier.svelte` vs `mod-pos`** — sebelumnya tidak mengirim `price_minor` saat `inventory` nonaktif, mengirim `pos_products.id` sebagai `item_id` saat `inventory` aktif (seharusnya UUID barang inventaris), dan tidak mengirim `wallet_id` untuk `WALLET_CARD`. Diperbaiki agar membaca `/inventory/items` saat modul `inventory` aktif, mengirim `price_minor` saat nonaktif, dan memilih/mencocokkan `wallet_id` dari `/wallet` untuk `WALLET_CARD`.
6. **Izin `create_sale` di `mod-pos/src/lib.rs`** — sebelumnya mensyaratkan `Permission::FinanceWrite`, sehingga peran `KASIR` (yang di `backend/tests/authz/tests/matrix.rs` diberi `StoreSell` dan ditolak `FinanceWrite`) selalu terkena `403` saat checkout. Diperbaiki menggunakan `require_any_permission(&auth, &[StoreSell, StoreManage, FinanceWrite])`. `request_void` tetap dibatasi ke `FinanceWrite` untuk kehati-hatian.
7. **Nama field tidak cocok dengan struct Rust di 4 komponen** —
   - `BulkBilling.svelte`: `amount_minor`/`due_on` → `total_minor`/`created_at` (`mod_invoicing::InvoiceRow`).
   - `EvoteResultsPanel.svelte`: `candidate`/`name`/`candidate_id` → `candidate_ref` (`mod_evote::ResultRow`).
   - `SignVerificationPanel.svelte`: `pdf_sha256`/`document_hash`/`sha256` → `sha256_hex` & `verification_url` (`mod_sign::DocumentRow`).
   - `PermitQrPanel.svelte`: `permit_code`/`kind`/`out_at`/`due_back_at` → `qr_token`/`purpose`/`starts_at`/`ends_at` (`mod_boarding::PermitRow`).
   - `PayslipPanel.svelte`: sebelumnya menghitung potongan dari field `deduction_minor` yang tidak ada → diperbaiki memakai `base_minor`, `expenses_minor`, `employee_bpjs_minor`, `employer_bpjs_minor`, `pph21_minor`, `gross_minor`, `net_minor`, `teaching_hours`, `substitute_hours`, `alpha_days` (`mod_payroll::PayslipRow`).
8. **Tautan terkait salah pada `screenSpecs.ts`** — `attendance/recap` mengarah ke key `presensi` yang tidak ada di modul `attendance`; diperbaiki ke `catatan`.
9. **Peringatan `EDUTREN_MODULE_ARTIFACT_BASE` pada mode embedded** — `backend/bins/edutren-server/src/installer.rs` selalu mencetak instruksi mengisi `EDUTREN_MODULE_ARTIFACT_BASE` meskipun biner rilis memakai fitur `embedded`. Dibungkus dengan `#[cfg(not(feature = "embedded"))]`.
10. **Perbaikan sebelumnya pada sesi yang sama (tercatat ulang sebagai bagian audit)**:
    - Fallback `randomUuid()` untuk HTTP polos (`frontend/packages/api-client/src/index.ts`).
    - Admin pertama tercatat otomatis sebagai pegawai di `create_foundation` & `create_institution`.
    - Status tombol `/apps` (`NOT_INSTALLED`, `ACTIVE`, `INACTIVE`), 4 modul platform ditampilkan tanpa tombol `Buka`, sinkronisasi status `installed` grup modul.
    - Propagasi `SHARED_FOUNDATION_MODULES` (`wallet`, `cashless_card`, `id_cards`, HR) dan perluasan scope `id_cards` serta `attendance` ke `["foundation", "institution"]`.
    - Kode unik lembaga/yayasan dan validasi pendaftaran lembaga anak di `edutren-website` (`0006_entity_code.sql`, `POST /v1/licenses/inspect`, UI `registrations.tsx`, `WorkspaceSetup.svelte`).
    - `CR80` (85,6 × 53,98 mm), ukuran font 6–16 pt, dan tautan desainer/cetak massal di `/print-settings`.
    - Endpoint DNS/domain dan panel CMS website (`mod-website`, `WebsiteCmsPanel.svelte`, perbaikan `apiGet` → `apiList`, penghapusan duplikat view `websites` di `web.ts`).

## 4. Temuan yang Dicatat (Belum Diubah / Di Luar Cakupan Aman)

1. **`MeResponse.enabled_modules` memfilter lewat `ModuleCode::parse()`** (`backend/crates/edutren-core/src/auth/mod.rs:149,1867-1878`, `registry.rs:163-170`) — 4 modul platform (`files`, `notifications`, `payments_gateway`, `webhooks`) dan modul eksternal `.pmod` tidak muncul di `session.enabledModules`. Tidak diubah karena field bertipe `Vec<ModuleCode>` dan mengubahnya akan mengubah kontrak OpenAPI & klien.
2. **Endpoint edit/hapus/urut ulang blok halaman belum ada di `mod-website/src/lib.rs`** — saat ini hanya tersedia `GET/POST /website/pages/{id}/blocks`; belum ada `PATCH` atau `DELETE /website/pages/{id}/blocks/{block_id}`. `PageBuilderPanel.svelte` jujur hanya menyediakan tambah & pratinjau blok.
3. **`mod-assets/src/lib.rs:125`** — `create_asset()` mensyaratkan `Permission::FinanceWrite`, sedangkan `list()` menerima `FinanceRead | AssetManage`. Tidak diubah agar tidak melebarkan izin tulis keuangan tanpa keputusan kebijakan.
4. **`mod-pos/src/lib.rs:368`** — `request_void()` tetap mensyaratkan `Permission::FinanceWrite` (pengajuan void tidak otomatis membalik jurnal sebelum disetujui, namun lebih aman tetap dikawal bendahara/keuangan).
5. **`mod-sign/src/lib.rs:58`** — `public_base_url()` memakai fallback `http://localhost:5173` bila variabel lingkungan `PUBLIC_APP_URL` tidak disetel. Pastikan `PUBLIC_APP_URL` terisi pada produksi agar `verification_url` di database tidak mengarah ke localhost.
6. **Ketidakcocokan versi** — `backend/Cargo.toml` masih mencantumkan `version = "0.1.0"` sementara tag rilis GitHub terbaru adalah `v0.1.1`.
7. **Mobile `randomUUID`** — `frontend/apps/mobile/lib/bootstrap.ts` dan `sso.ts` menggunakan `expo-crypto` (`Crypto.randomUUID()`), bukan Web Crypto browser, sehingga tidak terdampak bug HTTP `crypto.randomUUID is not a function`.
8. **Pengingat `ERR_CONNECTION_TIMED_OUT` server** — bukan bug kode; `edutren-web` sudah listen pada `0.0.0.0:3000`, namun port `3000` di AWS EC2 Security Group/firewall harus dibuka atau ditaruh di balik reverse proxy port 80/443.

## 5. Hasil Verifikasi & Batasan Pengujian

### Pemeriksaan yang benar-benar dijalankan dan lulus
- `cd edutren/backend && cargo check -p edutren-core -p mod-pos -p mod-website -p edutren-server --no-default-features` → **exit 0** (`Finished dev profile in 5.00s`).
- `cd edutren/backend && DATABASE_URL=postgres://test:test@127.0.0.1:5432/test cargo test -p edutren-core --lib` → **exit 0** (`197 passed; 0 failed; 1 ignored; finished in 0.12s`).
- `cd edutren/backend && cargo test -p edutren-server --bin edutren-server --no-default-features installer` → **exit 0** (`16 passed; 0 failed; finished in 0.00s`; catatan stderr `chown: invalid group: 'root:edutren'` wajar di host dev tanpa grup sistem `edutren`).
- `cd edutren-website/apps/api && cargo check` → **exit 0** (`Finished dev profile in 0.21s`).
- Audit statis Python lintas 67 modul, 39 `CUSTOM_SCREENS`, 25 `DETAIL_PANELS`, impor `format.ts`/`ui/index.ts`, ikon `icons.ts`, rute `fetchPath`, kunci `related`/`viewHref`, pola `apiGet` & `res.data?.data` → **0 masalah struktural**.

### Belum dapat diuji pada host ini (jujur dilaporkan)
- **Build & type-check frontend (`bun run check-types` / Svelte compiler / `edutren-website` dashboard)**: direktori `edutren/frontend/node_modules` belum terpasang di host (`turbo: command not found`). Perlu dijalankan `bun install && bun run check-types` di lingkungan CI/dev yang memiliki dependensi frontend.
- **Uji klik browser & responsivitas aktual**: tidak dijalankan karena server web/DB aktif tidak berjalan di host ini.
- **Migrasi database & runtime `edutren-website` (`0006_entity_code.sql`)**: hanya lolos `cargo check`; migrasi SQL dan pengujian endpoint terhadap PostgreSQL aktif belum dijalankan.
- **Tes integrasi backend (`tests/authz`, `tests/tenant`)**: tidak dijalankan pada putaran ini karena tidak tersedia PostgreSQL aktif di host.
