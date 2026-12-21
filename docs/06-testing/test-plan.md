# Rencana Pengujian (Test Plan) - Edutren

Dokumen ini menetapkan strategi, lapisan, dan perkakas pengujian untuk platform modular Edutren (**63 kode modul**, 67 manifest termasuk 4 platform). Yang
sudah berjalan ditandai **[AKTUAL]**; yang belum ada ditandai **[TARGET]** dengan tugas penutupnya. Kasus uji per
skenario ada di [test-cases.md](./test-cases.md), termasuk status otomasinya.

Model produk yang mengikat (K-67): satu instalasi adalah satu ruang kerja (Yayasan dengan lembaga `MANAGED`, atau lembaga
`STANDALONE`); semua modul gratis; aplikasi mobile resmi gratis; berbayar: Edutren managed dan layanan tambahan aplikasi mobile (UI kustom, publikasi Play Store), sesuai `edutren-website/packages/data/pricing.json`.

---

## 1. Fokus Risiko dan Sasaran

1. **Pasang dan copot modul.** Tidak ada galat ketika suatu ruang kerja hanya memasang sebagian modul (mis. `pos` tanpa
   `inventory`), dan modul berdata hanya dapat dinonaktifkan. Status: sebagian [AKTUAL] (`crud_module_gate.rs`,
   `module_registry.rs`); larangan copot modul berdata [TARGET] F2.01.
2. **Akses gratis dan kunci white-label (K-67).** Aplikasi mobile resmi tidak diberi gerbang langganan; aplikasi
   white-label hanya masuk ke ruang kerja merek yang sama (`BRAND_TENANT_MISMATCH`). Status: [TARGET] F2.10.
3. **Integritas keuangan dan persediaan.** Saldo dan stok tidak boleh minus saat transaksi bersamaan; jurnal seimbang;
   segel dokumen utuh. Status: sebagian [AKTUAL] (`billing.rs`, `wp102_finance.rs`, `payroll.rs`); lintas modul POS →
   inventaris → akuntansi [TARGET] F4.07.
4. **Isolasi data antar-tenant.** Baris dibatasi `scope_type/scope_id`, RLS `FORCE` aktif, dan peran aplikasi bukan
   pemilik. Status: [AKTUAL] `cross_tenant.rs`; peran `edutren` memiliki `BYPASSRLS` sehingga uji harus memakai
   `edutren_app` (F1.04).

---

## 2. Piramida dan Perkakas

```mermaid
flowchart TB
    E2E["4. E2E browser dan mobile\n(Playwright dan Maestro: belum ada, F5.02 dan F5.04)"]
    Int["3. Integrasi API dan basis data\n(backend/tests/tenant, database edutren_test) [AKTUAL]"]
    Unit["2. Uji unit\n(cargo test; bun test di apps/web dan apps/mobile) [AKTUAL]"]
    Static["1. Pemeriksaan statis dan kontrak\n(fmt, clippy -D warnings, check-types, alat audit gerbang) [AKTUAL]"]

    Static --> Unit --> Int --> E2E
```

### 2.1 Rincian lapisan

- **Statis dan kontrak [AKTUAL].** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `bun run check-types`, dan alat di `tools/analysis/` (`check_endpoint_guards.py`, `scope_lint.py`, `db_lint.py`,
  `fkscan.py`, `check_plan.py`, `inventory.py`). Dijalankan di CI (`.github/workflows/ci.yml`).
- **Unit [AKTUAL].** `cargo test --workspace` mencakup uji crate dan modul. Frontend: `bun test` (`apps/web`) untuk
  navigasi, izin, dan konformansi UI. `apps/mobile` memiliki `sdui.test.ts`, tetapi `package.json` mobile tidak punya
  skrip `test` (hanya `check-types`).
- **Integrasi [AKTUAL].** `backend/tests/tenant` dijalankan terhadap database `edutren_test` (`infra/dev-test.sh`). Uji
  berjalan seri untuk berkas yang memakai fixture bersama (`CATALOG_LOCK`). Status terakhir: 497 uji lulus pada
  2026-12-19 (F0.11). Makro `#[sqlx::test]` tidak dipakai: setiap uji membuat datanya sendiri.
- **Konkurensi [TARGET] F4.07.** Penguncian `FOR UPDATE` ada di jalur pembayaran tagihan (kode), tetapi uji konkurensi
  belum ditemukan. Uji dua kasir pada stok dan saldo yang sama (TC-FIN-01) belum ada.
- **E2E browser [TARGET] F5.02.** Playwright belum terpasang.
- **E2E mobile [TARGET] F5.04.** Maestro belum terpasang.
- **Beban dan memori [TARGET] F6.06.** `infra/loadtest/` berisi skrip `k6` dan `bench-runtime.sh` untuk uji lokal; belum
  ada batas RSS yang diuji otomatis di CI.

---

## 3. Profil Lingkungan Uji

Profil uji yang akan dipakai untuk kasus end-to-end. Belum ada seed yang menyiapkan semua profil ini [TARGET] (F0.11
menutup gerbang uji; profil ditambahkan bersama F5.02).

1. **Yayasan dengan lembaga `MANAGED`.** Dua atau lebih lembaga di bawah satu Yayasan, modul yang relevan aktif, dan
   satu aplikasi white-label aktif (K-67).
2. **Lembaga `STANDALONE`.** Satu lembaga tanpa Yayasan yang hanya memasang `website`, `elearning`, dan `invoicing`
   (menguji pasang dan copot modul tanpa data serta penolakan copot modul berdata, F2.01).
3. **Impor arsip lembaga mandiri ke Yayasan.** Setelah F2.11, lembaga `STANDALONE` diimpor ke Yayasan dan data
   diverifikasi utuh.

---

## 4. Kriteria Kelulusan Rilis (Quality Gate)

1. Pemeriksaan statis di `backend/`, `frontend/apps/web`, dan `frontend/packages/*` lulus tanpa galat. **[AKTUAL]**
2. Uji integrasi dan unit lulus seluruhnya pada `edutren_test`. **[AKTUAL]**
3. Skenario uji dengan status "belum diotomasi" di `test-cases.md` harus diotomasi atau tetap berstatus belum diotomasi
   dengan tugas penutupnya dicatat. **[AKTUAL sebagai aturan]**
4. Performa dan memori [TARGET] F6.06: modul yang tidak aktif tidak menjalankan job latar dan tidak ikut dimuat pada
   bundel awal; tidak ada N+1 pada uji integrasi; ekspor besar berjalan dengan streaming dan memori dalam anggaran
   profil yang dipilih.

Tidak ada angka anggaran RAM yang diuji otomatis saat dokumen ini ditulis. Anggaran 350 MB yang pernah tercatat di
dokumen lama belum punya dasar pengukuran dan tidak dipakai sebagai gerbang.
